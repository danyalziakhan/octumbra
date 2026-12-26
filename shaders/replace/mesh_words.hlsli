// Shared by the mesh programs taken from Tequila by recompdev (GPL-3.0-or-later): the host's tables, and numbers as the title packs them.
// The arithmetic is that of the translated program, operation by operation.
cbuffer UserData : register(b0, space0) { uint4 ud[5]; }
ByteAddressBuffer tables : register(t252, space1);
ByteAddressBuffer shifts : register(t253, space1);

static const float TINY = 1.17549435e-38;

// Always 0, which the driver cannot know. NVIDIA returns stale root constants for rows it knows (#2811). ud[1].w's pair of
// shifts for a root view and those for the table views leave bits 2 to 15 empty.
uint zeroRow() { return ud[4].z & 0xfffcu; }

// The view behind a word of a table. The byte offset is held below 2 GB, as in the translation.
struct Buf {
    uint slot, base;
    uint at(uint offset) { return min(offset, 2147483584u - base) + base; }
    uint L(uint offset) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b.Load(at(offset)); }
    uint2 L2(uint offset) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b.Load2(at(offset)); }
    uint3 L3(uint offset) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b.Load3(at(offset)); }
    uint4 L4(uint offset) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b.Load4(at(offset)); }
};
Buf cbv(uint w) { Buf b; const bool heap = (int)w < 0; b.slot = min(heap ? 606783u : w, 999999u); b.base = heap ? w << 4 : 0u; return b; }
Buf buf(uint w) { Buf b = cbv(w); if ((int)w >= 0) b.base = shifts.Load(min(w, 2097151u) << 2); return b; }

uint bits(uint x, uint from, uint n) { return (x >> from) & ((1u << n) - 1u); }
float mul0(float x, float r) { return x == 0 ? 0 : x * r; }
float2 mul0(float2 x, float r) { return select(x == 0, 0, x * r); }
float3 mul0(float3 x, float r) { return select(x == 0, 0, x * r); }
float len2(float3 v) { return mad(v.z, v.z, mad(v.x, v.x, v.y * v.y)); }
float unorm8(uint x) { return (float)x * 0.00392156886; }
float unorm10(uint x) { return (float)x * 0.000977517106; }
float snorm16(int x) { return max((float)x * 3.05185094e-05, -1); }
float2 folded(float2 e, float z) { const float w = saturate(-z); return select(0 <= e, -w, w) + e; }
// The title hands these on as halves.
float3 halves(float3 v) { return f16tof32(f32tof16(v)); }
float4 halves(float4 v) { return f16tof32(f32tof16(v)); }
