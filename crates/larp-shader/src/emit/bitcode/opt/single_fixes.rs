//! The bitcode side of `by_hash/single_fixes.rs`: fur drawn in layers, with less work for the same output.
//!
//! A fur pixel is cut where its layer lies above the hair. The title computes a whole pixel for each
//! one that shares its quad with a visible one, and reads the hair's height twice, blurred and sharp.
use std::collections::{HashMap, HashSet};

use super::super::*;

const QUAD: u32 = 123;
const FMIN: u32 = 36;
const FMAD: u32 = 46;
const SAMPLE: u32 = 60;
const SAMPLE_BIAS: u32 = 61;

/// The parts of the cut: `k * height(mix) <= layer`, with `mix = (1 - a) * sharp + a * blurred`
/// and `height(h) = (1 - s) * h + s * (1 + (h - 1)^3)`.
struct Cut {
    block: usize,
    /// The compare, and where its block goes on behind it.
    test: u32,
    at: usize,
    k: V,
    layer: V,
    s: V,
    not_s: V,
    a: V,
    not_a: V,
    blurred: V,
    /// The sharp read and all that follows from it up to the compare.
    sharp: Vec<u32>,
}

impl Module {
    pub(super) fn cheaper_fur(&mut self) {
        self.merge_repeats();
        self.leave_out_cut_values();
        let Some(cut) = self.fur_cut() else { return };
        let block = self.skip_sharp_height(cut);
        if let Some(Term::CondBr(_, colored, _)) = self.blocks[block].term {
            self.sample_early(colored);
        }
    }

    /// Buffer reads as early as their addresses are known, so that they are fetched together.
    pub(super) fn reads_together(&mut self) {
        self.move_up(0, Self::is_load);
    }

    /// The same, and the texture reads behind them.
    pub(super) fn textures_together(&mut self) {
        self.move_up(0, |m, id| m.is_load(id) || m.is_texel(id));
        self.move_up(0, Self::is_sample);
    }

    /// A loop takes the texture of one lane, reads it, and goes on with the lanes that have another
    /// one. The card can read another texture in each lane, so all read their own in one go.
    ///
    /// A quad has one texture, as its index does not vary within a triangle. So it stays whole.
    pub(super) fn read_own_textures(&mut self) {
        let yes = self.bool(true);
        let mut repl = vec![None; self.insts.len()];
        for n in 0..self.blocks.len() {
            let Some(Term::CondBr(_, next, out)) = self.blocks[n].term else {
                continue;
            };
            let body = &self.blocks[n].body;
            let handle = body.iter().find(|&&id| self.called(id) == "dx.op.createHandleFromHeap");
            let (Some(&handle), true) = (handle, next == n) else {
                continue;
            };
            // `chosen >> 5`, with `chosen = helper ? own : first` and `taken = chosen == own && waiting`.
            let mut index = self.operands_of(handle)[1];
            if let V::Inst(held) = index
                && self.called(held) == "dx.op.binary.i32"
            {
                // Held to the size of the heap.
                index = self.operands_of(held)[1];
            }
            let Some(&Op::Bin(Bin::LShr, chosen, _)) = self.op_of(index) else {
                continue;
            };
            let Some(&Op::Select(_, own, _)) = self.op_of(chosen) else {
                continue;
            };
            let same = Op::Cmp(pred::EQ, chosen, own);
            let Some(taken) = body.iter().copied().find(|&id| {
                matches!(self.insts[id as usize].op, Op::Bin(Bin::And, a, _)
                    if self.op_of(a) == Some(&same))
            }) else {
                continue;
            };
            for &phi in &self.blocks[n].phis {
                let Op::Phi(from) = &self.insts[phi as usize].op else {
                    continue;
                };
                for &(v, block) in from {
                    if block != n {
                        repl[phi as usize] = Some(v);
                    } else if let V::Inst(kept) = v
                        && let Op::Select(c, read, _) = self.insts[kept as usize].op
                        && c == V::Inst(taken)
                    {
                        repl[kept as usize] = Some(read);
                    }
                }
            }
            let V::Inst(chosen) = chosen else { continue };
            repl[chosen as usize] = Some(own);
            if let Op::Call(_, args) = &mut self.insts[handle as usize].op {
                args[3] = yes;
            }
            self.blocks[n].term = Some(Term::Br(out));
        }
        self.rewrite_values(&repl);
        self.drop_dead();
    }

