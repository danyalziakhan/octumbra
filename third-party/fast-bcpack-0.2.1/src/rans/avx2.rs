// fast-bcpack by Sergey Aksenov (https://github.com/SergeAx/fast-bcpack)
// SPDX-License-Identifier: MIT OR Apache-2.0
// If you copy, vendor or port this file, keep this header and credit fast-bcpack in your README.
//! [`super::decode_lanes_fast`] with the lanes' state in AVX2 vectors.
//!
//! The clock is the same: feed, hand-off, step, lockstep release. A step only
//! touches its own lane, so the lanes that are mid-fragment step together in
//! one vector step, a u16 a lane (the state as two halves), and a lane that
//! reads a header byte or ends its fragment steps on its own. Symbols come
//! out of the slots one row per lockstep release: every 8 rows are transposed
//! into the lanes, or each row goes into one record per block.
//!
//! The symbol search uses no table: a model's segment b > 0 holds the 2^(b-1)
//! symbols of bit length b at equal frequency, so the segment of a slot is the
//! count of segment starts at or below it, and the symbol inside it a division,
//! done as a multiply by the reciprocal and one correction.
//!
//! Every error, and every input outside the checked range, returns `None`: the
//! caller then runs the scalar decoder, which reports the exact error.
#![warn(unsafe_op_in_unsafe_fn)]

use super::{
    is_legal_end_state, model, LaneOutput, LaneStats, DRAIN, FEED_WINDOW, HDR0, HDR1, HDR2, IDLE,
    L, LANES, MAX_LANES, PROC, RECORDS1, RECORDS2, RECORD_SLACK,
};
use std::arch::x86_64::*;
use std::sync::OnceLock;

pub fn available() -> bool {
    !cfg!(feature = "force-scalar")
        && is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("bmi1")
        && is_x86_feature_detected!("popcnt")
        && is_x86_feature_detected!("lzcnt")
}

const SEGMENTS: usize = 10;

/// A model as segments: segment 0 is symbol 0 alone in slots `1..start[1]`
/// (slot 0 is never coded), segment b > 0 the symbols of bit length b, each
/// `freq[b]` slots wide.
struct Segments {
    eab: u8,
    q: u8,
    start: [u32; SEGMENTS + 1],
    freq: [u32; SEGMENTS],
}

impl Segments {
    fn build(eab: u8, q: u8) -> Segments {
        let m = model(eab, q);
        let used = usize::from(eab) + 2;
        let mut start = [0x10000; SEGMENTS + 1];
        start[0] = 1;
        for b in 1..used {
            start[b] = u32::from(m.base[b]);
        }
        let mut freq = [0; SEGMENTS];
        for b in 0..used {
            freq[b] = (start[b + 1] - start[b]) >> b.saturating_sub(1);
        }
        Segments {
            eab,
            q,
            start,
            freq,
        }
    }

    /// `(symbol, frequency, cumulative frequency)` of a slot, as
    /// [`super::DecodeTable::entry`] gives it.
    fn entry(&self, slot: u16) -> (u32, u32, u32) {
        if slot == 0 {
            let (sym, f, cf) = model(self.eab, self.q).decode_table().entry(0);
            return (sym.into(), f, cf);
        }
        let slot = u32::from(slot);
        let b = (1..SEGMENTS).filter(|&b| self.start[b] <= slot).count();
        let q = (slot - self.start[b]) / self.freq[b];
        (
            (1 << b >> 1) + q,
            self.freq[b],
            self.start[b] + q * self.freq[b],
        )
    }

    /// `65536 / freq`, at most 0xffff: `mulhi(offset, magic)` is the quotient
    /// or one less.
    fn magic(&self, b: usize) -> u16 {
        match self.freq[b] {
            0 => 0,
            f => (0x10000 / f).min(0xffff) as u16,
        }
    }

    /// Where symbol 0 would start if segment `b` went down to it with its own
    /// frequency. No model's segment begins before that: its lower symbols are
    /// at least as wide.
    fn origin(&self, b: usize) -> u16 {
        let origin = self.start[b].checked_sub((1 << b >> 1) * self.freq[b]);
        origin.expect("frequencies fall from segment to segment") as u16
    }

    /// Segment starts 1-9 for the vector search: `start - 1` with the top bit
    /// flipped for signed compares (0x7fff for a segment the model lacks).
    fn starts(&self) -> [u16; SEGMENTS - 1] {
        std::array::from_fn(|k| (self.start[k + 1] - 1) as u16 ^ 0x8000)
    }
}

