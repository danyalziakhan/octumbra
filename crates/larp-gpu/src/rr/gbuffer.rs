//! Watches `OMSetRenderTargets` bindings to track the title's G-buffer pass at render
//! size (or any pass named by `LARP_RR_GBUFFER`), plus optional `LARP_RR_PROBE=<n>`
//! binding dump to inspect target formats on unknown scenes/builds.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{Mutex, OnceLock};

use smallvec::SmallVec;

use super::Map;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Slot {
    resource: usize,
    view_format: u32,
    format: u32,
    width: u64,
    height: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Bound {
    pub frame: u64,
    pub slots: SmallVec<[usize; 8]>,
    pub size: [u32; 2],
    depth: Depth,
}

/// The depth texture of a pass, which tells the title's views apart. A mirror has the size and the
/// formats of the main view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Depth {
    resource: usize,
    /// Another texture of the title may name the same memory.
    memory: u64,
}

impl Depth {
    /// `resource`: a live texture of the title, or 0.
    pub(crate) fn of(resource: usize) -> Self {
        Self { resource, memory: crate::resource::memory_of(resource as crate::object::This) }
    }

    fn same_memory(self, other: Self) -> bool {
        self.memory != 0 && self.memory == other.memory
    }
}

const MAX_CACHED_SIZES: usize = 8;

#[derive(Default)]
struct SizeCache {
    entries: Vec<Bound>,
}

impl SizeCache {
    /// Lists can be recorded out of order, so an older frame never takes a newer one's place.
    // After Vodka Continued, commit cb8eccc3 (GPL-3.0-or-later).
    fn record(&mut self, bound: Bound) {
        // The last one stays last: it wins among those of one frame.
        if let Some(index) = self.entries.iter().position(|e| e.size == bound.size && e.depth == bound.depth) {
            if bound.frame < self.entries[index].frame {
                return;
            }
            self.entries.remove(index);
        } else if self.entries.len() >= MAX_CACHED_SIZES
            && let Some((oldest, _)) = self.entries.iter().enumerate().min_by_key(|(_, e)| e.frame)
        {
            if bound.frame < self.entries[oldest].frame {
                return;
            }
            self.entries.remove(oldest);
        }
        self.entries.push(bound);
    }

    fn reset(&mut self, keep_frame: Option<u64>) {
        self.entries.retain(|bound| Some(bound.frame) == keep_frame);
    }

    // Present can advance between binding and dispatch. Keep all sizes
    // stamped with the newest fresh frame, never an older scene's sizes.
    fn camera_cut(&mut self, now: u64, limit: u64) -> Option<u64> {
        let newest = self.entries.iter().map(|b| b.frame).max().filter(|&frame| frame >= now.saturating_sub(limit));
        self.reset(newest);
        newest
    }

    /// The newest pass at `render` that drew into `depth`. Without one no older than `limit` frames
    /// behind the newest of all, that newest one.
    fn latest_for(&self, render: [u32; 2], depth: Depth, limit: u64) -> Option<Bound> {
        let newest = |fits: &dyn Fn(&Bound) -> bool| {
            self.entries.iter().filter(|b| b.size == render && fits(b)).max_by_key(|b| b.frame)
        };
        let any = newest(&|_| true)?;
        let fresh = |b: &Bound| b.frame.saturating_add(limit) >= any.frame;
        let own = newest(&|b| fresh(b) && b.depth.resource != 0 && b.depth.resource == depth.resource)
            .or_else(|| newest(&|b| fresh(b) && b.depth.same_memory(depth)));
        Some(own.unwrap_or(any).clone())
    }

    /// Passes at `render` of the newest frame there, and whether one of them drew into `depth`.
    fn views(&self, render: [u32; 2], depth: Depth) -> (usize, bool) {
        let at = || self.entries.iter().filter(|b| b.size == render);
        let newest = at().map(|b| b.frame).max().unwrap_or_default();
        let own = |b: &Bound| b.depth.resource == depth.resource || b.depth.same_memory(depth);
        (at().filter(|b| b.frame == newest).count(), at().any(own))
    }

