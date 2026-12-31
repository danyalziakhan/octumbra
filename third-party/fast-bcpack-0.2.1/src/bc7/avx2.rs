// fast-bcpack by Sergey Aksenov (https://github.com/SergeAx/fast-bcpack)
// SPDX-License-Identifier: MIT OR Apache-2.0
// If you copy, vendor or port this file, keep this header and credit fast-bcpack in your README.
// Added by Octumbra; not part of the published crate.
//! [`super::rebuild`] for whole records with AVX2 and BMI2, without a branch
//! on what a block holds.
//!
//! A state is one vector of three endpoint rows, the rows a block does not
//! have filled with row 0 (what a reference to them reads), and one word per
//! index set, a nibble a pixel. The dictionary and the controls come from
//! [`Prepared`] in that form.
#![warn(unsafe_op_in_unsafe_fn)]

use super::{bmi2, dictionary_complete, plan, Control, Tables};
use std::arch::x86_64::*;

/// Whether [`rebuild`] runs, and runs fast, on this CPU.
pub fn fast() -> bool {
    !cfg!(feature = "force-scalar") && is_x86_feature_detected!("avx2") && bmi2::fast()
}

const NIBBLES: u64 = 0x1111_1111_1111_1111;
const NIBBLE_TOPS: u64 = 0x8888_8888_8888_8888;

#[repr(C, align(32))]
#[derive(Clone, Copy, Debug, Default)]
struct Rows([u8; 32]);

/// What a control's mode, rotation and index selection say of its blocks.
#[repr(C, align(32))]
#[derive(Clone, Copy, Debug, Default)]
struct Kind {
    /// From a record's bytes 4-19 and 8-23 to the residual codes of the rows
    /// (0x80, a zero, where a field has none).
    codes: Rows,
    /// Per field pair, the factor that aligns a residual to the top bit.
    align: [u16; 16],
    /// The bits of each field; none in the rows the control lacks.
    keep: Rows,
    /// The row each row is stored from, as u32 pairs.
    fill: [u32; 8],
    /// The fields in block order: alpha's pair swapped with the rotated one.
    order: Rows,
    /// Index bits of each nibble per set, and the shift that aligns a residual.
    index_keep: [u64; 2],
    index_align: [u64; 2],
    layout: bmi2::Rows,
}

/// A control code: its kind and its fixed header, partition included.
#[derive(Clone, Copy, Debug, Default)]
struct Code {
    header: u64,
    /// Without the anchors' top bits, the index bits of each set.
    fields: [u64; 2],
    kind: u32,
    valid: bool,
}

/// [`Tables`] in the form [`rebuild`] reads.
#[derive(Clone, Debug)]
pub struct Prepared {
    kinds: Box<[Kind; 64]>,
    codes: Box<[Code; 512]>,
    /// The state each ring slot starts with, as in [`super::rebuild`].
    rows: Box<[Rows; 256]>,
    indices: Box<[[u64; 2]; 256]>,
}

impl Kind {
    fn of(c: Control) -> Kind {
        let p = plan(c);
        let mut k = Kind {
            codes: Rows([0x80; 32]),
            layout: bmi2::rows(c),
            ..Kind::default()
        };
        for row in 0..3 {
            // The high half of the shuffle reads from byte 8 of the record on.
            let from = if row < 2 { 4 } else { 8 };
            if row < p.subsets {
                k.keep.0[8 * row..8 * row + 8].copy_from_slice(&p.ep_mask.to_le_bytes());
                for &(lane, ch, shift) in &p.ep[row][..p.ep_len[row]] {
                    for e in 0..2 {
                        k.codes.0[8 * row + 2 * ch + e] = (2 * lane + e - from) as u8;
                    }
                    k.align[4 * row + ch] = 1 << shift;
                }
            }
            let source = if row < p.subsets { row as u32 } else { 0 };
            k.fill[2 * row] = 2 * source;
            k.fill[2 * row + 1] = 2 * source + 1;
            for (pair, ch) in super::channel_order(c.rotation).into_iter().enumerate() {
                for e in 0..2 {
                    k.order.0[8 * row + 2 * pair + e] = ((8 * row + 2 * ch + e) & 15) as u8;
                }
            }
        }
        (k.fill[6], k.fill[7]) = (6, 7);
        for (set, &b) in p.index_bits.iter().enumerate() {
            let b = u32::from(b);
            k.index_keep[set] = (0xf0 >> b & 0xf) * NIBBLES;
            k.index_align[set] = u64::from(4 - b);
        }
        k
    }
}

