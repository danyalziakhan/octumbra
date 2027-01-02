// The real outline of leaves and fences in the sun's ray-traced shadows.
//
// The title's sun takes a card of leaves (record bits 0 to 2 are 3) as solid and lets rays through every other cut-out. Its lamps read the texture:
// corners from the buffer at +12 of the 116-byte record, UVs from +16, texture at +52, scale and offset at +68, cutoff at +84.
// The same reads are made here, as in the title's programs for PS5 Pro. The texture's level follows the width of the sun's light at the leaf, down to 64 texels.
// A leaf with record bit 18 has a second texture over the first. The corner's color picks its row in the table of layers.
//
// Adapted from sun_leaf_alpha.hlsli of Tequila (3DpCode, r3d), after VODKA PRO and Fidelity (808squigg) and AyyLMAO. GPL-3.0-or-later.
#ifndef SUN_LEAF_OUTLINE_INCLUDED
#define SUN_LEAF_OUTLINE_INCLUDED

#ifndef SUN_LEAVES
// The title's own way.
#define SUN_LEAF_RAY
#define SUN_LEAF_TABLES(tables)
#define SUN_LEAF_WIDTH(cosine)
#define SUN_LEAF_CANDIDATE(rq)
#define SUN_LEAF_COMMITS(whole, materials, record, s) whole
#define SUN_LEAF_MARK 16u
#else
#define SUN_LEAF_RAY sun_leaf_tests = 0u;
#define SUN_LEAF_TABLES(at) sun_leaf_tables = at;
#define SUN_LEAF_WIDTH(cosine) sun_leaf_width(cosine);
#define SUN_LEAF_CANDIDATE(rq) sun_leaf_candidate(rq.CandidatePrimitiveIndex(), rq.CandidateTriangleBarycentrics(), rq.CandidateTriangleFrontFace(), rq.CandidateTriangleRayT()) &&
#define SUN_LEAF_COMMITS(whole, materials, record, s) sun_leaf_commits(whole, materials, record, s)
// The title marks a block of leaves alone with 16, and then gives it fewer rays in the next frame. Too few for real outlines.
#ifndef SUN_LEAF_MARK
#define SUN_LEAF_MARK 0u
#endif

static const uint SUN_LEAF_SLOTS = 606782u;

// After this many leaves a ray takes the title's answer. It bounds the time in deep crowns and changes about one pixel in a thousand there.
static const uint SUN_LEAF_TESTS = 16u;

// The layers are entry 6 of the sun's inputs. The materials are entry 8.
static const uint SUN_LEAF_LAYERS = 192u;

static uint sun_leaf_tables;
static uint sun_leaf_tests;
static uint sun_leaf_primitive;
static float2 sun_leaf_bary;
static bool sun_leaf_front;
static float sun_leaf_far;
// The level one meter from where the ray starts.
static float sun_leaf_level;

// `cosine` is that of half the sun's width.
void sun_leaf_width(float cosine) { sun_leaf_level = 9.0f + 0.5f * log2(saturate(1.0f - cosine * cosine)); }

bool sun_leaf_candidate(uint primitive, float2 bary, bool front, float far)
{
    sun_leaf_primitive = primitive;
    sun_leaf_bary = bary;
    sun_leaf_front = front;
    sun_leaf_far = far;
    return true;
}

ByteAddressBuffer sun_leaf_buffer(uint slot) { ByteAddressBuffer b = ResourceDescriptorHeap[slot]; return b; }
Texture2D<float4> sun_leaf_texture(uint slot) { Texture2D<float4> t = ResourceDescriptorHeap[slot]; return t; }
uint sun_leaf_slot(uint word) { return min(word & 0x07ffffffu, SUN_LEAF_SLOTS); }

// One of a cluster's 16-bit indices, its address taken apart into a word and a half.
uint sun_leaf_corner(ByteAddressBuffer geometry, uint shift, uint at)
{
    uint w = geometry.Load(shift + min(at & 0x7ffffffcu, 0x7fffffc0u));
    return (at & 2u) != 0u ? w >> 16u : w & 0xffffu;
}

float2 sun_leaf_uv(uint2 w, bool floats, float scale)
{
    return floats ? asfloat(w) : scale * max(float2(int2(asint(w.x << 16u) >> 16, asint(w.x) >> 16)) / 32767.0f, -1.0f);
}

float2 sun_leaf_at(ByteAddressBuffer uvs, uint shift, uint stream, float scale, uint3 corner)
{
    bool floats = (stream & 15u) == 2u;
    uint3 at = corner * ((stream >> 3u) & 60u) + shift + ((stream >> 7u) & 0x1fffffcu);
    uint2 a = uvs.Load2(at.x), b = uvs.Load2(at.y), c = uvs.Load2(at.z);
    return (1.0f - sun_leaf_bary.x - sun_leaf_bary.y) * sun_leaf_uv(a, floats, scale) + sun_leaf_bary.x * sun_leaf_uv(b, floats, scale)
         + sun_leaf_bary.y * sun_leaf_uv(c, floats, scale);
}

