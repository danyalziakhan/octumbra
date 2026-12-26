// 0e90505eff274aa4, compute: CS_ProjDecalClassify. One group per tile of 8 x 8 pixels. A tile whose
// pixels all have the same key (the object's decal list and two fields of its flags) goes to the front
// of the list of tiles, and 1f1fbd86759b3da2 takes one decal mask for all of it. A tile with more keys
// goes to the back, and b96880482a17f632 takes a mask for each pixel.
//
// The console runs the group as one wave of 64 lanes and compares each key with the first valid lane's.
// The translation compares it with the first lane of its own half. A tile whose upper four rows are one
// object and whose lower four are another then counted as one key and took the first object's decals.
// Here all 64 keys are equal when the lowest is the highest, whatever the wave size.
//
// The comparison is after Tequila by recompdev, which has it from Darner 637c992 by TrustNo1 (GPL-3.0-or-later).
// Bindings and clamps are the unpromoted translation's, as in 1f1fbd86759b3da2.
#include "view_heap_layout.hlsli"

cbuffer UserData : register(b0, space0) { uint4 ud[2]; }; // 4: table 0, 5: table 1

ByteAddressBuffer table_lists : register(t252, space1);
ByteAddressBuffer view_shifts : register(t253, space1);

static const uint MAX_BYTE = 2147483584u; // the translation's bound on a raw byte offset

uint table_entry(uint table, uint b) { return table_lists.Load(((table + b) >> 5u) << 2u); }
uint table_slot(uint table, uint b) { return min(table_entry(table, b), NULL_SLOT); }

struct View { uint slot; uint shift; };
View view_of(uint slot) { View v; v.slot = slot; v.shift = view_shifts.Load(min(slot, 2097151u) << 2u); return v; }
uint at(View v, uint off) { return min(off, MAX_BYTE - v.shift) + v.shift; }

// A buffer the program only reads may lie in the heap view, as a table's constants do.
View read_view(uint table, uint b)
{
    uint e = table_entry(table, b);
    View v = view_of(min(e, NULL_SLOT));
    if ((e >> 31u) != 0u) { v.slot = HEAP_VIEW_SLOT; v.shift = e << 4u; }
    return v;
}

uint load_srv(View v, uint off) { ByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load(min(off + v.shift, MAX_BYTE)); }
uint load_uav(View v, uint off) { RWByteAddressBuffer b = ResourceDescriptorHeap[v.slot]; return b.Load(at(v, off)); }

groupshared uint lowest;
groupshared uint highest;
groupshared uint found;

[numthreads(64, 1, 1)]
void main(uint3 group : SV_GroupID, uint t : SV_GroupIndex)
{
    if (t == 0u) { lowest = 0xffffffffu; highest = 0u; found = 0u; }
    GroupMemoryBarrierWithGroupSync();

    uint table0 = ud[1].x, table1 = ud[1].y;

    // x, y: the target's size in pixels. z, w: its tiles. Then the masks of the two fields.
    uint e = table_entry(table1, 160u);
    bool placed = (e >> 31u) != 0u;
    ByteAddressBuffer constants = ResourceDescriptorHeap[min(placed ? HEAP_VIEW_SLOT : e, NULL_SLOT)];
    uint base = placed ? (e << 4u) : 0u;
    uint4 size = constants.Load4(base);

    uint2 pixel = group.xy * 8u + uint2(t & 7u, t >> 3u);
    uint key = 0u;
    bool takes = false;
    [branch] if (all(pixel < size.xy)) {
        Texture2D<uint4> visibility = ResourceDescriptorHeap[table_slot(table1, 32u)];
        uint vis = visibility.Load(int3(pixel, 0)).y;
        [branch] if (vis != 0u) {
            uint object = load_srv(read_view(table0, 1376u), (vis >> 16u) * 48u + 32u) & 0xffffu;
            uint flags = load_uav(view_of(table_slot(table0, 3456u)), ((vis & 0xffffu) - 1u) * 12u + 8u);
            uint decals = load_srv(read_view(table0, 960u), object * 8u);
            uint2 field = constants.Load2(base + 16u);
            uint kind = (flags & field.x) >> (firstbitlow(field.x) & 31u);
            uint more = (flags & field.y) >> (firstbitlow(field.y) & 31u);
            key = decals | (kind << 16u) | (more << 24u);
            takes = object != 0u && kind < 64u && decals != 0xffffffffu;
        }
    }
    uint low = WaveActiveMin(takes ? key : 0xffffffffu);
    uint high = WaveActiveMax(takes ? key : 0u);
    if (WaveActiveAnyTrue(takes) && WaveIsFirstLane()) {
        InterlockedMin(lowest, low);
        InterlockedMax(highest, high);
        InterlockedOr(found, 1u);
    }
    GroupMemoryBarrierWithGroupSync();
    if (t != 0u || found == 0u) return;
    bool one = lowest == highest;

    // Two sets of dispatch arguments, each with a count for the front and the back.
    uint counter = one ? 0u : 32u, place, unused;
    View front = view_of(table_slot(table1, 96u));
    View back = view_of(table_slot(table1, 128u));
    RWByteAddressBuffer counts_a = ResourceDescriptorHeap[front.slot];
    RWByteAddressBuffer counts_b = ResourceDescriptorHeap[back.slot];
    counts_a.InterlockedAdd(counter + front.shift, 1u, place);
    counts_b.InterlockedAdd(counter + back.shift, 1u, unused);
    if (!one) place = size.z * size.w - 1u - place;

    View list = view_of(table_slot(table1, 64u));
    RWByteAddressBuffer tiles = ResourceDescriptorHeap[list.slot];
    tiles.Store(at(list, place << 2u), (group.y << 16u) | (group.x & 0xffffu));
}