impl Prepared {
    /// `None` where [`rebuild`] would not be used: an incomplete dictionary,
    /// or a CPU without it.
    pub fn new(t: &Tables) -> Option<Prepared> {
        if !fast() || !dictionary_complete(t) || t.control.len() != 512 || t.dictionary.len() != 255
        {
            return None;
        }
        let index = |c: Control| {
            usize::from(c.mode & 7) << 3
                | usize::from(c.rotation & 3) << 1
                | usize::from(c.index_selection & 1)
        };
        let mut p = Prepared {
            kinds: Box::new([Kind::default(); 64]),
            codes: Box::new([Code::default(); 512]),
            rows: Box::new([Rows::default(); 256]),
            indices: Box::new([[0; 2]; 256]),
        };
        for (code, c) in p.codes.iter_mut().zip(&t.control) {
            let Some(c) = *c else { continue };
            Control::from_word(c.word()).filter(|&known| known == c)?;
            let k = index(c);
            p.kinds[k] = Kind::of(c);
            let tops = (0..16)
                .filter(|p| c.anchors() >> p & 1 == 1)
                .fold(0, |acc, p| acc | 8u64 << (4 * p));
            *code = Code {
                header: bmi2::header(c),
                fields: p.kinds[k].index_keep.map(|keep| keep & !tops),
                kind: k as u32,
                valid: true,
            };
        }
        for slot in 1..256 {
            let st = &t.dictionary[255 - slot].0;
            for row in 0..3 {
                let from = if row < usize::from(st.subsets) { row } else { 0 };
                p.rows[slot].0[8 * row..8 * row + 8].copy_from_slice(&st.ep[from]);
            }
            for set in 0..2 {
                p.indices[slot][set] = (0..16).fold(0, |acc, px| {
                    acc | u64::from(st.ix[set][px] & 0xf) << (4 * px)
                });
            }
        }
        Some(p)
    }
}

/// [`super::assemble_records`] with `p` for its tables: the dictionary
/// references, or `None` with `out` untouched.
pub fn assemble_records(records: &[[u8; 32]], out: &mut [u8], p: &Prepared) -> Option<usize> {
    let code = |r: &[u8; 32]| super::control_code(r[30].into(), r[31].into()) & 511;
    let good = records
        .iter()
        .fold(true, |ok, r| ok & p.codes[code(r)].valid & (r[31] & 16 == 0));
    if !good || !fast() {
        return None;
    }
    // SAFETY: `fast` checked the CPU's features.
    Some(unsafe { rebuild(records, out.as_chunks_mut::<16>().0, p) })
}

