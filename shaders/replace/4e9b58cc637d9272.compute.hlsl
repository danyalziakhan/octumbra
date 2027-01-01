// 4e9b58cc637d9272, compute: writes each tile into the lists of its ray tracing bins, in the order of the tiles.
// 67353810417f6c19 has counted them. The console program clears its group memory on one thread, and the
// translation puts a barrier between each pair of those writes, over 400 in all. Here each wave stores its
// counts, and a lane for each bin adds up those of the waves before it. Every tile lands in the same place.

cbuffer UserData : register(b0) { uint4 ud[2]; };
ByteAddressBuffer tableLists : register(t252, space1);
ByteAddressBuffer viewShifts : register(t253, space1);

static const uint NULL_SLOT = 999999u;
static const uint HEAP_VIEW_SLOT = 606783u;
static const uint MAX_BYTE = 2147483584u;

static const uint MAX_ELEMENT = 134217727u;
static const uint BINS = 25u;

uint entry(uint table, uint at) { return tableLists.Load(((table + at) >> 5u) << 2u); }
uint shift_of(uint slot) { return viewShifts.Load(min(slot, 2097151u) << 2u); }

// Flags, the number of tiles and the tiles in a row.
uint3 tile_setup()
{
    uint slot = entry(ud[1].y, 96u);
    bool inHeap = (slot >> 31u) != 0u;
    ByteAddressBuffer view = ResourceDescriptorHeap[min(inHeap ? HEAP_VIEW_SLOT : slot, NULL_SLOT)];
    return view.Load3(min(inHeap ? slot << 4u : 0u, MAX_BYTE));
}

float2 picture_size()
{
    uint slot = entry(ud[1].y, 0u);
    ByteAddressBuffer view = ResourceDescriptorHeap[min(slot, NULL_SLOT)];
    return view.Load<float2>(68u + shift_of(slot));
}

// Whether tile t of the screen's 16x16 tiles exists, and its place.
bool tile_place(uint t, uint3 setup, float2 size, out uint x, out uint y)
{
    y = t / setup.z;
    x = t - y * setup.z;
    return t < setup.y && size.x > float(x << 4) && size.y > float(y << 4);
}

// The one or two bins of a tile word, as a mask. A bin from 25 on has no list.
uint tile_bins(uint word, uint flags)
{
    if ((word & 1u) == 0u)
        return 0u;
    uint b10 = (word >> 10) & 1u;
    bool b11 = ((word >> 11) & 1u) != 0u;
    uint first;
    if ((word & 2u) != 0u)
        first = (b11 ? 9u : 0u) + b10 * 4u;
    else if ((word & 0x8000u) != 0u)
        first = (b11 ? 16u : 7u) + b10;
    else
        first = (b11 ? 10u : 1u) + b10 * 5u;
    int level = int((flags >> 22) & 3u);
    if (((word >> 6) & 1u) != 0u && ((flags >> 18) & 1u) != 0u)
        level = max(level - 1, 0);
    if (((flags >> 7) & 1u) != 0u)
        level = min(2, level + int((word >> 4) & 1u) + int((word >> 5) & 1u));
    return ((1u << first) | (1u << (22u + uint(level)))) & ((1u << BINS) - 1u);
}

groupshared uint counts[25 * 32]; // a bin's counts of all waves side by side
groupshared uint waves;

[WaveSize(32)]
[numthreads(1024, 1, 1)]
void main(uint3 gid : SV_GroupID)
{
    uint group = gid.x + ud[1].z;
    uint first = group << 10;
    uint3 setup = tile_setup();
    float2 size = picture_size();
    RWBuffer<float4> tileWords = ResourceDescriptorHeap[min(entry(ud[1].x, 1920u), NULL_SLOT)];
    uint x, y;
    if (!tile_place(first, setup, size, x, y))
        return;
    // Threads are numbered wave by wave, so that the order does not rest on how the driver forms waves.
    waves = 0u;
    GroupMemoryBarrierWithGroupSync();
    uint lane = WaveGetLaneIndex();
    uint wave = 0u;
    if (lane == 0u)
        InterlockedAdd(waves, 1u, wave);
    wave = WaveReadLaneAt(wave, 0u);
    uint t = first + wave * 32u + lane;
    uint word = 0u, mask = 0u;
    if (tile_place(t, setup, size, x, y))
    {
        word = asuint(tileWords[min((setup.y << 1) + t, MAX_ELEMENT)].x);
        mask = tile_bins(word, setup.x);
    }
    uint low = firstbitlow(mask | (1u << 31));
    uint high = firstbithigh(mask | 1u);
    uint lowBefore = 0u, highBefore = 0u, count = 0u;
    uint used = WaveActiveBitOr(mask);
    for (uint left = used; left != 0u; left &= left - 1u)
    {
        uint bin = firstbitlow(left);
        uint lanes = WaveActiveBallot(((mask >> bin) & 1u) != 0u).x;
        uint before = countbits(lanes & ((1u << lane) - 1u));
        if (lane == bin)
            count = countbits(lanes);
        if (low == bin)
            lowBefore = before;
        if (high == bin)
            highBefore = before;
    }
    if (lane < BINS)
        counts[lane * 32u + wave] = count;
    GroupMemoryBarrierWithGroupSync();
    uint start = 0u;
    if (((used >> lane) & 1u) != 0u)
    {
        uint startSlot = entry(ud[1].y, 32u), groupSlot = entry(ud[1].y, 64u);
        uint s0 = shift_of(startSlot), s1 = shift_of(groupSlot);
        RWByteAddressBuffer listStarts = ResourceDescriptorHeap[min(startSlot, NULL_SLOT)];
        RWByteAddressBuffer groupStarts = ResourceDescriptorHeap[min(groupSlot, NULL_SLOT)];
        start = listStarts.Load(min(lane * 8u, MAX_BYTE - s0) + s0)
              + groupStarts.Load(min(group * 100u + lane * 4u, MAX_BYTE - s1) + s1);
        for (uint w = 0u; w < wave; w++)
            start += counts[lane * 32u + w];
    }
    uint lowStart = WaveReadLaneAt(start, low & 31u);
    uint highStart = WaveReadLaneAt(start, high);
    if (mask != 0u)
    {
        float4 value = asfloat((((word - 1u) << 16) + ((y << 9) | x)).xxxx);
        tileWords[min(lowStart + lowBefore, MAX_ELEMENT)] = value;
        if (high != low)
            tileWords[min(highStart + highBefore, MAX_ELEMENT)] = value;
    }
}