    fn is_texel(&self, id: u32) -> bool {
        let name = self.called(id);
        name.starts_with("dx.op.textureLoad.") || name.starts_with("dx.op.bufferLoad.")
    }

    fn is_load(&self, id: u32) -> bool {
        let name = self.called(id);
        name.starts_with("dx.op.rawBufferLoad.") || name.starts_with("dx.op.cbufferLoadLegacy.")
    }

    fn dx_args(&self, v: V, name: &str, code: u32) -> Option<&[V]> {
        let Op::Call(f, args) = self.op_of(v)? else {
            return None;
        };
        let right =
            self.funcs[*f as usize].name == name && self.int_value(args[0]) == Some(code.into());
        right.then_some(&args[1..])
    }

    fn operands_of(&self, id: u32) -> Vec<V> {
        let mut all = Vec::new();
        for_each_operand(&self.insts[id as usize].op, |v| all.push(v));
        all
    }

    /// Nothing of a cut pixel is written. So a value chosen for it is not needed, as long as the
    /// value reaches outputs alone: no neighbor, texture or branch reads it.
    fn leave_out_cut_values(&mut self) {
        let mut users = HashMap::<V, Vec<u32>>::new();
        let mut asked = HashSet::new();
        let mut cut = None;
        for b in &self.blocks {
            for &id in b.phis.iter().chain(&b.body) {
                for v in self.operands_of(id) {
                    users.entry(v).or_default().push(id);
                }
            }
            if let Some(Term::CondBr(c, ..)) = b.term {
                asked.insert(c);
            }
            let call = |id: &&u32, name| matches!(&self.insts[**id as usize].op, Op::Call(f, _) if self.funcs[*f as usize].name == name);
            if b.body.iter().any(|id| call(&id, "dx.op.storeOutput.f32"))
                && let Some(&id) = b.body.iter().find(|id| call(id, "dx.op.discard"))
                && let Op::Call(_, args) = &self.insts[id as usize].op
            {
                cut = Some(args[1]);
            }
        }
        let Some(cut) = cut else { return };
        let outputs_alone = |id: u32| {
            let mut seen = HashSet::from([id]);
            let mut todo = vec![id];
            while let Some(id) = todo.pop() {
                if asked.contains(&V::Inst(id)) {
                    return false;
                }
                for &user in users.get(&V::Inst(id)).into_iter().flatten() {
                    match &self.insts[user as usize].op {
                        Op::Call(f, _) => match self.funcs[*f as usize].name.as_str() {
                            "dx.op.storeOutput.f32" => continue,
                            "dx.op.unary.f32" | "dx.op.binary.f32" | "dx.op.tertiary.f32"
                            | "dx.op.tertiary.i32" => {}
                            _ => return false,
                        },
                        Op::Bin(..) | Op::Cast(..) | Op::Cmp(..) | Op::Select(..) | Op::Phi(_) => {}
                        _ => return false,
                    }
                    if seen.insert(user) {
                        todo.push(user);
                    }
                }
            }
            true
        };
        let kept = |v: V| matches!(self.op_of(v), Some(&Op::Bin(Bin::Xor, x, one)) if x == cut && self.int_value(one).is_some_and(|k| k != 0));
        let mut repl = vec![None; self.insts.len()];
        for &id in self.blocks.iter().flat_map(|b| &b.body) {
            let other = match self.insts[id as usize].op {
                Op::Select(c, _, visible) if c == cut => visible,
                Op::Select(c, visible, _) if kept(c) => visible,
                Op::Bin(Bin::Or, x, y) if x == cut => y,
                Op::Bin(Bin::Or, x, y) if y == cut => x,
                Op::Bin(Bin::And, x, y) if kept(x) => y,
                Op::Bin(Bin::And, x, y) if kept(y) => x,
                _ => continue,
            };
            if outputs_alone(id) {
                repl[id as usize] = Some(other);
            }
        }
        for b in &mut self.blocks {
            b.body.retain(|&id| repl[id as usize].is_none());
        }
        self.rewrite_values(&repl);
        self.drop_dead();
    }