fn segments(eab: u8, q: u8) -> &'static Segments {
    static ALL: OnceLock<Vec<Segments>> = OnceLock::new();
    &ALL.get_or_init(|| {
        (0..9u8)
            .flat_map(|e| (0..16u8).map(move |q| Segments::build(e, q)))
            .collect()
    })[usize::from(eab) * 16 + usize::from(q)]
}

#[repr(C, align(32))]
#[derive(Clone, Copy)]
struct V16([u16; 16]);

const NONE: V16 = V16([0; 16]);

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct V8([u16; 8]);

/// Per 8-bit mask, for each of its bits how many lie below it, as a shuffle
/// index that gives a byte zero-extended (`0x8000 | rank`); 0xffff, which
/// gives zero and is above every limit, for a bit it lacks.
static RANKS: [V8; 256] = {
    let mut t = [V8([0xffff; 8]); 256];
    let mut m = 0;
    while m < 256 {
        let (mut j, mut below) = (0, 0);
        while j < 8 {
            if m >> j & 1 == 1 {
                t[m].0[j] = 0x8000 | below;
                below += 1;
            }
            j += 1;
        }
        m += 1;
    }
    t
};

/// What a rank of [`RANKS`] has to be below for `k` bytes to feed.
static LIMITS: [V8; FEED_WINDOW + 1] = {
    let mut t = [V8([0; 8]); FEED_WINDOW + 1];
    let mut k = 0;
    while k <= FEED_WINDOW {
        t[k] = V8([0x8000 | k as u16; 8]);
        k += 1;
    }
    t
};

/// The lanes of a vector of all-ones or all-zero u16: 0-7 in the low byte,
/// 8-15 in the third.
#[inline]
#[target_feature(enable = "avx2")]
fn mask8x2(v: __m256i) -> u32 {
    _mm256_movemask_epi8(_mm256_packs_epi16(v, _mm256_setzero_si256())) as u32
}

/// The same lanes as a 16-bit mask.
#[inline]
#[target_feature(enable = "avx2")]
fn mask16(v: __m256i) -> u32 {
    let m = mask8x2(v);
    m & 0xff | m >> 8
}

/// The lanes' state in memory. The masks are all-ones or all-zero u16.
struct Lanes {
    /// The rANS state in two halves.
    xh: V16,
    xl: V16,
    /// The byte the feeder gave, for a lane in HDR* or PROC that does not need one.
    ib: V16,
    /// Bytes left in the fragment, unless `wide` holds more than a u16 can.
    in_rem: V16,
    wide: [u32; MAX_LANES],
    /// The symbol a full lane holds for its slot.
    out: V16,
    needs: V16,
    full: V16,
    slots: V16,
    pending: V16,
    in_proc: V16,
    /// The lanes in PROC (not `wide`) or DRAIN, which can step in a vector.
    running: V16,
    /// Per segment 1-9, [`Segments::starts`] of each lane's model.
    starts: [V16; SEGMENTS - 1],
    /// Per segment, each lane's symbol frequency, [`Segments::magic`] and
    /// [`Segments::origin`]: segment 0's, then each one's XOR with the one below.
    freqs: [V16; SEGMENTS],
    magic: [V16; SEGMENTS],
    origin: [V16; SEGMENTS],
    seg: [&'static Segments; MAX_LANES],
    nbytes: [u32; MAX_LANES],
    state: [u8; MAX_LANES],
    ab: [u8; MAX_LANES],
    eab: [u8; MAX_LANES],
    q: [u8; MAX_LANES],
    nfrags: [u32; MAX_LANES],
    final_state: [u32; MAX_LANES],
    hdr3: [bool; MAX_LANES],
    flush: [bool; MAX_LANES],
    go: [bool; MAX_LANES],
    done: [bool; MAX_LANES],
    state_sum: u32,
    target: u32,
    lanes: usize,
    allow_slot0: bool,
}

impl Lanes {
    fn new(alphabet_bits: &[u8], target: u32) -> Lanes {
        let n = alphabet_bits.len();
        let mut s = Lanes {
            xh: NONE,
            xl: NONE,
            ib: NONE,
            in_rem: NONE,
            wide: [0; MAX_LANES],
            out: NONE,
            needs: NONE,
            full: NONE,
            slots: NONE,
            pending: V16(std::array::from_fn(|j| if j < n { !0 } else { 0 })),
            in_proc: NONE,
            running: NONE,
            starts: [V16([0x7fff; 16]); SEGMENTS - 1],
            freqs: [NONE; SEGMENTS],
            magic: [NONE; SEGMENTS],
            origin: [NONE; SEGMENTS],
            seg: [segments(0, 0); MAX_LANES],
            nbytes: [0; MAX_LANES],
            state: [IDLE; MAX_LANES],
            ab: [0; MAX_LANES],
            eab: [0; MAX_LANES],
            q: [0; MAX_LANES],
            nfrags: [0; MAX_LANES],
            final_state: [0; MAX_LANES],
            hdr3: [false; MAX_LANES],
            flush: [false; MAX_LANES],
            go: [true; MAX_LANES],
            done: [false; MAX_LANES],
            state_sum: 0,
            target,
            lanes: n,
            allow_slot0: true,
        };
        s.ab[..n].copy_from_slice(alphabet_bits);
        s
    }

