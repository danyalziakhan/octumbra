// The corners of the triangle a ray query committed, by NVAPI's operation 98.
// The driver replaces every access to this UAV, so it is never written.
// Adapted from Vodka Continued #737 (Sinkleberg), after sh4rron/vcrr 72e89aa6d0 (GPL-3.0-or-later).
// The layout is that of NVIDIA's nvHLSLExtnsInternal.h (MIT).
struct NvShaderExtnStruct
{
    uint opcode;
    uint rid;
    uint sid;
    uint4 dst1u;
    uint4 src3u;
    uint4 src4u;
    uint4 src5u;
    uint4 src0u;
    uint4 src1u;
    uint4 src2u;
    uint4 dst0u;
    uint markUavRef;
    uint numOutputsForIncCounter;
    float padding1[27];
};
RWStructuredBuffer<NvShaderExtnStruct> g_NvidiaExt : register(u127, space99);

float hit_corner_value()
{
    return asfloat(g_NvidiaExt.IncrementCounter());
}

// The corners of the committed triangle. A structure with a copy at `copy` is read from it, since the
// driver would round its corners in another way. `tri` is RT_NONE where that copy lacks the triangle.
template<uint RAY_FLAGS>
void hit_corners(inout RayQuery<RAY_FLAGS> q, uint copy, out uint tri, out float3 p0, out float3 p1, out float3 p2)
{
    p0 = p1 = p2 = (float3)0;
    if (copy != RT_NONE)
    {
        uint at = rt_triangle(copy, q.CommittedGeometryIndex(), q.CommittedPrimitiveIndex());
        if (at != RT_NONE)
        {
            p0 = asfloat(rt_pool.Load3(at));
            p1 = asfloat(rt_pool.Load3(at + 12u));
            p2 = asfloat(rt_pool.Load3(at + 24u));
        }
        tri = at;
        return;
    }
    tri = 0u;
    uint ray_flags = q.RayFlags();
    uint index = g_NvidiaExt.IncrementCounter();
    g_NvidiaExt[index].opcode = 98u;
    g_NvidiaExt[index].src0u.x = ray_flags;
    // Nine calls in this order: x, y, z of each corner.
    p0.x = hit_corner_value();
    p0.y = hit_corner_value();
    p0.z = hit_corner_value();
    p1.x = hit_corner_value();
    p1.y = hit_corner_value();
    p1.z = hit_corner_value();
    p2.x = hit_corner_value();
    p2.y = hit_corner_value();
    p2.z = hit_corner_value();
}