    fn fur_cut(&self) -> Option<Cut> {
        let is = |v: V, bits: u32| self.f32_value(v).map(f32::to_bits) == Some(bits);
        let one = 1f32.to_bits();
        let less = |v: V, from: u32| match self.op_of(v) {
            Some(&Op::Bin(Bin::Sub, x, y)) if is(x, from) => Some(y),
            _ => None,
        };
        let mad = |v: V| {
            self.dx_args(v, "dx.op.tertiary.f32", FMAD)
                .map(|a| [a[0], a[1], a[2]])
        };
        let read = |v: V, name: &str, code: u32| match self.op_of(v) {
            Some(&Op::Extract(read, 0)) => self.dx_args(read, name, code).map(|_| read),
            _ => None,
        };
        let (block, at, test) = self.blocks.iter().enumerate().find_map(|(b, block)| {
            let at = block.body.iter().position(
                |&id| matches!(self.insts[id as usize].op, Op::Cmp(pred::OGE, zero, x) if is(zero, 0) && mad(x).is_some()),
            )?;
            Some((b, at, block.body[at]))
        })?;
        let Op::Cmp(_, _, x) = self.insts[test as usize].op else {
            return None;
        };
        let [k, height, minus_layer] = mad(x)?;
        let layer = less(minus_layer, 0x8000_0000)?;
        let [not_s, mix, bent] = mad(height)?;
        let s = less(not_s, one)?;
        let [not_a, sharp, soft] = mad(mix)?;
        let a = less(not_a, one)?;
        let (Some(&Op::Bin(Bin::Mul, x, y)), Some(&Op::Bin(Bin::Mul, p, q))) =
            (self.op_of(soft), self.op_of(bent))
        else {
            return None;
        };
        let blurred = if x == a {
            y
        } else if y == a {
            x
        } else {
            return None;
        };
        read(blurred, "dx.op.sampleBias.f32", SAMPLE_BIAS)?;
        let V::Inst(read) = read(sharp, "dx.op.sample.f32", SAMPLE)? else {
            return None;
        };
        if p != s && q != s {
            return None;
        }
        let body = &self.blocks[block].body;
        let mut follows = vec![read];
        for &id in &body[body.iter().position(|&id| id == read)?..=at] {
            if self
                .operands_of(id)
                .iter()
                .any(|v| follows.iter().any(|&f| *v == V::Inst(f)))
            {
                follows.push(id);
            }
        }
        let known = [k, layer, s, not_s, a, not_a, soft]
            .iter()
            .all(|v| follows.iter().all(|&f| *v != V::Inst(f)));
        (known && follows.last() == Some(&test)).then_some(Cut {
            block,
            test,
            at,
            k,
            layer,
            s,
            not_s,
            a,
            not_a,
            blurred: soft,
            sharp: follows,
        })
    }

    /// `k * height(h)`.
    fn fur_height(&mut self, c: &Cut, h: V) -> V {
        let (b, f) = (c.block, self.float());
        let [one, minus] = [1f32, -1.].map(|x| self.f32(x.to_bits()));
        let under = self.bin(b, Bin::Add, minus, h);
        let square = self.bin(b, Bin::Mul, under, under);
        let bent = self.emit_dx_op(
            b,
            "tertiary.f32",
            Attr::ReadNone,
            f,
            FMAD,
            &[square, under, one],
        );
        let bent = self.bin(b, Bin::Mul, c.s, bent);
        let height = self.emit_dx_op(
            b,
            "tertiary.f32",
            Attr::ReadNone,
            f,
            FMAD,
            &[c.not_s, h, bent],
        );
        self.bin(b, Bin::Mul, c.k, height)
    }