    fn latest(&self) -> Option<Bound> {
        self.entries.iter().max_by_key(|b| b.frame).cloned()
    }
}

static LATEST: Mutex<SizeCache> = Mutex::new(SizeCache { entries: Vec::new() });

pub(super) fn reset(keep_frame: Option<u64>) {
    LATEST.lock().unwrap_or_else(|e| e.into_inner()).reset(keep_frame);
}

/// Unlike a target rebuild, a dispatch reset follows the current scene's
/// bindings. Keep hit distance and camera data recorded with them or later.
pub(crate) fn camera_cut(now: u64, upscale: u64) {
    super::hit::cut(upscale);
    let kept = LATEST.lock().unwrap_or_else(|e| e.into_inner()).camera_cut(now, super::fresh_frames());
    let stale = |frame: u64| kept.is_none_or(|first| frame < first);
    let _ = super::HIT.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(_, frame)| *frame < upscale);
    let _ = super::VIEW.lock().unwrap_or_else(|e| e.into_inner()).take_if(|(_, frame)| *frame < upscale);
    super::water::forget(stale);
}

pub(crate) fn latest() -> Option<Bound> {
    LATEST.lock().unwrap_or_else(|e| e.into_inner()).latest()
}

/// The title's pass of the view whose depth is `depth`.
pub(crate) fn latest_for(render: [u32; 2], depth: Depth) -> Option<Bound> {
    static SAID: AtomicBool = AtomicBool::new(false);
    let cache = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    let found = cache.latest_for(render, depth, super::fresh_frames());
    if !SAID.load(Relaxed) && let (views @ 2.., by_depth) = cache.views(render, depth) {
        drop(cache);
        SAID.store(true, Relaxed);
        tracing::info!(views, by_depth, "Ray Reconstruction: several views of the render size, told apart by their depth");
    }
    found
}

pub(crate) fn pass_key(formats: &[u32]) -> String {
    let formats: Vec<String> = formats.iter().map(|&f| if f == 0 { "_".to_owned() } else { f.to_string() }).collect();
    format!("pass:{}", formats.join("/"))
}

/// Whether a binding's pass key is wanted: by the first match's log line
/// (until `logged`) or by an active probe. A matched G-buffer pass is bound
/// each frame, and its key otherwise goes nowhere.
fn should_format_pass_key(logged: bool, probe_active: bool) -> bool {
    !logged || probe_active
}

/// The probe observes all passes. Normal tracking needs a depth view and
/// exactly the configured number of color slots, including null slots.
pub(crate) fn active(targets: usize, has_depth: bool) -> bool {
    probe_frames().is_some() || tracking_map(targets, has_depth && super::ready(), super::map).is_some()
}

// Only the parsed layout is fixed for the run. Recheck readiness at each
// binding and again once the host views have been resolved.
fn tracking_map<'a>(
    targets: usize,
    eligible: bool,
    configured: impl FnOnce() -> Option<Result<&'a Map, &'a str>>,
) -> Option<&'a Map> {
    if !eligible {
        return None;
    }
    configured()?.ok().filter(|map| map.pass.len() == targets)
}

fn probe_frames() -> Option<u64> {
    static FRAMES: OnceLock<Option<u64>> = OnceLock::new();
    let frames = (*FRAMES.get_or_init(|| {
        let val = std::env::var("LARP_RR_PROBE").or_else(|_| std::env::var("DARNER_RR_PROBE")).ok()?;
        match val.trim().parse::<u64>().ok()? {
            0 => None,
            1 => Some(120),
            n => Some(n.min(10_000)),
        }
    }))?;
    (!PROBE.finished.load(Relaxed) && super::has_evaluated()).then_some(frames)
}

