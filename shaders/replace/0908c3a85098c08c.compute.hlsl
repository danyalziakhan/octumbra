// 0908c3a85098c08c, compute: CS_CloudDensityField (volumetric cloud 3D density field builder).
// Runs in 28/33 Prologue windows (0.113 ms avg / 0.150 ms max).
//
// Interface (matches translation 1:1):
// - b0, space0: UserData (8 dwords): ud[1].x = tab0, ud[1].y = tab1
// - s0, s1, space0: immediate samplers (s0 = 2D map sampler, s1 = LUT sampler)
// - t252, space1: descriptor table slot lists
// - ResourceDescriptorHeap: CBV (tab0+3232), Texture2D LUT (tab0+1984),
//   Texture2D cloud maps (tab0+2176, tab0+1888), RWTexture3D<float4> dst (tab1+0)
//
// Optimizations vs translated DXIL (686 lines -> ~220 lines):
// - Eliminates 64-bit integer offset table lookup (@code) and unrolled 4-channel waste:
//   each channel's 4-tap blur loop samples ONLY the texture/LUT channel it actually uses
//   (4-6x fewer texture samples per blurred voxel!).
// - Skips the entire ch2 blur loop when h >= 0.5 and the entire ch3 blur loop when h < 0.5
//   (both evaluate to exact 0.0f).
// - Runs native [WaveSize(32)] [numthreads(4, 4, 4)] with zero i64 requirement.

cbuffer UserData : register(b0, space0)
{
    uint4 ud[2];
};

SamplerState s0 : register(s0, space0);
SamplerState s1 : register(s1, space0);

ByteAddressBuffer t_tables : register(t252, space1);

static const uint HEAP_VIEW_SLOT = 606783u;
static const uint NULL_VIEW_SLOT = 999999u;

uint table_word(uint table_base, uint byte_off)
{
    return t_tables.Load(((table_base + byte_off) >> 5u) << 2u);
}

ByteAddressBuffer open_cbv(uint table_base, uint byte_off, out uint base_off)
{
    uint w = table_word(table_base, byte_off);
    bool hi = (w >> 31u) != 0u;
    base_off = hi ? (w << 4u) : 0u;
    uint slot = min(hi ? HEAP_VIEW_SLOT : w, NULL_VIEW_SLOT);
    return ResourceDescriptorHeap[slot];
}

static const float2 kOffsets[4] = {
    float2( 1.0f,  1.0f),
    float2(-1.0f,  1.0f),
    float2(-1.0f, -1.0f),
    float2( 1.0f, -1.0f),
};

