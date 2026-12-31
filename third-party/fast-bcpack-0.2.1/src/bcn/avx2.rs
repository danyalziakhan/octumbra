// Part of the Octumbra copy of fast-bcpack by Sergey Aksenov (https://github.com/SergeAx/fast-bcpack)
// SPDX-License-Identifier: MIT OR Apache-2.0
// If you copy, vendor or port this file, keep this header and credit fast-bcpack in your README.
//! [`super::assemble_records`] with AVX2 and BMI2: 16 pair ranks are looked
//! up and packed at once, a colour's residuals take one `pext`, and reference
//! 0 needs no branch. (BC1, whose blocks are BC3's colour half, gains nothing.)
#![warn(unsafe_op_in_unsafe_fn)]

use super::{Half, Packed, ALPHA, COLOUR};
use crate::format;
use std::arch::x86_64::*;

/// Whether the CPU has what this module is built for, `pext` in hardware included.
pub(crate) use crate::bc7::avx2::fast;

/// Zigzag codes, one a byte, undone.
#[inline(always)]
fn unzigzag(b: u64) -> u64 {
    const LOW: u64 = 0x0101_0101_0101_0101;
    (b >> 1 & (0x7f * LOW)) ^ ((b & LOW) << 8).wrapping_sub(b & LOW)
}

/// The pair table in four vectors of 16.
struct Pairs([__m128i; 4]);

impl Pairs {
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn new(p: &Packed) -> Self {
        // SAFETY: the four loads cover the table's 64 bytes.
        Pairs(std::array::from_fn(|k| unsafe {
            _mm_loadu_si128(p.pairs.as_ptr().add(16 * k).cast())
        }))
    }

    /// [`Packed::pairs`] of two half-blocks' eight ranks each, not yet moved
    /// above the endpoints.
    #[inline]
    #[target_feature(enable = "avx2,bmi1,bmi2")]
    fn positions(&self, a: u64, b: u64) -> [u64; 2] {
        let [t0, t1, t2, t3] = self.0;
        // Bits 6 and 7 of a rank do not count; bits 4 and 5 choose the vector.
        let s = _mm_and_si128(_mm_set_epi64x(b as i64, a as i64), _mm_set1_epi8(63));
        let (by16, by32) = (_mm_slli_epi16::<3>(s), _mm_slli_epi16::<2>(s));
        let low = _mm_blendv_epi8(_mm_shuffle_epi8(t0, s), _mm_shuffle_epi8(t1, s), by16);
        let high = _mm_blendv_epi8(_mm_shuffle_epi8(t2, s), _mm_shuffle_epi8(t3, s), by16);
        let v = _mm_blendv_epi8(low, high, by32);
        // 6-bit fields together: two, four, then eight of them.
        let v = _mm_maddubs_epi16(v, _mm_set1_epi16(0x4001));
        let v = _mm_madd_epi16(v, _mm_set1_epi32(0x1000_0001));
        let v = _mm_or_si128(
            _mm_and_si128(v, _mm_set1_epi64x(0xff_ffff)),
            _mm_slli_epi64::<24>(_mm_srli_epi64::<32>(v)),
        );
        [_mm_cvtsi128_si64(v) as u64, _mm_extract_epi64::<1>(v) as u64]
    }
}

/// The states of the last 256 blocks; see [`super::rebuild`].
struct Ring<const H: usize>([[u64; H]; 256]);

impl<const H: usize> Ring<H> {
    fn new(dictionary: &[[u64; 2]]) -> Self {
        Ring(std::array::from_fn(|s| {
            std::array::from_fn(|h| if s == 0 { 0 } else { dictionary[255 - s][h] })
        }))
    }

    /// Block `i` from its references and residuals.
    #[inline(always)]
    fn step(&mut self, halves: &[Half; H], i: usize, (er, xr): (usize, usize), res: [u64; H]) -> [u64; H] {
        // Reference 0 is the zero state: this block's own slot, whose last
        // block no reference reaches any more.
        self.0[i & 255] = [0; H];
        let e = &self.0[i.wrapping_sub(er) & 255];
        let x = &self.0[i.wrapping_sub(xr) & 255];
        let st: [u64; H] = std::array::from_fn(|h| {
            let half = halves[h];
            half.add(e[h] & half.endpoints | x[h] & !half.endpoints, res[h])
        });
        self.0[i & 255] = st;
        std::array::from_fn(|h| halves[h].block(st[h]))
    }
}

#[inline(always)]
fn word(r: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(r[at..at + 8].try_into().unwrap())
}

#[inline(always)]
fn beyond(i: usize, (er, xr): (usize, usize)) -> usize {
    usize::from(er > i) + usize::from(xr > i)
}