fn probe_dir() -> PathBuf {
    std::env::var_os("LARP_RR_PROBE_DIR")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

#[derive(Default)]
struct Entry {
    count: u64,
    first_order: usize,
    last_frame: u64,
    depth_format: u32,
    depth_resource: usize,
    example: Vec<Slot>,
}

struct Probe {
    frames: u64,
    first_frame: Option<u64>,
    bindings: u64,
    entries: BTreeMap<String, Entry>,
}

#[derive(Default)]
struct Capture {
    finished: AtomicBool,
    probe: Mutex<Option<Probe>>,
}

static PROBE: Capture = Capture { finished: AtomicBool::new(false), probe: Mutex::new(None) };
const G_BUFFER_LIKE: (usize, u64, u32) = (3, 640, 360);

fn looks_like_gbuffer(slots: &[Slot]) -> bool {
    let mut live = 0;
    for slot in slots.iter().filter(|s| s.resource != 0) {
        if slot.width < G_BUFFER_LIKE.1 || slot.height < G_BUFFER_LIKE.2 {
            return false;
        }
        live += 1;
    }
    live >= G_BUFFER_LIKE.0
}

fn fits(slots: &[Slot], map: &Map, has_depth: bool) -> Option<[u32; 2]> {
    if !has_depth || slots.len() != map.pass.len() {
        return None;
    }
    if !slots.iter().zip(&map.pass).all(|(s, &f)| {
        if f == 0 { s.resource == 0 } else { s.resource != 0 && s.view_format == f }
    }) {
        return None;
    }
    let mut size: Option<[u32; 2]> = None;
    for (_, slot) in map.slots() {
        let s = slots.get(slot)?;
        if s.resource == 0 || s.width == 0 || s.height == 0 {
            return None;
        }
        let target = [u32::try_from(s.width).ok()?, s.height];
        if *size.get_or_insert(target) != target {
            return None;
        }
    }
    size
}

impl Capture {
    fn record(
        &self,
        frame: u64,
        slots: &[Slot],
        depth_resource: usize,
        depth_format: u32,
        key: &str,
        frames: u64,
    ) -> Option<(u64, Probe)> {
        let mut guard = self.probe.lock().unwrap_or_else(|e| e.into_inner());
        // A different thread may have finished between the binding check and this lock.
        if self.finished.load(Relaxed) {
            return None;
        }
        let probe = guard.get_or_insert_with(|| Probe {
            frames,
            first_frame: None,
            bindings: 0,
            entries: BTreeMap::new(),
        });
        if probe.first_frame.is_none() {
            if !looks_like_gbuffer(slots) {
                return None;
            }
            probe.first_frame = Some(frame);
        }
        let first = probe.first_frame.unwrap_or(frame);
        if frame < first + probe.frames {
            probe.bindings += 1;
            let order = probe.entries.len() + 1;
            let entry = probe.entries.entry(key.to_owned()).or_insert_with(|| Entry {
                first_order: order,
                ..Default::default()
            });
            entry.count += 1;
            entry.last_frame = frame;
            entry.depth_format = depth_format;
            entry.depth_resource = depth_resource;
            slots.clone_into(&mut entry.example);
            return None;
        }
        self.finished.store(true, Relaxed);
        guard.take().map(|probe| (first, probe))
    }
}

fn record_probe(frame: u64, slots: &[Slot], depth_resource: usize, depth_format: u32, key: &str, frames: u64) {
    if let Some((start, probe)) = PROBE.record(frame, slots, depth_resource, depth_format, key, frames) {
        let end = start + probe.frames - 1;
        let mut rows: Vec<_> = probe.entries.iter().collect();
        rows.sort_by_key(|(_, e)| (std::cmp::Reverse(e.count), e.first_order));
        let mut body = String::new();
        let _ = writeln!(body, "# Ray Reconstruction G-buffer probe: {} bindings across frames {start}..{}", probe.bindings, start + probe.frames);
        for (k, e) in rows {
            let _ = writeln!(body, "{}  (count={}, order={}, last_frame={}, depth={:#x} f{})", k, e.count, e.first_order, e.last_frame, e.depth_resource, e.depth_format);
            for (i, s) in e.example.iter().enumerate() {
                let _ = writeln!(body, "  slot {i}: res={:#x} view=f{} tex=f{} {}x{}", s.resource, s.view_format, s.format, s.width, s.height);
            }
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let path = probe_dir().join(format!("rr-gbuffer-{secs}.txt"));
        match std::fs::write(&path, body) {
            Ok(()) => tracing::info!(path = %path.display(), frames = format_args!("{start}..={end}"), "LARP_RR_PROBE: wrote G-buffer bindings"),
            Err(e) => tracing::warn!(path = %path.display(), "LARP_RR_PROBE: write failed: {e}"),
        }
    }
}

/// Inspects an `OMSetRenderTargets` binding with `(resource_address, rtv_view_format)` per slot.
pub(crate) fn bound(slots: &[(usize, u32)], depth_resource: usize, depth_format: u32, complete: bool) {
    let eligible = complete && depth_resource != 0 && super::ready();
    let map = tracking_map(slots.len(), eligible, super::map).filter(|map| {
        slots.iter().zip(&map.pass).all(|(&(resource, format), &expected)| {
            if resource == 0 { expected == 0 } else { expected != 0 && (format == 0 || format == expected) }
        })
    });
    let want_probe = probe_frames();
    if map.is_none() && want_probe.is_none() {
        return;
    }
    // D3D12 binds 8 render targets at most: no allocation for a binding.
    let resolved: SmallVec<[Slot; 8]> = slots
        .iter()
        .map(|&(resource, view_format)| {
            let Some(held) = crate::resource::held_texture(resource) else {
                return Slot { resource: 0, view_format: 0, format: 0, width: 0, height: 0 };
            };
            let Some(host_tex) = crate::resource::host_copy_made(held.get()) else {
                return Slot { resource: 0, view_format: 0, format: 0, width: 0, height: 0 };
            };
            // SAFETY: live host texture while `held` keeps the title resource referenced.
            let desc = unsafe { host_tex.texture.GetDesc() };
            Slot {
                resource,
                view_format: if view_format != 0 { view_format } else { desc.Format.0 as u32 },
                format: desc.Format.0 as u32,
                width: desc.Width,
                height: desc.Height,
            }
        })
        .collect();
    let frame = crate::queue::presented() + 1;
    static LOGGED: AtomicBool = AtomicBool::new(false);
    let probing = want_probe.is_some();
    let key = should_format_pass_key(LOGGED.load(Relaxed), probing).then(|| {
        let formats: SmallVec<[u32; 8]> = resolved.iter().map(|s| if s.resource == 0 { 0 } else { s.view_format }).collect();
        pass_key(&formats)
    });
    if let Some(map) = map && let Some(size) = fits(&resolved, map, depth_resource != 0) {
        if !LOGGED.swap(true, Relaxed) {
            let key = key.as_deref().unwrap_or_default();
            let slot_desc: Vec<(usize, u32, u32)> = resolved
                .iter()
                .enumerate()
                .map(|(i, s)| (i, s.view_format, s.format))
                .collect();
            tracing::info!(pass = %key, ?size, slots = ?slot_desc, "Ray Reconstruction: G-buffer pass matched");
        }
        LATEST.lock().unwrap_or_else(|e| e.into_inner()).record(Bound {
            frame,
            slots: resolved.iter().map(|s| s.resource).collect(),
            size,
            depth: Depth::of(depth_resource),
        });
    }
    if let (Some(frames), Some(key)) = (want_probe, &key) {
        record_probe(frame, &resolved, depth_resource, depth_format, key, frames);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_rechecks_eligibility_and_requires_an_exact_valid_layout() {
        let map = Map::parse(super::super::BUILT_IN).unwrap();
        let configured = || Some(Ok(&map));
        assert!(tracking_map(6, false, || panic!("disabled or missing depth")).is_none());
        assert_eq!(tracking_map(6, true, configured), Some(&map));
        assert!(tracking_map(6, false, configured).is_none());
        assert_eq!(tracking_map(6, true, configured), Some(&map));
        assert!(tracking_map(5, true, configured).is_none());
        assert!(tracking_map(7, true, configured).is_none());
        assert!(tracking_map(6, true, || None).is_none());
        assert!(tracking_map(6, true, || Some(Err("invalid"))).is_none());
    }

    #[test]
    fn separate_roughness_must_match_size_but_unused_targets_need_only_match_format() {
        let map = Map::parse("pass:10/28/41/34,albedo:1,specular:1,normals:0,roughness:2").unwrap();
        let mut slots = [10, 28, 41, 34].map(|format| Slot {
            resource: format as usize, view_format: format, format, width: 1280, height: 720,
        });
        slots[3].width = 640;
        assert_eq!(fits(&slots, &map, true), Some([1280, 720]));
        slots[3].view_format = 28;
        assert_eq!(fits(&slots, &map, true), None);
        slots[3].view_format = 34;
        slots[2].width = 640;
        assert_eq!(fits(&slots, &map, true), None);
        for slot in &mut slots {
            slot.width = u64::from(u32::MAX) + 1;
        }
        assert_eq!(fits(&slots, &map, true), None);
        for slot in &mut slots {
            slot.width = 0;
        }
        assert_eq!(fits(&slots, &map, true), None);
    }

    #[test]
    fn a_completed_probe_detaches_its_samples_and_cannot_restart() {
        let capture = Capture::default();
        let slots = [Slot { resource: 1, view_format: 28, format: 28, width: 1280, height: 720 }; 3];
        assert!(capture.record(1, &slots[..2], 1, 40, "small", 2).is_none());
        let mut small = slots;
        small[2].width = 639;
        assert!(capture.record(2, &small, 1, 40, "small", 2).is_none());
        assert!(capture.record(5, &slots, 1, 40, "main", 2).is_none());
        assert!(capture.record(5, &[], 0, 0, "depthless", 2).is_none());
        assert!(capture.record(6, &slots, 2, 40, "main", 2).is_none());
        let (first, report) = std::thread::scope(|scope| {
            let finish = || capture.record(7, &[], 0, 0, "later", 2);
            let other = scope.spawn(finish);
            finish().xor(other.join().unwrap()).expect("exactly one report")
        });
        assert_eq!((first, report.bindings), (5, 3));
        assert_eq!(report.entries.len(), 2);
        assert_eq!(report.entries["depthless"].first_order, 2);
        assert_eq!(report.entries["main"].count, 2);
        assert_eq!(report.entries["main"].example, slots);
        assert_eq!(report.entries["main"].depth_resource, 2);
        assert!(capture.finished.load(Relaxed));
        assert!(capture.record(8, &slots, 1, 40, "late", 2).is_none());
        assert!(capture.probe.lock().unwrap().is_none());
    }

    #[test]
    fn mapped_slots_preserve_nulls_and_check_optional_motion_size() {
        let map = Map::parse("pass:10/_/28/34,albedo:2,specular:2,normals:0,roughness:0a,specmv:3").unwrap();
        let mut slots = [10, 0, 28, 34].map(|format| Slot {
            resource: format as usize, view_format: format, format, width: 1280, height: 720,
        });
        assert_eq!(fits(&slots, &map, true), Some([1280, 720]));
        assert_eq!(fits(&slots, &map, false), None);
        assert_eq!(fits(&slots[..3], &map, true), None);
        slots[1].resource = 1;
        assert_eq!(fits(&slots, &map, true), None);
        slots[1].resource = 0;
        slots[3].height = 360;
        assert_eq!(fits(&slots, &map, true), None);
    }

    #[test]
    fn a_cut_keeps_only_new_bindings_and_a_target_reset_forgets_all_addresses() {
        let mut cache = SizeCache::default();
        let main = [1920, 1080];
        let aux = [1280, 720];
        cache.record(Bound { frame: 12, slots: smallvec::smallvec![1], size: main, depth: Depth::default() });
        cache.record(Bound { frame: 13, slots: smallvec::smallvec![2], size: aux, depth: Depth::default() });
        cache.reset(Some(13));
        assert!(cache.latest_for(main, Depth::default(), 4).is_none());
        assert_eq!(cache.latest_for(aux, Depth::default(), 4).unwrap().frame, 13);
        cache.reset(None);
        assert!(cache.latest().is_none());
    }

    #[test]
    fn cut_keeps_all_newest_sizes_across_present_but_never_extends_freshness() {
        let mut cache = SizeCache::default();
        assert_eq!(cache.camera_cut(10, 4), None);
        for (frame, width) in [(11, 900), (12, 1920), (12, 1280)] {
            cache.record(Bound { frame, size: [width, 720], slots: smallvec::smallvec![1], depth: Depth::default() });
        }
        assert_eq!(cache.camera_cut(13, 4), Some(12));
        assert!(cache.latest_for([900, 720], Depth::default(), 4).is_none());
        assert!(cache.latest_for([1920, 720], Depth::default(), 4).is_some());
        assert!(cache.latest_for([1280, 720], Depth::default(), 4).is_some());
        assert_eq!(cache.camera_cut(16, 4), Some(12));
        assert_eq!(cache.camera_cut(17, 4), None);
        assert!(cache.latest().is_none());
    }

    #[test]
    fn auxiliary_pass_does_not_overwrite_main_render_size() {
        let mut cache = SizeCache::default();
        cache.record(Bound { frame: 100, slots: smallvec::smallvec![1, 2, 3], size: [2560, 1440], depth: Depth::default() });
        cache.record(Bound { frame: 100, slots: smallvec::smallvec![9, 8, 7], size: [1024, 1024], depth: Depth::default() });
        let main = cache.latest_for([2560, 1440], Depth::default(), 4).expect("main render size must stay cached");
        assert_eq!(main.slots.as_slice(), &[1, 2, 3]);
        assert_eq!(main.frame, 100);
        assert!(!main.slots.spilled());
    }

    const MAIN: Depth = Depth { resource: 0x1000, memory: 0xa000 };
    const MIRROR: Depth = Depth { resource: 0x2000, memory: 0xb000 };

    fn pass(frame: u64, slot: usize, depth: Depth) -> Bound {
        Bound { frame, slots: smallvec::smallvec![slot], size: [1472, 832], depth }
    }

    fn chosen(cache: &SizeCache, depth: Depth) -> usize {
        cache.latest_for([1472, 832], depth, 4).unwrap().slots[0]
    }

    #[test]
    fn a_mirror_of_the_same_size_never_replaces_the_main_view_whatever_the_order() {
        for order in [[1, 2], [2, 1]] {
            let mut cache = SizeCache::default();
            for frame in 100..103 {
                for slot in order {
                    cache.record(pass(frame, slot, if slot == 1 { MAIN } else { MIRROR }));
                }
            }
            assert_eq!(chosen(&cache, MAIN), 1);
            assert_eq!(cache.entries.len(), 2);
            assert_eq!(cache.views([1472, 832], MAIN), (2, true));
        }
    }

    #[test]
    fn a_mirror_recorded_a_frame_ahead_does_not_win() {
        let mut cache = SizeCache::default();
        cache.record(pass(100, 1, MAIN));
        cache.record(pass(101, 2, MIRROR));
        assert_eq!(chosen(&cache, MAIN), 1);
    }

    #[test]
    fn another_texture_over_the_same_depth_memory_finds_its_view() {
        let mut cache = SizeCache::default();
        cache.record(pass(100, 1, MAIN));
        cache.record(pass(100, 2, MIRROR));
        assert_eq!(chosen(&cache, Depth { resource: 0x3000, ..MAIN }), 1);
    }

    #[test]
    fn an_unknown_or_a_long_unused_depth_leaves_the_last_pass() {
        let mut cache = SizeCache::default();
        cache.record(pass(100, 1, MAIN));
        cache.record(pass(100, 2, MIRROR));
        assert_eq!(chosen(&cache, Depth { resource: 0x3000, memory: 0xc000 }), 2);
        assert_eq!(chosen(&cache, Depth::default()), 2);
        cache.record(pass(105, 2, MIRROR));
        assert_eq!(chosen(&cache, MAIN), 2);
    }

    #[test]
    fn latest_for_returns_none_when_only_other_size_exists() {
        let mut cache = SizeCache::default();
        cache.record(Bound { frame: 100, slots: smallvec::smallvec![9, 8, 7], size: [1024, 1024], depth: Depth::default() });
        assert!(cache.latest_for([2560, 1440], Depth::default(), 4).is_none());
        assert_eq!(cache.latest().map(|b| b.size), Some([1024, 1024]));
    }

    #[test]
    fn a_late_older_frame_neither_replaces_a_newer_one_nor_evicts_it() {
        let mut cache = SizeCache::default();
        let bound = |frame, width, id| {
            Bound { frame, size: [width, 720], slots: smallvec::smallvec![id], depth: Depth::default() }
        };
        cache.record(bound(101, 1280, 1));
        cache.record(bound(101, 1280, 2));
        cache.record(bound(100, 1280, 3));
        assert_eq!(cache.latest_for([1280, 720], Depth::default(), 4).unwrap().slots.as_slice(), &[2]);
        for i in 1..MAX_CACHED_SIZES {
            cache.record(bound(102, 1280 + i as u32, i));
        }
        cache.record(bound(100, 960, 4));
        assert!(cache.latest_for([960, 720], Depth::default(), 4).is_none());
        cache.record(bound(103, 960, 5));
        assert!(cache.latest_for([1280, 720], Depth::default(), 4).is_none());
        assert_eq!(cache.latest_for([960, 720], Depth::default(), 4).unwrap().frame, 103);
    }

    #[test]
    fn same_size_new_frame_overwrites_old_frame_and_evicts_oldest_over_cap() {
        let mut cache = SizeCache::default();
        cache.record(Bound { frame: 10, slots: smallvec::smallvec![1], size: [2560, 1440], depth: Depth::default() });
        cache.record(Bound { frame: 11, slots: smallvec::smallvec![2], size: [2560, 1440], depth: Depth::default() });
        let updated = cache.latest_for([2560, 1440], Depth::default(), 4).unwrap();
        assert_eq!(updated.frame, 11);
        assert_eq!(updated.slots.as_slice(), &[2]);

        for i in 1..=MAX_CACHED_SIZES {
            cache.record(Bound { frame: 20 + i as u64, slots: smallvec::smallvec![i], size: [640 + i as u32, 480], depth: Depth::default() });
        }
        assert!(cache.latest_for([2560, 1440], Depth::default(), 4).is_none(), "oldest size must be evicted when cap is exceeded");
    }

    #[test]
    fn pass_key_is_formatted_only_for_the_first_match_log_or_a_probe() {
        assert!(should_format_pass_key(false, false), "the first match logs its key");
        assert!(should_format_pass_key(false, true));
        assert!(should_format_pass_key(true, true), "a probe records every key");
        assert!(!should_format_pass_key(true, false), "logged and no probe: no key to format");
    }
}