    /// The sharp height lies between 0 and 1. So the blurred one alone gives a lowest and a highest
    /// mix. Where these agree for every pixel of the quad, helpers included, the sharp read is left
    /// out. The margin of 0.001 is far above the rounding.
    ///
    /// The programs with alpha clip need the mix later as well. Skipping it only for quads without a
    /// visible pixel gave no steady gain, so they keep the read.
    ///
    /// Returns the block that the program goes on from.
    fn skip_sharp_height(&mut self, c: Cut) -> usize {
        let b = c.block;
        let sharp: HashSet<V> = c.sharp.iter().map(|&id| V::Inst(id)).collect();
        let (test, rest) = (V::Inst(c.test), self.blocks[b].body[c.at + 1..].to_vec());
        let mix_needed = self.blocks.iter().enumerate().any(|(n, block)| {
            let body = if n == b { &rest } else { &block.body };
            body.iter().chain(&block.phis).any(|&id| {
                self.operands_of(id).iter().any(|v| *v != test && sharp.contains(v))
            })
        });
        if mix_needed {
            return b;
        }

        self.blocks[b].body.truncate(c.at + 1);
        self.blocks[b]
            .body
            .retain(|&id| !sharp.contains(&V::Inst(id)));
        let (f, i1, i32t) = (self.float(), self.int(1), self.int(32));
        let [zero, one, four, margin, minus] =
            [0f32, 1., 4., 0.001, -0.001].map(|x| self.f32(x.to_bits()));
        let [none, unsure, seen, both] = [0, 1, 2, 3].map(|x| self.i32(x));
        let highest = self.bin(b, Bin::Add, c.blurred, c.not_a);
        let highest = self.emit_dx_op(b, "binary.f32", Attr::ReadNone, f, FMIN, &[highest, one]);
        let highest = self.fur_height(&c, highest);
        let highest = self.bin(b, Bin::Add, highest, margin);
        let mut cut = self.cmp(b, pred::OLT, highest, c.layer);
        let mut valid = self.cmp(b, pred::OGE, c.a, zero);
        for (x, p, y) in [
            (c.a, pred::OLE, one),
            (c.s, pred::OGE, zero),
            (c.s, pred::OLE, one),
            (c.k, pred::OGE, zero),
            (c.k, pred::OLT, four),
        ] {
            let holds = self.cmp(b, p, x, y);
            valid = self.bin(b, Bin::And, valid, holds);
        }
        cut = self.bin(b, Bin::And, cut, valid);
        let helper = self.emit_dx_op(b, "isHelperLane.i1", Attr::ReadOnly, i1, 221, &[]);
        let unseen = self.bin(b, Bin::Or, cut, helper);
        let mut state = self.select(b, unseen, none, seen);
        let lowest = self.fur_height(&c, c.blurred);
        let lowest = self.bin(b, Bin::Add, lowest, minus);
        let visible = self.cmp(b, pred::OGT, lowest, c.layer);
        let visible = self.bin(b, Bin::And, visible, valid);
        let sure = self.bin(b, Bin::Or, cut, visible);
        let open = self.select(b, sure, none, unsure);
        state = self.bin(b, Bin::Or, state, open);
        for across in [0, 1] {
            let across = self.i8(across);
            let other = self.emit_dx_op(
                b,
                "quadOp.i32",
                Attr::NoUnwind,
                i32t,
                QUAD,
                &[state, across],
            );
            state = self.bin(b, Bin::Or, state, other);
        }
        let term = self.blocks[b].term.take();
        let read = self.new_block();
        self.blocks[read].body = c.sharp.clone();
        // The compare keeps its number as the join of both ways.
        let join = self.new_block();
        let copy = self.insts.len() as u32;
        self.insts.push(self.insts[c.test as usize].clone());
        *self.blocks[read].body.last_mut().unwrap() = copy;
        self.insts[c.test as usize].op = Op::Phi(vec![(cut, b), (V::Inst(copy), read)]);
        self.blocks[join] = Block {
            phis: vec![c.test],
            body: rest,
            term,
        };
        for next in successors(term).to_vec() {
            for id in self.blocks[next].phis.clone() {
                if let Op::Phi(from) = &mut self.insts[id as usize].op {
                    from.iter_mut()
                        .filter(|x| x.1 == b)
                        .for_each(|x| x.1 = join);
                }
            }
        }
        self.terminate(read, Term::Br(join));
        let open = self.cmp(b, pred::EQ, state, both);
        self.terminate(b, Term::CondBr(open, read, join));
        join
    }