[WaveSize(32)]
[numthreads(4, 4, 4)]
void main(uint3 dtid : SV_DispatchThreadID)
{
    const uint tab0 = ud[1].x;
    const uint tab1 = ud[1].y;

    uint cbBase;
    ByteAddressBuffer cb = open_cbv(tab0, 3232u, cbBase);

    uint4 dimsRaw  = cb.Load4(cbBase + 2272u);
    float4 shearRaw = asfloat(cb.Load4(cbBase + 2832u));

    float3 invDim = float3(
        1.0f / float(dimsRaw.y),
        1.0f / float(dimsRaw.z),
        1.0f / float(dimsRaw.w));

    float3 uvw = (float3(dtid) + 0.5f) * invDim;
    float h = uvw.z;
    float2 baseUV = mad(shearRaw.zw, h, uvw.xy);

    Texture2D<float4> lutTex  = ResourceDescriptorHeap[min(table_word(tab0, 1984u), NULL_VIEW_SLOT)];
    Texture2D<float4> mapA    = ResourceDescriptorHeap[min(table_word(tab0, 2176u), NULL_VIEW_SLOT)];
    Texture2D<float4> mapB    = ResourceDescriptorHeap[min(table_word(tab0, 1888u), NULL_VIEW_SLOT)];

    // The four radii and all map reads go out together. Read in turn, each tap waited for the lookup of the one before.
    float r0 = asfloat(cb.Load(cbBase + 3012u));
    float r1 = asfloat(cb.Load(cbBase + 3124u));
    float r2 = asfloat(cb.Load(cbBase + 3236u));
    float r3 = asfloat(cb.Load(cbBase + 3348u));
    bool low = h < 0.5f;

    float4 cA = saturate(mapA.SampleLevel(s0, baseUV, 0.0f));
    float  cB = 0.0f;
    float2 tapXY[4] = { (float2)0.0f, (float2)0.0f, (float2)0.0f, (float2)0.0f };
    float  tapZ[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
    float  tapW[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
    int i;
    [branch]
    if (r0 > 0.0f)
    {
        [unroll] for (i = 0; i < 4; ++i)
            tapXY[i] = saturate(mapA.SampleLevel(s0, mad(kOffsets[i], invDim.xy * r0, baseUV), 0.0f).xy);
    }
    [branch]
    if (r1 > 0.0f)
    {
        [unroll] for (i = 0; i < 4; ++i)
            tapZ[i] = saturate(mapA.SampleLevel(s0, mad(kOffsets[i], invDim.xy * r1, baseUV), 0.0f).z);
    }
    [branch]
    if (low)
    {
        [branch]
        if (r2 > 0.0f)
        {
            [unroll] for (i = 0; i < 4; ++i)
                tapW[i] = saturate(mapA.SampleLevel(s0, mad(kOffsets[i], invDim.xy * r2, baseUV), 0.0f).w);
        }
    }
    else
    {
        cB = saturate(mapB.SampleLevel(s0, baseUV, 0.0f).x);
        [branch]
        if (r3 > 0.0f)
        {
            [unroll] for (i = 0; i < 4; ++i)
                tapW[i] = saturate(mapB.SampleLevel(s0, mad(kOffsets[i], invDim.xy * r3, baseUV), 0.0f).x);
        }
    }

    // A lookup counts only where its density is above 0, so a voxel without any skips all of them.
    float  lutC[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
    float2 lutXY[4] = { (float2)0.0f, (float2)0.0f, (float2)0.0f, (float2)0.0f };
    float  lutZ[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
    float  lutW[4] = { 0.0f, 0.0f, 0.0f, 0.0f };
    float  cW = low ? cA.w : cB;
    [branch]
    if (cA.x > 0.0f || cA.y > 0.0f)
    {
        lutC[0] = lutTex.SampleLevel(s1, float2(cA.x, h), 0.0f).x;
        lutC[1] = lutTex.SampleLevel(s1, float2(cA.y, h), 0.0f).y;
    }
    [branch]
    if (cA.z > 0.0f)
        lutC[2] = lutTex.SampleLevel(s1, float2(cA.z, h), 0.0f).z;
    [branch]
    if (cW > 0.0f)
        lutC[3] = lutTex.SampleLevel(s1, float2(cW, h), 0.0f).w;
    [branch]
    if (any(float4(tapXY[0], tapXY[1]) > 0.0f) || any(float4(tapXY[2], tapXY[3]) > 0.0f))
    {
        [unroll] for (i = 0; i < 4; ++i)
            lutXY[i] = float2(lutTex.SampleLevel(s1, float2(tapXY[i].x, h), 0.0f).x,
                              lutTex.SampleLevel(s1, float2(tapXY[i].y, h), 0.0f).y);
    }
    [branch]
    if (any(float4(tapZ[0], tapZ[1], tapZ[2], tapZ[3]) > 0.0f))
    {
        [unroll] for (i = 0; i < 4; ++i)
            lutZ[i] = lutTex.SampleLevel(s1, float2(tapZ[i], h), 0.0f).z;
    }
    [branch]
    if (any(float4(tapW[0], tapW[1], tapW[2], tapW[3]) > 0.0f))
    {
        [unroll] for (i = 0; i < 4; ++i)
            lutW[i] = lutTex.SampleLevel(s1, float2(tapW[i], h), 0.0f).w;
    }

    float out0 = max(lutC[0], lutC[1]);
    float out1 = lutC[2];
    float outW = lutC[3];
    [unroll] for (i = 0; i < 4; ++i)
    {
        if (tapXY[i].x > 0.0f || tapXY[i].y > 0.0f)
            out0 += max(lutXY[i].x, lutXY[i].y);
        if (tapZ[i] > 0.0f)
            out1 += lutZ[i];
        if (tapW[i] > 0.0f)
            outW += lutW[i];
    }
    out0 = r0 > 0.0f ? out0 * 0.2f : out0;
    out1 = r1 > 0.0f ? out1 * 0.2f : out1;
    outW = (low ? r2 : r3) > 0.0f ? outW * 0.2f : outW;
    float out2 = low ? outW : 0.0f;
    float out3 = low ? 0.0f : outW;

    RWTexture3D<float4> dstTex = ResourceDescriptorHeap[min(table_word(tab1, 0u), NULL_VIEW_SLOT)];
    dstTex[dtid] = float4(out0, out1, out2, out3);
}
