// 67353810417f6c19, compute: CS_CalcRTClassificationListCounts.
// Counts the tiles of each ray tracing bin, for 1024 tiles a group. The console program clears its group
// memory on one thread, and the translation puts a barrier between each pair of those writes, over 400 in all.
// Here every lane clears or adds what is its own, with two barriers. The counts are the same.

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

groupshared uint counts[25];

[WaveSize(32)]
[numthreads(1024, 1, 1)]
void main(uint3 gid : SV_GroupID, uint lane : SV_GroupIndex)
{
    uint group = gid.x + ud[1].z;
    uint first = group << 10;
    uint3 setup = tile_setup();
    float2 size = picture_size();
    RWBuffer<float4> tileWords = ResourceDescriptorHeap[min(entry(ud[1].x, 1920u), NULL_SLOT)];
    // The console writes on thread 0, and only when that thread has a tile.
    uint x, y;
    if (!tile_place(first, setup, size, x, y))
        return;
    if (lane < BINS)
        counts[lane] = 0u;
    uint t = first + lane;
    uint mask = 0u;
    if (tile_place(t, setup, size, x, y))
        mask = tile_bins(asuint(tileWords[min((setup.y << 1) + t, MAX_ELEMENT)].x), setup.x);
    GroupMemoryBarrierWithGroupSync();
    for (uint left = WaveActiveBitOr(mask); left != 0u; left &= left - 1u)
    {
        uint bin = firstbitlow(left);
        uint n = WaveActiveCountBits((mask >> bin) & 1u);
        if (WaveIsFirstLane())
            InterlockedAdd(counts[bin], n);
    }
    GroupMemoryBarrierWithGroupSync();
    if (lane < BINS)
    {
        uint slot = entry(ud[1].y, 64u);
        uint shift = shift_of(slot);
        RWByteAddressBuffer listCounts = ResourceDescriptorHeap[min(slot, NULL_SLOT)];
        listCounts.Store(min(group * 100u + lane * 4u, MAX_BYTE - shift) + shift, counts[lane]);
    }
}
