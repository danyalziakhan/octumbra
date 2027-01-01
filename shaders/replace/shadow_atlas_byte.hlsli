// The byte of a pixel in the atlas of ray-traced lamp shadows that the lighting reads.
// By DexterZoo for Jaxe (JaxeMaster/Jaxe#364, GPL-3.0), with the packed byte in this layer's layout.
//
// The denoisers read one atlas (table 1 +0x240 of the tracers). It holds the packed byte, round(63 sqrt(v)) << 2 | class.
// The class counts the frames behind the value, from 0 to 3.
// The lighting reads the other atlas (+0x260, or +0x120 of the Poisson denoisers) as byte / 255. The next frame's tracers
// read it as their history (+0xe0). With the packed byte in it, the lighting got sqrt(v), and up to 3/255 in full shadow.
//
// So that atlas holds 255 v, and the class is in the choice of bytes:
//   Classes 2 and 3 use the even bytes and 255. The tracers treat both alike.
//   Class 0 uses the bytes that are 1 mod 4.
//   Class 1 uses 3 mod 8 from 11 on. Below that it uses the byte of class 3.
// A black pixel of class 0 is byte 1. As byte 0 it would count as settled and leave dark patches behind moving things.
//
// Change all writers together: 96ccb14ef981fd85, 0e64f14fae060d04, 002e93a6cc2aa355, dbdbf36298727135, 07c93bfb77fecebb,
// b1eb5db361c10621 and c07823591d4c66c0. The translated e6ac855a4cddb16d and eb9a057a81d18c42 store the same byte in
// crates/larp-shader/src/emit/lower/single_fixes.rs.

// From the packed byte to the lighting's.
uint lit_byte(uint p)
{
    uint q = (p >> 2u) & 63u, k = p & 3u;
    const uint one = 3969u;
    uint n = q * q * 255u; // 255 v, times 63 * 63
    if (k == 0u)
        return 4u * min((n + one) / (4u * one), 63u) + 1u;
    if (k == 1u && n >= 7u * one)
        return 8u * min((n + one) / (8u * one), 31u) + 3u;
    return q == 63u ? 255u : 2u * ((n + one) / (2u * one));
}

// Back to the packed byte, for the code that decodes it.
uint packed_byte(uint b)
{
    bool young = (b & 1u) != 0u && b != 255u;
    uint k = !young ? 3u : (b & 3u) == 1u ? 0u : 1u;
    uint q = uint(63.0f * sqrt(float(b) / 255.0f) + 0.5f);
    if (young)
        q = b == 1u ? 0u : b >= 247u ? 63u : q;
    return (q << 2u) | k;
}

// The tracers' noise stands still in a tile whose caster or lamp moved. Ray Reconstruction takes such dots for detail.
// Their forms for it use the frame's noise in every tile.
#ifndef MOVING_NOISE
#define MOVING_NOISE false
#endif