// Whether the triangle takes the sun away. `whole` is the title's answer. `record` is the byte of the triangle's record in the buffer at `materials`.
bool sun_leaf_commits(bool whole, uint materials, uint record, SamplerState s)
{
    ByteAddressBuffer material = sun_leaf_buffer(materials);
    uint4 first = material.Load4(record);
    uint kind = first.x;
    // The title's own pass over such hits (3d121c93c7f9a057) takes none of these, and the back only of a material with two sides.
    if ((kind & 0x3c000u) != 0u || (!whole && ((kind & 0x1a00u) != 0u || (!sun_leaf_front && (kind & 0x100u) == 0u))))
        return false;
    float cutoff = asfloat(material.Load(record + 84u));
    if (!(cutoff > 0.0f) || sun_leaf_tests >= SUN_LEAF_TESTS)
        return whole;
    sun_leaf_tests++;

    uint2 images = material.Load2(record + 52u);
    float4 fit = asfloat(material.Load4(record + 68u));
    uint2 slots = uint2(sun_leaf_slot(first.w), sun_leaf_slot(material.Load(record + 16u)));
    Texture2D<float4> leaf = sun_leaf_texture(NonUniformResourceIndex(sun_leaf_slot(images.x)));
    uint wide, high;
    leaf.GetDimensions(wide, high);
    ByteAddressBuffer geometry = sun_leaf_buffer(NonUniformResourceIndex(slots.x));
    ByteAddressBuffer uvs = sun_leaf_buffer(NonUniformResourceIndex(slots.y));
    uint shift = view_shifts.Load(slots.x * 4u), uvShift = view_shifts.Load(slots.y * 4u);

    uint2 head = geometry.Load2(shift);
    uint3 streams = uvs.Load3(uvShift + 4u);
    float scale = asfloat(uvs.Load(uvShift + 124u));
    uint triangles = ((head.x << 4u) & 0x1ffff0u) | 12u;
    uint corners = geometry.Load(shift + min((sun_leaf_primitive << 2u) + triangles, 0x7fffffc0u));
    uint2 cluster = geometry.Load2(shift + 12u + ((corners >> 17u) & 0x7ff0u));
    uint list = triangles + (head.y << 2u) + ((((cluster.x << 2u) & 0x10000u) | (cluster.y & 0xffffu)) << 1u);
    uint3 corner = uint3(sun_leaf_corner(geometry, shift, list + ((corners << 1u) & 254u)),
                         sun_leaf_corner(geometry, shift, list + ((corners >> 6u) & 254u)),
                         sun_leaf_corner(geometry, shift, list + ((corners >> 13u) & 254u)));
    if ((first.y & 64u) != 0u)
        corner = corner.zyx;

    float2 uv = sun_leaf_at(uvs, uvShift, streams.z, scale, corner);
    float level = clamp(sun_leaf_level + log2(sun_leaf_far), 0.0f, max(log2(float(min(wide, high))) - 6.0f, 0.0f));
    if (leaf.SampleLevel(s, uv * fit.xy + fit.zw, level).w < cutoff)
        return false;
    if ((kind & 0x40000u) == 0u)
        return true;

    uint slot = sun_leaf_slot(table_lists.Load(((sun_leaf_tables + SUN_LEAF_LAYERS) >> 5u) << 2u));
    ByteAddressBuffer layers = sun_leaf_buffer(slot);
    uint size;
    layers.GetDimensions(size);
    if (size == 0u)
        return true;
    uint4 more = uvs.Load4(uvShift + 4u);
    uint color = uvs.Load(uvShift + ((more.x >> 7u) & 0x1fffffcu) + corner.x * ((more.x >> 3u) & 60u));
    uint row = 16u * uint((63.0f / 255.0f) * float((color >> 8u) & 255u)) + images.y + view_shifts.Load(slot * 4u);
    float3 u = asfloat(layers.Load3(row + 0x210u)), v = asfloat(layers.Load3(row + 0x290u));
    uv = sun_leaf_at(uvs, uvShift, more.w, scale, corner);
    Texture2D<float4> second = sun_leaf_texture(NonUniformResourceIndex(sun_leaf_slot(layers.Load(row + 0x790u))));
    return second.SampleLevel(s, float2(dot(u.xy, uv) + u.z, dot(v.xy, uv) + v.z), level).w >= 0.125f;
}
#endif

#endif