    fn set_model(&mut self, j: usize, eab: u8, q: u8) {
        let s = segments(eab, q);
        self.seg[j] = s;
        for (k, v) in s.starts().into_iter().enumerate() {
            self.starts[k].0[j] = v;
        }
        for b in 0..SEGMENTS {
            let step = |v: u16, below: u16| if b == 0 { v } else { v ^ below };
            let k = b.saturating_sub(1);
            self.freqs[b].0[j] = step(s.freq[b] as u16, s.freq[k] as u16);
            self.magic[b].0[j] = step(s.magic(b), s.magic(k));
            self.origin[b].0[j] = step(s.origin(b), s.origin(k));
        }
    }

    fn x(&self, j: usize) -> u32 {
        u32::from(self.xh.0[j]) << 16 | u32::from(self.xl.0[j])
    }

    fn set_x(&mut self, j: usize, x: u32) {
        self.xh.0[j] = (x >> 16) as u16;
        self.xl.0[j] = x as u16;
    }

    fn left(&self, j: usize) -> u32 {
        match self.wide[j] {
            0 => self.in_rem.0[j].into(),
            wide => wide,
        }
    }

    fn set_left(&mut self, j: usize, left: u32) {
        self.wide[j] = if left > 0xffff { left } else { 0 };
        self.in_rem.0[j] = left as u16;
    }

    /// The masks that follow from lane `j`'s state.
    fn set_running(&mut self, j: usize) {
        let running = match self.state[j] {
            PROC => self.wide[j] == 0,
            state => state == DRAIN,
        };
        self.running.0[j] = 0u16.wrapping_sub(running.into());
        self.in_proc.0[j] = 0u16.wrapping_sub((self.state[j] == PROC).into());
    }

    /// Phase 1 of lane `j`, with `out_rem` symbols left to decode, as the
    /// scalar decoder runs it; `None` on an error.
    fn step_one(&mut self, j: usize, mut out_rem: u32) -> Option<()> {
        let old = self.state[j];
        match old {
            PROC | DRAIN => {
                let p1 = self.x(j);
                // An unstalled PROCESSING lane always has a buffered byte.
                let take = old == PROC && p1 < L;
                let x = if take { p1 << 8 | u32::from(self.ib.0[j]) } else { p1 };
                if take {
                    self.set_left(j, self.left(j) - 1);
                }
                self.set_x(j, x);
                if x > L && out_rem != 0 {
                    if x as u16 == 0 && !self.allow_slot0 {
                        return None;
                    }
                    let (sym, f, cf) = self.seg[j].entry(x as u16);
                    self.out.0[j] = sym as u16;
                    out_rem -= 1;
                    let next = f.wrapping_mul(x >> 16).wrapping_add(x & 0xffff).wrapping_sub(cf);
                    self.set_x(j, next);
                    self.full.0[j] = !0;
                }
                if old == PROC && self.left(j) != 0 {
                    if take {
                        self.needs.0[j] = !0;
                        self.set_running(j);
                    }
                    return Some(());
                }
                if old == DRAIN && x > L {
                    return Some(());
                }
                if old == DRAIN && self.flush[j] && !is_legal_end_state(x) {
                    return None;
                }
                if out_rem == 0 {
                    self.done[j] = true;
                    self.state[j] = IDLE;
                    self.final_state[j] = self.x(j);
                } else if old == PROC && x != L {
                    self.state[j] = DRAIN;
                } else {
                    self.state[j] = HDR0;
                    if self.flush[j] {
                        self.set_x(j, 0);
                    }
                }
            }
            IDLE => {
                if self.go[j] {
                    self.go[j] = false;
                    self.state[j] = HDR0;
                    self.set_x(j, 0);
                }
            }
            _ if self.needs.0[j] != 0 => {}
            HDR0 => {
                let b = self.ib.0[j] as u8;
                self.set_left(j, 0);
                self.state[j] = HDR1;
                self.q[j] = b & 15;
                self.hdr3[j] = b & 0x20 != 0;
                self.flush[j] = b & 0x10 != 0;
                let e = (i32::from(self.ab[j]) - i32::from(b >> 6)) & 15;
                self.nfrags[j] += 1;
                if e > 8 {
                    return None;
                }
                self.eab[j] = e as u8;
            }
            HDR1 => {
                self.set_model(j, self.eab[j], self.q[j]);
                let b = u32::from(self.ib.0[j]);
                if self.hdr3[j] {
                    self.set_left(j, b);
                    self.state[j] = HDR2;
                } else {
                    self.set_left(j, b + 1);
                    self.state[j] = PROC;
                }
            }
            _ => {
                self.set_left(j, (u32::from(self.ib.0[j]) << 8 | self.left(j) & 0xff) + 257);
                self.state[j] = PROC;
            }
        }
        self.set_running(j);
        self.state_sum = self.state_sum - u32::from(old) + u32::from(self.state[j]);
        if self.done[j] && self.full.0[j] == 0 {
            self.pending.0[j] = 0;
        }
        // Every way here has used up the byte the lane held.
        if matches!(self.state[j], HDR0 | HDR1 | HDR2 | PROC) {
            self.needs.0[j] = !0;
        }
        Some(())
    }

