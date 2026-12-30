// The lowering side of `by_hash/single_fixes.rs`.
use super::*;

impl Lower<'_> {
    /// The console's product of `a` and `b` for a listed instruction: 0 if one of them is 0, also
    /// against infinity and NaN. The compare is with -0.0. That is the same test, but
    /// `simplify_legacy_muls` does not know it and so keeps the guard.
    pub(super) fn exact_product(&mut self, inst: &Inst, a: V, b: V) -> Option<V> {
        use crate::emit::by_hash;
        if !by_hash::single_fixes::exact_product(by_hash::current_hash(), inst.machine.offset) {
            return None;
        }
        let c = self.cur;
        let m = &mut self.s.m;
        let (zero, minus) = (m.f32(0), m.f32(0x8000_0000));
        let [a_zero, b_zero] = [a, b].map(|x| m.cmp(c, pred::OEQ, x, minus));
        let either = m.bin(c, Bin::Or, a_zero, b_zero);
        let product = m.bin(c, Bin::Mul, a, b);
        Some(m.select(c, either, zero, product))
    }

    /// Replaces the packed byte of a listed store with the byte the lighting reads.
    pub(super) fn lit_store(&mut self, inst: &Inst, vals: &mut [V]) {
        use crate::emit::by_hash;
        if by_hash::single_fixes::lit_store(by_hash::current_hash(), inst.machine.offset) {
            let packed = self.s.m.cast(self.cur, Cast::Bitcast, vals[0], self.s.t.i32);
            let lit = self.lit_byte(packed);
            let lit = self.s.m.cast(self.cur, Cast::Bitcast, lit, self.s.t.f32);
            vals.fill(lit);
        }
    }

    /// `lit_byte` of shaders/replace/shadow_atlas_byte.hlsli.
    fn lit_byte(&mut self, p: V) -> V {
        const ONE: u32 = 63 * 63;
        let c = self.cur;
        let m = &mut self.s.m;
        let [zero, one, two, low2, low6, full, unit, dark] =
            [0, 1, 2, 3, 63, 255, ONE, 7 * ONE].map(|v| m.i32(v));
        let q = m.bin(c, Bin::LShr, p, two);
        let q = m.bin(c, Bin::And, q, low6);
        let k = m.bin(c, Bin::And, p, low2);
        let n = m.bin(c, Bin::Mul, q, q);
        let n = m.bin(c, Bin::Mul, n, full);
        // step * min((n + ONE) / (step * ONE), most) + tail
        let [new, young, settled] = [(4, 63, 1), (8, 31, 3), (2, 127, 0)].map(|(step, most, tail)| {
            let [by, most, step, tail] = [step * ONE, most, step, tail].map(|v| m.i32(v));
            let x = m.bin(c, Bin::Add, n, unit);
            let x = m.bin(c, Bin::UDiv, x, by);
            let over = m.cmp(c, pred::IUGT, x, most);
            let x = m.select(c, over, most, x);
            let x = m.bin(c, Bin::Mul, x, step);
            m.bin(c, Bin::Add, x, tail)
        });
        let white = m.cmp(c, pred::EQ, q, low6);
        let settled = m.select(c, white, full, settled);
        let is_one = m.cmp(c, pred::EQ, k, one);
        let bright = m.cmp(c, pred::IUGE, n, dark);
        let is_young = m.bin(c, Bin::And, is_one, bright);
        let rest = m.select(c, is_young, young, settled);
        let is_new = m.cmp(c, pred::EQ, k, zero);
        m.select(c, is_new, new, rest)
    }
}