    fn is_sample(&self, id: u32) -> bool {
        matches!(
            self.called(id),
            "dx.op.sample.f32" | "dx.op.sampleBias.f32" | "dx.op.sampleLevel.f32"
        )
    }

    /// Calculations and reads that give the same wherever they stand. None of the programs writes a
    /// buffer.
    fn is_plain(&self, id: u32) -> bool {
        match &self.insts[id as usize].op {
            Op::Bin(..) | Op::Cast(..) | Op::Cmp(..) | Op::Select(..) | Op::Extract(..) => true,
            Op::Call(..) => [
                "dx.op.unary.",
                "dx.op.binary.",
                "dx.op.tertiary.",
                "dx.op.loadInput.",
                "dx.op.createHandleFrom",
                "dx.op.legacyF16ToF32",
                "dx.op.isSpecialFloat.",
                "dx.op.annotateHandle",
                "dx.op.cbufferLoadLegacy.",
                "dx.op.rawBufferLoad.",
            ]
            .iter()
            .any(|name| self.called(id).starts_with(name)),
            _ => false,
        }
    }

    fn called(&self, id: u32) -> &str {
        match &self.insts[id as usize].op {
            Op::Call(f, _) => &self.funcs[*f as usize].name,
            _ => "",
        }
    }

    /// Whether a way from `from` to the end leaves `past` aside.
    fn avoids(&self, from: usize, past: usize) -> bool {
        let (mut seen, mut todo) = (HashSet::new(), vec![from]);
        while let Some(n) = todo.pop() {
            if n == past || !seen.insert(n) {
                continue;
            }
            let next = successors(self.blocks[n].term).to_vec();
            if next.is_empty() {
                return true;
            }
            todo.extend(next);
        }
        false
    }

    /// Takes a repeated value from the first place. This includes texture reads, whose level comes from
    /// the neighbors: the branches between their places are taken by whole quads.
    fn merge_repeats(&mut self) {
        let idom = self.dominator_tree().idom;
        let order = Self::outer_first(&idom);
        let mut repl = vec![None; self.insts.len()];
        let mut seen = HashMap::<(Ty, Op), Vec<(V, usize)>>::new();
        for &n in &order {
            for id in self.blocks[n].body.clone() {
                if !self.is_plain(id) && !self.is_sample(id) {
                    continue;
                }
                map_operands(&mut self.insts[id as usize].op, |v| {
                    if let V::Inst(i) = *v
                        && let Some(first) = repl[i as usize]
                    {
                        *v = first;
                    }
                });
                let inst = &self.insts[id as usize];
                let firsts = seen.entry((inst.ty, inst.op.clone())).or_default();
                let first = firsts.iter().find(|(_, at)| Self::dominates(&idom, *at, n));
                match first {
                    Some(&(v, _)) => repl[id as usize] = Some(v),
                    None => firsts.push((V::Inst(id), n)),
                }
            }
        }
        for b in &mut self.blocks {
            b.body.retain(|&id| repl[id as usize].is_none());
        }
        self.rewrite_values(&repl);
        self.drop_dead();
    }

