//! One list of the title's textures by shape, written once by the play log's thread.

use std::collections::HashMap;
use std::sync::{Mutex, Weak};

use super::*;

/// Groups listed in the alias pool, and as many outside it. The total lines cover all of them.
const LINES: usize = 60;

/// What is copied of a texture while the table is locked.
struct One {
    at: usize,
    desc: ResourceDesc,
    data: usize,
    /// The host copy's bytes. None until its first use.
    host: Option<u64>,
    /// Subresources still in the layout they were created in, and all of them.
    /// A slice of an array that is never used stays there.
    resting: [u32; 2],
    twin: u64,
    unasked: bool,
}

#[derive(Default)]
struct Group {
    count: u32,
    made: u32,
    host: u64,
    title: u64,
    /// Title memory of those without a host copy.
    unmade: u64,
    twins: u64,
    /// Twins no host view was made of, and those the title has registered a view for.
    unasked: u64,
    unasked_viewed: u32,
    resting: [u32; 2],
}

/// Every depth twin, with the second it was last found named by a list.
static FOLLOWED: Mutex<Vec<(Weak<Twin>, Option<u32>)>> = Mutex::new(Vec::new());

/// Once for each twin, when it is made.
pub(super) fn follow_twin(twin: &Arc<Twin>) {
    FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).push((Arc::downgrade(twin), None));
}

/// The bytes of the twins made, of those a list names now, and of those one named in the last
/// 10 and 60 seconds. The texture owns one reference and each list that names the twin another,
/// until the list is reset. So a list that rests counts as a use. Only the play log's thread asks.
pub(crate) fn twins_named(second: u32) -> [u64; 4] {
    let mut bytes = [0; 4];
    FOLLOWED.lock().unwrap_or_else(|e| e.into_inner()).retain_mut(|(twin, last)| {
        let named = twin.strong_count() > 1;
        let Some(twin) = twin.upgrade() else { return false };
        if named {
            *last = Some(second);
        }
        if twin.colour_if_made().is_some() {
            let since = last.map(|last| second - last);
            let counts = [true, named, since.is_some_and(|s| s < 10), since.is_some_and(|s| s < 60)];
            for (sum, counts) in bytes.iter_mut().zip(counts) {
                *sum += if counts { twin.bytes } else { 0 };
            }
        }
        true
    });
    bytes
}

/// Whether the title holds an unordered access view of the texture at `at`.
/// The address is only a key and may be gone.
pub(crate) fn registered_uav(at: usize) -> bool {
    use crate::descriptor::{Record, View, pool_view_keys, view_of_record};
    pool_view_keys(at).into_iter().any(|key| {
        let record = Record { i: key as u32, generation: (key >> 32) as u32, carried: [0; 5] };
        matches!(view_of_record(&record), Some(View::Unordered(r, ..)) if r == at)
    })
}

/// Textures the title fills from the pager have a pool of their own and are left out.
fn collect() -> Vec<One> {
    let all = textures();
    let mut found = Vec::new();
    for &at in &all.objects {
        // SAFETY: a texture leaves the table before it is freed, under the lock held here.
        let r = unsafe { &*(at as *const Resource) };
        if matches!(r.backing, Backing::Handle(_)) || r.host.placed.load(Ordering::Relaxed) {
            continue;
        }
        let mut one = One {
            at,
            desc: r.desc,
            data: r.data() as usize,
            host: None,
            resting: [0; 2],
            twin: 0,
            unasked: false,
        };
        if let Some((copy, twin)) = r.host.made.get() {
            one.host = Some(copy.bytes);
            let created = crate::barriers::made_in(r.host.layout, r.desc.flags & 6 == 6);
            if let Ok(layouts) = copy.layouts.try_lock() {
                let total: u32 = copy.shape.iter().product();
                let resting = if layouts.each.is_empty() {
                    if layouts.all == created { total } else { 0 }
                } else {
                    layouts.each.iter().filter(|&&layout| layout == created).count() as u32
                };
                one.resting = [resting, total];
            }
            if let Some(twin) = twin
                && twin.colour_if_made().is_some()
            {
                one.twin = twin.bytes + twin.plane_if_made().map_or(0, |plane| plane.bytes);
                one.unasked = !twin.asked[0].load(Ordering::Relaxed);
            }
        }
        found.push(one);
    }
    found
}

/// Logs the groups with the most card memory. The table is locked only while its entries are copied.
pub(crate) fn log() {
    // The pool's lock is never taken together with the table's.
    let (_, pool) = crate::regions::pool_snapshot();
    let mut groups: HashMap<_, Group> = HashMap::new();
    let mut total = [Group::default(), Group::default()];
    for one in collect() {
        let d = &one.desc;
        let shared = pool.iter().any(|&(from, to)| (from..to).contains(&one.data));
        let title = footprint(d).map_or(0, |f| f.size);
        let viewed = one.unasked && registered_uav(one.at);
        let key = (
            shared,
            d.dimension,
            [d.width as u32, d.height, u32::from(d.depth_or_array_size), u32::from(d.mip_levels)],
            [d.format, d.flags, d.sample_count],
        );
        for group in [groups.entry(key).or_default(), &mut total[usize::from(shared)]] {
            group.count += 1;
            group.made += u32::from(one.host.is_some());
            group.host += one.host.unwrap_or(0);
            group.title += title;
            group.unmade += if one.host.is_none() { title } else { 0 };
            group.twins += one.twin;
            group.unasked += if one.unasked { one.twin } else { 0 };
            group.unasked_viewed += u32::from(viewed);
            group.resting = [0, 1].map(|i| group.resting[i] + one.resting[i]);
        }
    }
    let line = |shared: bool, shape: String, g: &Group| {
        let mb = |bytes: u64| format!("{:.1}", bytes as f64 / f64::from(1 << 20));
        tracing::info!(
            alias_pool = shared,
            count = g.count,
            made = g.made,
            host_mb = %mb(g.host),
            title_mb = %mb(g.title),
            unmade_mb = %mb(g.unmade),
            twins_mb = %mb(g.twins),
            twins_unasked_mb = %mb(g.unasked),
            unasked_with_view = g.unasked_viewed,
            resting = g.resting[0],
            subresources = g.resting[1],
            "play log: textures: {shape}"
        );
    };
    for (i, group) in total.iter().enumerate() {
        line(i == 1, "all".into(), group);
    }
    let mut largest: Vec<_> = groups.into_iter().collect();
    largest.sort_unstable_by_key(|(_, g)| std::cmp::Reverse(g.host + g.twins + g.unmade));
    for pool in [false, true] {
        for ((_, dimension, [w, h, d, mips], [format, flags, samples]), group) in
            largest.iter().filter(|((shared, ..), _)| *shared == pool).take(LINES)
        {
            line(
                pool,
                format!("dimension {dimension} {w}x{h}x{d} mips {mips} format {format} flags {flags:#x} samples {samples}"),
                group,
            );
        }
    }
}