/// BC4's rebuild. Call only if [`fast`].
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub(crate) fn bc4(records: &[[u8; 12]], out: &mut [u8], p: &Packed) -> usize {
    let (pairs, mut ring, mut refs) = (Pairs::new(p), Ring::<1>::new(&p.dictionary), 0);
    for (k, (rs, os)) in records.chunks(2).zip(out.as_chunks_mut::<8>().0.chunks_mut(2)).enumerate() {
        let positions = pairs.positions(word(&rs[0], 4), word(&rs[rs.len() - 1], 4));
        for (j, (r, o)) in rs.iter().zip(os).enumerate() {
            let i = 2 * k + j;
            let from = format::references(r[0], r[1]);
            refs += beyond(i, from);
            let endpoints = unzigzag(u64::from(u16::from_le_bytes([r[2], r[3]])));
            let [b] = ring.step(&[ALPHA], i, from, [endpoints | positions[j] << 16]);
            *o = b.to_le_bytes();
        }
    }
    refs
}

/// BC5's rebuild. Call only if [`fast`].
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub(crate) fn bc5(records: &[[u8; 24]], out: &mut [u8], p: &Packed) -> usize {
    let (pairs, mut ring, mut refs) = (Pairs::new(p), Ring::<2>::new(&p.dictionary), 0);
    for (i, (r, o)) in records.iter().zip(out.as_chunks_mut::<16>().0).enumerate() {
        let from = format::split_references([r[0], r[1], r[2], r[3]]);
        refs += beyond(i, from);
        let [red, green] = pairs.positions(word(r, 8), word(r, 16));
        let e = unzigzag(u64::from(u32::from_le_bytes([r[4], r[5], r[6], r[7]])));
        let b = ring.step(&[ALPHA; 2], i, from, [e & 0xffff | red << 16, e >> 16 | green << 16]);
        o[..8].copy_from_slice(&b[0].to_le_bytes());
        o[8..].copy_from_slice(&b[1].to_le_bytes());
    }
    refs
}

/// BC3's rebuild. Call only if [`fast`].
#[target_feature(enable = "avx2,bmi1,bmi2")]
pub(crate) fn bc3(records: &[[u8; 24]], out: &mut [u8], p: &Packed) -> usize {
    let (pairs, mut ring, mut refs) = (Pairs::new(p), Ring::<2>::new(&p.dictionary), 0);
    for (k, (rs, os)) in records.chunks(2).zip(out.as_chunks_mut::<16>().0.chunks_mut(2)).enumerate() {
        let positions = pairs.positions(word(&rs[0], 6), word(&rs[rs.len() - 1], 6));
        for (j, (r, o)) in rs.iter().zip(os).enumerate() {
            let i = 2 * k + j;
            let from = format::split_references([r[0], r[1], r[2], r[3]]);
            refs += beyond(i, from);
            let e = unzigzag(u64::from(u16::from_le_bytes([r[4], r[5]])));
            // R0 R1 G0 G1 B0 B1, turned round: each colour's fields are every other byte.
            let c = unzigzag(word(r, 14) << 16).swap_bytes();
            let c = _pext_u64(c, 0x1f00_3f00_1f00) | _pext_u64(c, 0x1f_003f_001f) << 16;
            let quad = |k: usize| u64::from(p.quads[usize::from(r[20 + k])]);
            let q = quad(0) | quad(1) << 4 | quad(2) << 16 | quad(3) << 20;
            let b = ring.step(&[ALPHA, COLOUR], i, from, [e | positions[j] << 16, c | q << 32]);
            o[..8].copy_from_slice(&b[0].to_le_bytes());
            o[8..].copy_from_slice(&b[1].to_le_bytes());
        }
    }
    refs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers_match_the_symbol_at_a_time_forms() {
        for v in 0..=255u8 {
            let want = u64::from(v >> 1 ^ 0u8.wrapping_sub(v & 1));
            assert_eq!(unzigzag(u64::from(v) << 24), want << 24, "{v}");
            assert_eq!(unzigzag(u64::from_le_bytes([v; 8])), want * 0x0101_0101_0101_0101, "{v}");
        }
    }

    #[test]
    fn random_records_rebuild_as_the_plain_code_does() {
        if !fast() {
            return;
        }
        let mut rng = crate::encode::Rng(0xb10c);
        let sets = [1, 2].map(crate::encode::tables);
        for t in &sets {
            for (t, blocks) in t.bcn.iter().flat_map(|t| [1, 2, 3, 255, 256, 257, 1001].map(|n| (t, n))) {
                let p = Packed::build(t).unwrap();
                // Whole random bytes: also symbols wider than their lanes give.
                let mut records: Vec<u8> = (0..blocks * 24).map(|_| rng.next_u64() as u8).collect();
                for r in records.chunks_mut(12).filter(|_| rng.next_u64() & 3 == 0) {
                    r[..4].fill(0);
                }
                let len = blocks * t.layout.mode.block_bytes();
                let (mut plain, mut quick) = (vec![0; len], vec![0; len]);
                let want = super::super::assemble_plain(&records, &mut plain, t, &p, blocks);
                assert_eq!(super::super::assemble_records(&records, &mut quick, t, &p), want);
                assert!(plain == quick, "{:?}, {blocks} blocks", t.layout.mode);
            }
        }
    }
}