    /// The reached blocks, each behind those that dominate it.
    fn outer_first(idom: &[usize]) -> Vec<usize> {
        let reached = |n: &usize| idom[*n] != usize::MAX;
        let mut order: Vec<usize> = (0..idom.len()).filter(reached).collect();
        order.sort_by_cached_key(|&n| {
            let above = (0..idom.len()).filter(reached);
            above.filter(|&d| Self::dominates(idom, d, n)).count()
        });
        order
    }

    /// Moves reads up to the first block that has their operands. Only to a block that the same
    /// pixels run, at `floor` or behind it.
    fn move_up(&mut self, floor: usize, is_read: fn(&Self, u32) -> bool) {
        let idom = self.dominator_tree().idom;
        let mut home = HashMap::new();
        for (n, block) in self.blocks.iter().enumerate() {
            home.extend(block.phis.iter().chain(&block.body).map(|&id| (id, n)));
        }
        let inputs = |id: u32| {
            self.operands_of(id)
                .into_iter()
                .filter_map(|v| match v {
                    V::Inst(i) => Some(i),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let mut to = HashMap::<u32, usize>::new();
        for n in (0..self.blocks.len()).filter(|&n| idom[n] != usize::MAX) {
            for &id in self.blocks[n].body.iter().filter(|&&id| is_read(self, id)) {
                let mut at = n;
                let mut best = n;
                while at != floor && Self::dominates(&idom, floor, at) {
                    at = idom[at];
                    // All it needs has to be there, or be able to come along.
                    let (mut seen, mut todo) = (HashSet::new(), inputs(id));
                    let mut ready = true;
                    while let Some(i) = todo.pop() {
                        if !seen.insert(i) || Self::dominates(&idom, home[&i], at) {
                            continue;
                        }
                        ready &= is_read(self, i) || self.is_plain(i);
                        todo.extend(inputs(i));
                    }
                    if !ready {
                        break;
                    }
                    if !self.avoids(at, n) {
                        best = at;
                    }
                }
                if best == n {
                    continue;
                }
                let mut todo = vec![id];
                while let Some(i) = todo.pop() {
                    let now = to.get(&i).copied().unwrap_or(home[&i]);
                    if !Self::dominates(&idom, now, best) {
                        to.insert(i, best);
                        todo.extend(inputs(i));
                    }
                }
            }
        }
        // Outer blocks first, so that what moves keeps its order.
        for n in Self::outer_first(&idom) {
            for id in std::mem::take(&mut self.blocks[n].body) {
                let at = to.get(&id).copied().unwrap_or(n);
                self.blocks[at].body.push(id);
            }
        }
    }

    /// Moves texture samples up, so that they are fetched together. In each block they and what
    /// they need go before the rest.
    fn sample_early(&mut self, floor: usize) {
        self.move_up(floor, Self::is_sample);
        let idom = self.dominator_tree().idom;
        let order = Self::outer_first(&idom);
        for &n in order.iter().filter(|&&n| Self::dominates(&idom, floor, n)) {
            let body = std::mem::take(&mut self.blocks[n].body);
            let mut needed = HashSet::new();
            for &id in body.iter().rev() {
                if self.is_sample(id) || needed.contains(&V::Inst(id)) {
                    needed.insert(V::Inst(id));
                    needed.extend(self.operands_of(id));
                }
            }
            let (mut first, rest): (Vec<u32>, Vec<u32>) =
                body.iter().partition(|&&id| needed.contains(&V::Inst(id)));
            let fine = first.iter().all(|&id| self.is_sample(id) || self.is_plain(id));
            first.extend(rest);
            self.blocks[n].body = if fine { first } else { body };
        }
    }
}