#[target_feature(enable = "avx2,bmi1,bmi2,popcnt")]
fn rebuild(records: &[[u8; 32]], out: &mut [[u8; 16]], p: &Prepared) -> usize {
    let mut rows = *p.rows;
    let mut indices = *p.indices;
    let mut dictionary_refs = 0;
    let one = _mm256_set1_epi8(1);
    let zero = _mm256_setzero_si256();
    let low_nibbles = _mm_set1_epi8(0xf);
    let tops = _mm_set1_epi64x(NIBBLE_TOPS as i64);
    // Bit pairs of a nibble apart: its even bits to 0-1, its odd ones to 4-5.
    let apart = _mm_setr_epi8(
        0x00, 0x01, 0x10, 0x11, 0x02, 0x03, 0x12, 0x13, 0x20, 0x21, 0x30, 0x31, 0x22, 0x23, 0x32,
        0x33,
    );
    // Rows 0-2 hold the odd bits' pixel first, so there the two change places.
    let apart_swapped = _mm_setr_epi8(
        0x00, 0x10, 0x01, 0x11, 0x20, 0x30, 0x21, 0x31, 0x02, 0x12, 0x03, 0x13, 0x22, 0x32, 0x23,
        0x33,
    );
    let last_row = _mm_setr_epi8(0, 0, 0, 0, 0, 0, -1, -1, 0, 0, 0, 0, 0, 0, -1, -1);
    // From a record's bytes 12-27: the second set's symbols.
    let second = _mm_setr_epi8(0, 1, 2, 3, 4, 5, 8, 9, -1, -1, -1, -1, -1, -1, -1, -1);
    for (i, (r, block)) in records.iter().zip(out).enumerate() {
        let (er, xr) = crate::format::split_references([r[0], r[1], r[2], r[3]]);
        dictionary_refs += usize::from(er > i) + usize::from(xr > i);
        let code = &p.codes[super::control_code(r[30].into(), r[31].into()) & 511];
        let kind = &p.kinds[code.kind as usize & 63];
        // Reference 0 is the zero state: this block's own slot, whose last
        // block no reference reaches any more.
        let slot = i & 255;
        rows[slot] = Rows([0; 32]);
        indices[slot] = [0; 2];
        // SAFETY: every load stays in its array: the record's reach byte 28
        // of 32, and the tables are whole vectors, aligned where asked.
        let (codes, prior, align, keep, fill, order, set0, set1, prior_ix, ix_keep, ix_align) = unsafe {
            let rec = r.as_ptr();
            (
                _mm256_shuffle_epi8(
                    _mm256_inserti128_si256::<1>(
                        _mm256_castsi128_si256(_mm_loadu_si128(rec.add(4).cast())),
                        _mm_loadu_si128(rec.add(8).cast()),
                    ),
                    _mm256_load_si256(kind.codes.0.as_ptr().cast()),
                ),
                _mm256_load_si256(rows[i.wrapping_sub(er) & 255].0.as_ptr().cast()),
                _mm256_loadu_si256(kind.align.as_ptr().cast()),
                _mm256_load_si256(kind.keep.0.as_ptr().cast()),
                _mm256_loadu_si256(kind.fill.as_ptr().cast()),
                _mm256_load_si256(kind.order.0.as_ptr().cast()),
                _mm_loadl_epi64(rec.add(22).cast()),
                _mm_shuffle_epi8(_mm_loadu_si128(rec.add(12).cast()), second),
                _mm_loadu_si128(indices[i.wrapping_sub(xr) & 255].as_ptr().cast()),
                _mm_loadu_si128(kind.index_keep.as_ptr().cast()),
                _mm_loadu_si128(kind.index_align.as_ptr().cast()),
            )
        };

        // Endpoints: each byte's zigzag code undone, aligned and added. What
        // the 16-bit shifts bring over from the neighbouring byte is masked.
        let half = _mm256_and_si256(_mm256_srli_epi16::<1>(codes), _mm256_set1_epi8(0x7f));
        let sign = _mm256_sub_epi8(zero, _mm256_and_si256(codes, one));
        let residual = _mm256_mullo_epi16(_mm256_xor_si256(half, sign), align);
        let ep = _mm256_and_si256(_mm256_add_epi8(prior, _mm256_and_si256(residual, keep)), keep);

        // Indices: a symbol's odd and even bits are two pixels' zigzag codes.
        let s = _mm_unpacklo_epi64(set0, set1);
        let (lo, hi) = (
            _mm_and_si128(s, low_nibbles),
            _mm_and_si128(_mm_srli_epi16::<4>(s), low_nibbles),
        );
        let table = |x: __m128i, high: bool| {
            let a = _mm_shuffle_epi8(apart_swapped, x);
            let b = _mm_shuffle_epi8(apart, x);
            let t = _mm_blendv_epi8(a, b, last_row);
            if high {
                _mm_slli_epi16::<2>(t)
            } else {
                t
            }
        };
        let x = _mm_or_si128(table(lo, false), table(hi, true));
        let ones = _mm_and_si128(x, _mm_set1_epi8(0x11));
        let half = _mm_and_si128(_mm_srli_epi16::<1>(x), _mm_set1_epi8(0x77));
        // A nibble's lowest bit times 15.
        let sign = _mm_sub_epi64(_mm_slli_epi64::<4>(ones), ones);
        let d = _mm_and_si128(_mm_sllv_epi64(_mm_xor_si128(half, sign), ix_align), ix_keep);
        let q = _mm_and_si128(prior_ix, ix_keep);
        let ix = _mm_xor_si128(
            _mm_add_epi8(_mm_andnot_si128(tops, q), _mm_andnot_si128(tops, d)),
            _mm_and_si128(_mm_xor_si128(q, d), tops),
        );
        let packed = _mm256_shuffle_epi8(ep, order);
        // SAFETY: both slots are whole vectors, `rows` aligned.
        unsafe {
            _mm256_store_si256(
                rows[slot].0.as_mut_ptr().cast(),
                _mm256_permutevar8x32_epi32(ep, fill),
            );
            _mm_storeu_si128(indices[slot].as_mut_ptr().cast(), ix);
        }

        let first = _mm256_castsi256_si128(packed);
        let words = [
            _mm_cvtsi128_si64(first) as u64,
            _mm_extract_epi64::<1>(first) as u64,
            _mm_cvtsi128_si64(_mm256_extracti128_si256::<1>(packed)) as u64,
        ];
        let sets = [_mm_cvtsi128_si64(ix) as u64, _mm_extract_epi64::<1>(ix) as u64];
        *block = kind.layout.pack(code.header, &words, &sets, &code.fields).to_le_bytes();
    }
    dictionary_refs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::Rng;

    #[test]
    fn references_match_the_bit_at_a_time_ones() {
        for x in 0..=0xffffu16 {
            let s = [x & 15, x >> 4 & 15, x >> 8 & 15, x >> 12];
            let mut r = [0xffu8; 32];
            for (r, s) in r.iter_mut().zip(s) {
                *r = s as u8;
            }
            let format = crate::format::references(
                crate::format::interleave(s[0], s[1]),
                crate::format::interleave(s[2], s[3]),
            );
            assert_eq!(crate::format::split_references([r[0], r[1], r[2], r[3]]), format);
        }
    }

    #[test]
    fn records_match_the_scalar_rebuild_for_every_control() {
        if !fast() {
            return;
        }
        let mut rng = Rng(0xb7a2);
        for seed in 0..4 {
            let tables = crate::Tables::parse(&crate::encode::synthetic_tables(seed)).unwrap();
            let t = &tables.bc7;
            let p = Prepared::new(t).unwrap();
            let codes: Vec<usize> = (0..512).filter(|&c| t.control[c].is_some()).collect();
            let free = (0..512).find(|&c| t.control[c].is_none()).unwrap();
            for blocks in [1, 2, 255, 256, 257, 8000] {
                let mut records: Vec<[u8; 32]> = (0..blocks)
                    .map(|k| {
                        let mut r: [u8; 32] = std::array::from_fn(|_| rng.below(256) as u8);
                        // Both near and far references, and none.
                        for s in &mut r[..4] {
                            *s = if rng.below(4) == 0 { 0 } else { *s & 15 };
                        }
                        let code = codes[k % codes.len()];
                        (r[30], r[31]) = ((code & 31) as u8, (code >> 5) as u8);
                        r
                    })
                    .collect();
                let (mut fast, mut scalar) = (vec![0; blocks * 16], vec![0; blocks * 16]);
                let refs = assemble_records(&records, &mut fast, &p);
                let scalar_refs = super::super::rebuild(
                    &mut scalar,
                    |i| records[i].map(u16::from),
                    t,
                    |c, st, b| super::super::pack(c, st, b),
                );
                assert!(refs.is_some());
                assert_eq!((fast, refs), (scalar, scalar_refs), "{blocks} blocks");
                for (e, o) in [(free & 31, free >> 5), (codes[0] & 31, codes[0] >> 5 | 16)] {
                    let mut out = vec![0; blocks * 16];
                    let last = &mut records[blocks - 1];
                    (last[30], last[31]) = (e as u8, o as u8);
                    assert_eq!(assemble_records(&records, &mut out, &p), None);
                    assert!(out.iter().all(|&b| b == 0), "a refusal wrote");
                }
            }
        }
    }
}