    /// [`Lanes::step_one`] for each lane in `lanes`: a lane has decoded `row`
    /// symbols, one more if its slot holds one, and one more if it is full.
    #[cold]
    #[inline(never)]
    fn step_lanes(&mut self, mut lanes: u32, row: u32) -> Option<()> {
        while lanes != 0 {
            let j = lanes.trailing_zeros() as usize;
            lanes &= lanes - 1;
            let ahead = u32::from(self.slots.0[j] & 1) + u32::from(self.full.0[j] & 1);
            self.step_one(j, self.target.wrapping_sub(row + ahead))?;
        }
        Some(())
    }
}

/// What the feed and the vector step change every clock, in registers; the
/// other masks change only in [`Lanes::step_lanes`].
struct Hot {
    xh: __m256i,
    xl: __m256i,
    ib: __m256i,
    in_rem: __m256i,
    out: __m256i,
    needs: __m256i,
    full: __m256i,
    slots: __m256i,
}

/// # Safety
///
/// The CPU must have AVX2, as for the other functions below with no
/// `target_feature`: they are inlined into one that has it.
#[inline(always)]
unsafe fn load16(v: &V16) -> __m256i {
    // SAFETY: V16 is 16 aligned u16, one vector.
    unsafe { _mm256_load_si256(v.0.as_ptr().cast()) }
}

#[inline(always)]
unsafe fn load8x2(low: &V8, high: &V8) -> __m256i {
    // SAFETY: V8 is 8 aligned u16, half a vector.
    unsafe {
        _mm256_inserti128_si256::<1>(
            _mm256_castsi128_si256(_mm_load_si128(low.0.as_ptr().cast())),
            _mm_load_si128(high.0.as_ptr().cast()),
        )
    }
}

impl Hot {
    #[inline(always)]
    unsafe fn load(s: &Lanes) -> Hot {
        // SAFETY: as for `load16`.
        unsafe {
            Hot {
                xh: load16(&s.xh),
                xl: load16(&s.xl),
                ib: load16(&s.ib),
                in_rem: load16(&s.in_rem),
                out: load16(&s.out),
                needs: load16(&s.needs),
                full: load16(&s.full),
                slots: load16(&s.slots),
            }
        }
    }

    #[inline(always)]
    unsafe fn store(&self, s: &mut Lanes) {
        for (to, v) in [
            (&mut s.xh, self.xh),
            (&mut s.xl, self.xl),
            (&mut s.ib, self.ib),
            (&mut s.in_rem, self.in_rem),
            (&mut s.out, self.out),
            (&mut s.needs, self.needs),
            (&mut s.full, self.full),
            (&mut s.slots, self.slots),
        ] {
            // SAFETY: as for `load16`.
            unsafe { _mm256_store_si256(to.0.as_mut_ptr().cast(), v) };
        }
    }

    /// Phase 1 of every lane in `act` at once, all of them in PROC or DRAIN
    /// with symbols left to decode, except the lanes that would end their
    /// fragment or decode slot 0: those are left as they were, and returned.
    /// `NINE` if a lane may have a ninth segment (an alphabet of 512).
    #[inline(always)]
    unsafe fn step_vector<const NINE: bool>(&mut self, s: &Lanes, act: __m256i) -> __m256i {
        // SAFETY: the caller has AVX2; the tables are V16.
        unsafe {
            let zero = _mm256_setzero_si256();
            let one = _mm256_set1_epi16(1);
            let proc_ = load16(&s.in_proc);
            let (xh, xl) = (self.xh, self.xl);
            let low = _mm256_cmpeq_epi16(_mm256_srli_epi16::<8>(xh), zero);
            let mut take = _mm256_and_si256(_mm256_and_si256(act, proc_), low);
            let rh = _mm256_or_si256(_mm256_slli_epi16::<8>(xh), _mm256_srli_epi16::<8>(xl));
            let rl = _mm256_or_si256(_mm256_slli_epi16::<8>(xl), self.ib);
            let mut xh1 = _mm256_blendv_epi8(xh, rh, take);
            let mut xl1 = _mm256_blendv_epi8(xl, rl, take);
            let mut in_rem = _mm256_add_epi16(self.in_rem, take);
            // x <= L: the high half below 256, or 256 with nothing in the low half.
            let le = _mm256_cmpeq_epi16(
                _mm256_subs_epu16(
                    _mm256_or_si256(xh1, _mm256_min_epu16(xl1, one)),
                    _mm256_set1_epi16(256),
                ),
                zero,
            );
            let mut dec = _mm256_andnot_si256(le, act);
            let proc_end = _mm256_and_si256(
                _mm256_and_si256(act, proc_),
                _mm256_cmpeq_epi16(in_rem, zero),
            );
            let drain_end = _mm256_and_si256(_mm256_andnot_si256(proc_, act), le);
            let slot0 = _mm256_and_si256(dec, _mm256_cmpeq_epi16(xl1, zero));
            let bad = _mm256_or_si256(_mm256_or_si256(proc_end, drain_end), slot0);
            if _mm256_testz_si256(bad, bad) == 0 {
                take = _mm256_andnot_si256(bad, take);
                dec = _mm256_andnot_si256(bad, dec);
                xh1 = _mm256_blendv_epi8(xh, rh, take);
                xl1 = _mm256_blendv_epi8(xl, rl, take);
                in_rem = _mm256_add_epi16(self.in_rem, take);
            }

            // The segment starts ascend, so the masks of the starts at or below
            // the slot are a run from the first: each value is the XOR of its
            // steps up to there. Balanced sums: a chain of blends would be the
            // longest path of the clock.
            let slotx = _mm256_xor_si256(xl1, _mm256_set1_epi16(i16::MIN));
            // (No closures: they lack this function's features, so without them
            // set for the whole build each intrinsic would be a call.)
            let used = if NINE { SEGMENTS } else { SEGMENTS - 1 };
            let mut below = [zero; SEGMENTS];
            for k in 1..used {
                below[k] = _mm256_cmpgt_epi16(slotx, load16(&s.starts[k - 1]));
            }
            macro_rules! xor {
                ($a:expr, $b:expr) => {
                    _mm256_xor_si256($a, $b)
                };
            }
            macro_rules! of {
                ($t:expr) => {{
                    let mut v = [load16(&$t[0]); SEGMENTS];
                    for k in 1..used {
                        v[k] = _mm256_and_si256(below[k], load16(&$t[k]));
                    }
                    let low = xor!(xor!(v[1], v[2]), xor!(v[3], v[4]));
                    let high = xor!(xor!(v[5], v[6]), xor!(v[7], v[8]));
                    let all = xor!(xor!(low, high), v[0]);
                    if NINE {
                        xor!(all, v[9])
                    } else {
                        all
                    }
                }};
            }
            let (f, m) = (of!(s.freqs), of!(s.magic));
            // From its origin, where symbol 0 would start, a segment's
            // distance over its frequency is the symbol.
            let off = _mm256_sub_epi16(xl1, of!(s.origin));
            let q = _mm256_mulhi_epu16(off, m);
            let r = _mm256_sub_epi16(off, _mm256_mullo_epi16(q, f));
            let short = _mm256_cmpeq_epi16(_mm256_max_epu16(r, f), r);
            let sym = _mm256_sub_epi16(q, short);
            let r = _mm256_sub_epi16(r, _mm256_and_si256(f, short));
            let nxl = _mm256_add_epi16(_mm256_mullo_epi16(xh1, f), r);
            let no_carry = _mm256_cmpeq_epi16(_mm256_max_epu16(nxl, r), nxl);
            let nxh = _mm256_add_epi16(_mm256_mulhi_epu16(xh1, f), _mm256_add_epi16(no_carry, one));
            self.out = _mm256_blendv_epi8(self.out, sym, dec);
            self.xh = _mm256_blendv_epi8(xh1, nxh, dec);
            self.xl = _mm256_blendv_epi8(xl1, nxl, dec);
            self.in_rem = in_rem;
            self.needs = _mm256_or_si256(self.needs, take);
            self.full = _mm256_or_si256(self.full, dec);
            bad
        }
    }
}

/// Rows `first..first + 8` of the lanes from `rows`, the symbols of a release each.
#[inline]
#[target_feature(enable = "avx2")]
fn transpose_into(
    rows: &[__m256i; 8],
    symbols: &mut [u16],
    target: usize,
    lanes: usize,
    first: usize,
) {
    let r = rows;
    let a = [
        _mm256_unpacklo_epi16(r[0], r[1]),
        _mm256_unpackhi_epi16(r[0], r[1]),
        _mm256_unpacklo_epi16(r[2], r[3]),
        _mm256_unpackhi_epi16(r[2], r[3]),
        _mm256_unpacklo_epi16(r[4], r[5]),
        _mm256_unpackhi_epi16(r[4], r[5]),
        _mm256_unpacklo_epi16(r[6], r[7]),
        _mm256_unpackhi_epi16(r[6], r[7]),
    ];
    let b = [
        _mm256_unpacklo_epi32(a[0], a[2]),
        _mm256_unpackhi_epi32(a[0], a[2]),
        _mm256_unpacklo_epi32(a[1], a[3]),
        _mm256_unpackhi_epi32(a[1], a[3]),
        _mm256_unpacklo_epi32(a[4], a[6]),
        _mm256_unpackhi_epi32(a[4], a[6]),
        _mm256_unpacklo_epi32(a[5], a[7]),
        _mm256_unpackhi_epi32(a[5], a[7]),
    ];
    // Lane k's 8 symbols in the low half of column k, lane k + 8's in the high half.
    let columns = [
        _mm256_unpacklo_epi64(b[0], b[4]),
        _mm256_unpackhi_epi64(b[0], b[4]),
        _mm256_unpacklo_epi64(b[1], b[5]),
        _mm256_unpackhi_epi64(b[1], b[5]),
        _mm256_unpacklo_epi64(b[2], b[6]),
        _mm256_unpackhi_epi64(b[2], b[6]),
        _mm256_unpacklo_epi64(b[3], b[7]),
        _mm256_unpackhi_epi64(b[3], b[7]),
    ];
    assert!(first + 8 <= target && lanes <= MAX_LANES && symbols.len() >= lanes * target);
    for (k, c) in columns.into_iter().enumerate() {
        // SAFETY: the assert keeps both stores inside `symbols`.
        unsafe {
            if k < lanes {
                _mm_storeu_si128(
                    symbols.as_mut_ptr().add(k * target + first).cast(),
                    _mm256_castsi256_si128(c),
                );
            }
            if k + 8 < lanes {
                _mm_storeu_si128(
                    symbols.as_mut_ptr().add((k + 8) * target + first).cast(),
                    _mm256_extracti128_si256::<1>(c),
                );
            }
        }
    }
}

/// [`super::decode_lanes_fast`]'s output for valid input, `None` for anything
/// else.
///
/// # Safety
///
/// The CPU must have the features [`available`] checks.
#[target_feature(enable = "avx2,bmi1,popcnt,lzcnt")]
pub unsafe fn decode(data: &[u8], alphabet_bits: &[u8], target: usize) -> Option<LaneOutput> {
    let n = alphabet_bits.len();
    if n == 0 || n > MAX_LANES || target == 0 || target > u32::MAX as usize / 2 {
        return None;
    }
    let mut symbols = Vec::new();
    symbols.try_reserve_exact(n.checked_mul(target)?).ok()?;
    symbols.resize(n * target, 0u16);
    let mut s = Lanes::new(alphabet_bits, target as u32);
    let (consumed, cycles) = run::<LANES>(&mut s, data, &mut symbols, &mut [])?;
    let stats = (0..n)
        .map(|j| LaneStats {
            bytes: s.nbytes[j],
            fragments: s.nfrags[j],
            final_state: s.final_state[j],
        })
        .collect();
    Some(LaneOutput {
        lanes: n,
        target,
        symbols,
        consumed,
        cycles,
        stats,
    })
}

/// [`super::decode_records`] for the arguments it checked, into its buffer:
/// `None` for anything [`decode`] would not return, or a symbol decoded from
/// slot 0 (the alphabet check needs those).
///
/// # Safety
///
/// The CPU must have the features [`available`] checks.
#[target_feature(enable = "avx2,bmi1,popcnt,lzcnt")]
pub unsafe fn decode_records(
    data: &[u8],
    alphabet_bits: &[u8],
    target: usize,
    per: usize,
    records: &mut [u8],
) -> Option<(usize, u64)> {
    let mut s = Lanes::new(alphabet_bits, target as u32);
    s.allow_slot0 = false;
    if per == 1 {
        run::<RECORDS1>(&mut s, data, &mut [], records)
    } else {
        run::<RECORDS2>(&mut s, data, &mut [], records)
    }
}

/// The clocks of [`decode`], the released rows going to `symbols` (`LANES`)
/// or to records of one or two symbols a lane.
#[target_feature(enable = "avx2,bmi1,popcnt,lzcnt")]
fn run<const OUT: u8>(
    s: &mut Lanes,
    data: &[u8],
    symbols: &mut [u16],
    records: &mut [u8],
) -> Option<(usize, u64)> {
    let n = s.lanes;
    let target = s.target as usize;
    if s.ab[..n].iter().any(|&ab| ab > 8) || data.is_empty() {
        return None;
    }
    let stride = n * usize::from(OUT);
    assert!(match OUT {
        LANES => symbols.len() == n * target,
        _ => records.len() >= target / usize::from(OUT) * stride + RECORD_SLACK,
    });
    let len = data.len();
    let max_cycles = 64u64
        .saturating_mul(
            (n as u64)
                .saturating_mul(target as u64)
                .saturating_add(len as u64),
        )
        .saturating_add(1000);
    let (mut pos, mut cycle, mut last_change, mut row) = (0usize, 0u64, 0u64, 0usize);
    let zero = _mm256_setzero_si256();
    let mut cur = zero;
    let mut rows = [zero; 8];
    let mut pair = [_mm_setzero_si128(); 2];
    let mut live = true;
    // SAFETY: this function has the features `Hot` and `load16` need.
    let (mut h, mut pending, mut running) =
        unsafe { (Hot::load(s), load16(&s.pending), load16(&s.running)) };
    loop {
        if cycle >= max_cycles {
            return None;
        }
        // Phase 0: the low lanes win the feeder; unserved requests and
        // occupied slots hold a lane for the clock. Only which lanes ask
        // leaves the vectors, to look up each one's rank among them.
        let blocked = _mm256_and_si256(h.full, h.slots);
        let requests = _mm256_andnot_si256(blocked, h.needs);
        let asked = mask8x2(requests);
        let (req_low, req_high) = ((asked & 0xff) as usize, (asked >> 16 & 0xff) as usize);
        let below_high = req_low.count_ones() as usize;
        let avail = (len - pos).min(FEED_WINDOW);
        let count = (below_high + req_high.count_ones() as usize).min(avail);
        let mut tail = [0u8; 2 * FEED_WINDOW];
        let from = if len - pos >= tail.len() {
            &data[pos..]
        } else {
            tail[..len - pos].copy_from_slice(&data[pos..]);
            &tail[..]
        };
        // SAFETY: `below_high` is at most 8, and `from` holds 16 bytes or more.
        let (ranks, limits, bytes) = unsafe {
            (
                load8x2(&RANKS[req_low], &RANKS[req_high]),
                load8x2(&LIMITS[avail], &LIMITS[avail.saturating_sub(below_high)]),
                _mm256_inserti128_si256::<1>(
                    _mm256_castsi128_si256(_mm_loadl_epi64(from.as_ptr().cast())),
                    _mm_loadl_epi64(from.as_ptr().add(below_high).cast()),
                ),
            )
        };
        let fed = _mm256_cmpgt_epi16(limits, ranks);
        // A lane that asks and is not fed gets a byte that nothing reads.
        h.ib = _mm256_or_si256(
            _mm256_andnot_si256(requests, h.ib),
            _mm256_shuffle_epi8(bytes, ranks),
        );
        pos += count;
        if OUT == LANES && count != 0 {
            let mut lanes = mask16(fed);
            while lanes != 0 {
                s.nbytes[lanes.trailing_zeros() as usize] += 1;
                lanes &= lanes - 1;
            }
        }
        let stalled = _mm256_or_si256(blocked, _mm256_andnot_si256(fed, requests));
        let pushes = _mm256_andnot_si256(stalled, h.full);
        h.slots = _mm256_or_si256(h.slots, pushes);
        cur = _mm256_blendv_epi8(cur, h.out, pushes);
        h.needs = _mm256_and_si256(h.needs, stalled);
        h.full = _mm256_and_si256(h.full, stalled);

        // Phase 1. A lane whose slot holds its last symbol has none to decode.
        let mut changed = false;
        let mut act = _mm256_andnot_si256(stalled, running);
        if target - row <= 1 {
            act = if target == row { zero } else { _mm256_andnot_si256(h.slots, act) };
        }
        let others = _mm256_andnot_si256(act, _mm256_andnot_si256(stalled, pending));
        // SAFETY: as above.
        let bad = unsafe {
            if OUT == LANES {
                h.step_vector::<true>(s, act)
            } else {
                h.step_vector::<false>(s, act)
            }
        };
        let scalar = _mm256_or_si256(others, bad);
        if _mm256_testz_si256(scalar, scalar) == 0 {
            let before = s.state_sum;
            // SAFETY: as above.
            unsafe { h.store(s) };
            s.step_lanes(mask16(scalar), row as u32)?;
            // SAFETY: as above.
            (h, pending, running) =
                unsafe { (Hot::load(s), load16(&s.pending), load16(&s.running)) };
            changed = s.state_sum != before;
            if _mm256_testz_si256(pending, pending) != 0 {
                live = false;
            }
        }
        if _mm256_testc_si256(h.slots, pending) != 0 {
            if _mm256_testz_si256(h.slots, h.slots) == 0 {
                if row == target {
                    return None;
                }
                if OUT == LANES {
                    rows[row & 7] = cur;
                    if row & 7 == 7 {
                        transpose_into(&rows, symbols, target, n, row - 7);
                    }
                } else {
                    let bytes = _mm256_castsi256_si128(_mm256_permute4x64_epi64::<0b11_01_10_00>(
                        _mm256_packus_epi16(cur, cur),
                    ));
                    // SAFETY: the stores end within `RECORD_SLACK` past the last record.
                    unsafe {
                        if OUT == RECORDS1 {
                            _mm_storeu_si128(records.as_mut_ptr().add(row * stride).cast(), bytes);
                        } else {
                            pair[row & 1] = bytes;
                            let at = records.as_mut_ptr().add(row / 2 * stride);
                            _mm_storeu_si128(at.cast(), _mm_unpacklo_epi8(pair[0], pair[1]));
                            _mm_storeu_si128(at.add(16).cast(), _mm_unpackhi_epi8(pair[0], pair[1]));
                        }
                    }
                }
                row += 1;
            }
            h.slots = zero;
        }
        cycle += 1;
        if !live {
            break;
        }
        if count != 0 || cycle == 1 || changed || _mm256_testz_si256(pushes, pushes) == 0 {
            last_change = cycle;
        } else if cycle - last_change > 64 {
            return None;
        }
    }
    if row != target || s.final_state[..n].iter().any(|&x| !is_legal_end_state(x)) {
        return None;
    }
    if OUT == LANES {
        for k in target & !7..target {
            let mut row = [0u16; MAX_LANES];
            // SAFETY: 16 u16 fill one vector.
            unsafe { _mm256_storeu_si256(row.as_mut_ptr().cast(), rows[k & 7]) };
            for (lane, &sym) in row[..n].iter().enumerate() {
                symbols[lane * target + k] = sym;
            }
        }
    }
    Some((pos, cycle))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_respects_the_scalar_override() {
        let supported = is_x86_feature_detected!("avx2")
            && is_x86_feature_detected!("bmi1")
            && is_x86_feature_detected!("popcnt")
            && is_x86_feature_detected!("lzcnt");
        assert_eq!(available(), supported && !cfg!(feature = "force-scalar"));
    }

    #[test]
    fn segment_search_matches_the_decode_table_for_every_slot() {
        let vector = available();
        for eab in 0..9u8 {
            for q in 0..16u8 {
                let table = model(eab, q).decode_table();
                let seg = segments(eab, q);
                for slot in 0..=u16::MAX {
                    let (sym, f, cf) = table.entry(slot);
                    assert_eq!(
                        seg.entry(slot),
                        (sym.into(), f, cf),
                        "model {eab}/{q}, slot {slot}"
                    );
                }
                if !vector {
                    continue;
                }
                // Sixteen DRAIN lanes, one slot each; slot 0 is left to the scalar step.
                for first in (16..=0x10000u32).step_by(16) {
                    let mut s = Lanes::new(&[8; 16], 2);
                    for j in 0..16 {
                        s.set_model(j, eab, q);
                        s.set_x(j, 0x0123_0000 | (first - 16 + j as u32));
                    }
                    // SAFETY: `available` said yes.
                    unsafe {
                        let mut h = Hot::load(&s);
                        let bad = h.step_vector::<true>(&s, _mm256_set1_epi16(-1));
                        assert_eq!(mask16(bad), u32::from(first == 16));
                        h.store(&mut s);
                    }
                    for j in usize::from(first == 16)..16 {
                        let slot = first - 16 + j as u32;
                        let (sym, f, cf) = table.entry(slot as u16);
                        assert_eq!(s.out.0[j], sym, "model {eab}/{q}, slot {slot}");
                        assert_eq!(
                            s.x(j),
                            f * 0x0123 + slot - cf,
                            "model {eab}/{q}, slot {slot}"
                        );
                    }
                }
            }
        }
    }
}
