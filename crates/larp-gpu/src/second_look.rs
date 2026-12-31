//! A second set of light probes, half a cycle of 32 frames behind the title's. Each pixel takes one of the two sets, so
//! the slow swing of the title's cycle mostly cancels out.
//!
//! The title's own code fills the second set. That side lives in the program, which names each view of the title's probes
//! here with the view of the second set that stands beside it. The two programs that gather the light then find the
//! second set by the views the title binds.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};

use windows::Win32::Graphics::Direct3D12::*;

use crate::descriptor::{DecodedRecord, record_from_words, record_words};
use crate::pipeline::host::Stage;

/// The views that a gather reads the probes through, in the order of the second set in the view heap.
const VIEWS: usize = 5;
/// The programs that gather, and the registers of those views: places, light, ages, directions, offsets.
const GATHERS: [(&str, [u8; VIEWS]); 2] =
    [("2dc364df5d3278b8", [0, 1, 13, 15, 17]), ("940c2635dc1312f4", [0, 1, 19, 21, 23])];

type Words = [u64; 4];
/// A view's name in its record.
type Name = (u64, u32);

static READY: AtomicBool = AtomicBool::new(false);
static TWINS: RwLock<Option<HashMap<Name, Words>>> = RwLock::new(None);
/// The records that [`TWINS`] was made of.
static SEEN: Mutex<Vec<(Words, Words)>> = Mutex::new(Vec::new());

/// Whether there is a second set now.
#[inline]
pub(crate) fn ready() -> bool {
    READY.load(Ordering::Acquire)
}

fn name(words: &Words) -> Name {
    (words[0], words[1] as u32)
}

/// Takes the title's descriptors of both sets, each as its place, the title's and the second one. Called once a frame.
/// `true` when they are new, and from now on the gathers read both sets. When a view has nothing in the second set, or a
/// view of the title's has two twins, the gathers read the title's alone, and the error has the number of that pair.
///
/// # Safety
/// Each is a descriptor the title made in a heap of its own.
pub unsafe fn publish(pairs: &[(usize, u64, u64)]) -> Result<bool, (usize, &'static str)> {
    let records = pairs.iter().map(|&(_, first, second)| (record_words(first), record_words(second)));
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if ready() && seen.iter().copied().eq(records.clone()) {
        return Ok(false);
    }
    READY.store(false, Ordering::Release);
    seen.clear();
    seen.extend(records);
    let twins = twins_of(&seen)?;
    *TWINS.write().unwrap_or_else(|e| e.into_inner()) = Some(twins);
    READY.store(true, Ordering::Release);
    Ok(true)
}

fn twins_of(records: &[(Words, Words)]) -> Result<HashMap<Name, Words>, (usize, &'static str)> {
    let mut twins = HashMap::with_capacity(records.len());
    let shown = |words| matches!(record_from_words(words), Some(DecodedRecord::Staged(_)));
    for (at, &(first, second)) in records.iter().enumerate() {
        match (shown(first), shown(second)) {
            (true, true) => {}
            // Views of render targets have no such record, and the title may never write one it does not use.
            // A gather that binds one after all finds no twin and reads the title's set alone.
            (false, _) => continue,
            (true, false) => return Err((at, "shows nothing in the second set")),
        }
        if name(&first) == name(&second) {
            return Err((at, "is the same in both sets"));
        }
        if twins.insert(name(&first), second).is_some_and(|other: Words| name(&other) != name(&second)) {
            return Err((at, "has two twins"));
        }
    }
    if twins.is_empty() { Err((0, "shows nothing, as all others")) } else { Ok(twins) }
}

/// The second set ends. The gathers read the title's alone.
pub fn withdraw() {
    READY.store(false, Ordering::Release);
    *TWINS.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The records of the second set that stand beside these of the title's, if all have one.
pub(crate) fn twins(first: &[Words; VIEWS]) -> Option<[Words; VIEWS]> {
    let twins = TWINS.read().unwrap_or_else(|e| e.into_inner());
    let twins = twins.as_ref()?;
    let mut second = [[0; 4]; VIEWS];
    for (second, first) in second.iter_mut().zip(first) {
        *second = *twins.get(&name(first))?;
    }
    Some(second)
}

/// Fills a table of the second set with what a table of the title's holds. A view of the title's probes becomes the one
/// that stands beside it. Returns how many did, or `None` while the views of both sets are not known.
///
/// # Safety
/// Both tables are whole and laid out by `layout`, a layout of the title's. No list that is still to be translated reads
/// `table`.
pub unsafe fn fill_table(table: u64, title: u64, layout: u64) -> Option<usize> {
    let twins = TWINS.read().unwrap_or_else(|e| e.into_inner());
    let twins = twins.as_ref()?;
    let mut own = 0;
    // SAFETY: by contract.
    for entry in unsafe { crate::tablefill::persistent_entries(layout) } {
        let at = u64::from(entry) * 32;
        let mut words = record_words(title + at);
        if let Some(second) = twins.get(&name(&words)) {
            words = *second;
            own += 1;
        }
        if record_words(table + at) != words {
            crate::descriptor::copy_simple(std::ptr::null(), 1, table + at, words.as_ptr() as u64, 0);
        }
    }
    Some(own)
}

/// A gather that reads both sets.
pub(crate) struct Gather {
    pub(crate) pso: ID3D12PipelineState,
    /// Where the title's table names each view: root parameter, entry and shape.
    pub(crate) views: [(u8, u32, u8); VIEWS],
}

impl Gather {
    /// The form of the program `stage` runs, if it is one of the two.
    pub(crate) fn of(stage: &Stage, root: &ID3D12RootSignature) -> Option<Box<Self>> {
        let (_, registers) = GATHERS.iter().find(|(hash, _)| *hash == stage.shader.hash)?;
        let made = Self::made(stage, root, registers);
        if made.is_none() {
            tracing::warn!(hash = %stage.shader.hash, "second look: off for this program, it does not run as bundled");
        }
        made
    }

    fn made(stage: &Stage, root: &ID3D12RootSignature, registers: &[u8; VIEWS]) -> Option<Box<Self>> {
        if stage.quad || stage.fallback || stage.lean {
            return None;
        }
        let host = &stage.translated().host;
        // The form finds the second set by the first two words, which the title's program leaves unused.
        if stage.user_data?.1 < 2 || host.user_data.iter().any(|word| word.index < 2) {
            return None;
        }
        let views = views_at(&host.promoted_table_srvs, registers)?;
        let code = crate::shader_replace::second_look(&stage.shader.dxil_bytes_for(false, false, false)?)?;
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            // SAFETY: a borrowed pointer the description never releases.
            pRootSignature: unsafe { std::mem::transmute_copy(root) },
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        };
        // SAFETY: the code and the root signature outlive the call.
        let pso = unsafe { crate::host::host()?.device.CreateComputePipelineState::<ID3D12PipelineState>(&desc) }
            .inspect_err(|error| tracing::warn!(hash = %stage.shader.hash, %error, "second look: pipeline refused"))
            .ok()?;
        crate::host::name(&pso, || format!("{} second look", stage.shader.hash));
        Some(Box::new(Self { pso, views }))
    }
}

/// Where a program's table views at `registers` lie, from `(register, root parameter, entry, shape)`.
fn views_at(all: &[(u8, u8, u32, u8)], registers: &[u8; VIEWS]) -> Option<[(u8, u32, u8); VIEWS]> {
    let mut views = [(0, 0, 0); VIEWS];
    for (view, register) in views.iter_mut().zip(registers) {
        let &(_, root, entry, shape) = all.iter().find(|entry| entry.0 == *register)?;
        *view = (root, entry, shape);
    }
    Some(views)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record as the title's heap holds it, named by `view`.
    fn record(view: u32) -> Words {
        let words = [u64::from(u32::from_le_bytes(*b"vVIE")) | u64::from(view) << 32, 1, 0, 0];
        assert!(matches!(record_from_words(words), Some(DecodedRecord::Staged(_))));
        words
    }

    #[test]
    fn the_second_set_is_found_by_the_views_the_title_binds_or_not_at_all() {
        let first: Vec<Words> = (0..6).map(record).collect();
        let second: Vec<Words> = (10..16).map(record).collect();
        let at = |words: &Words| words.as_ptr() as u64;
        let pairs: Vec<_> = first.iter().zip(&second).map(|(a, b)| (0, at(a), at(b))).collect();
        // SAFETY: records of ours.
        unsafe {
            assert!(!ready());
            assert_eq!(publish(&pairs), Ok(true));
            assert_eq!(publish(&pairs), Ok(false));
            assert!(ready());
            // The title swaps this frame's and the last frame's memory. The twins follow.
            let bound = [first[4], first[2], first[0], first[1], first[3]];
            assert_eq!(twins(&bound), Some([second[4], second[2], second[0], second[1], second[3]]));
            assert_eq!(twins(&[first[0], first[1], first[2], first[3], record(99)]), None);
            a_table_of_the_second_set_is_the_titles_but_for_the_probes(&first, &second);
            withdraw();
            assert_eq!(fill_table(0, 0, 0), None);
            assert!(!ready());
            assert_eq!(twins(&bound), None);
            // The title has not written one of its views yet. Then it does.
            let mut late = first.clone();
            late[3] = [0; 4];
            let late_pairs: Vec<_> = late.iter().zip(&second).map(|(a, b)| (0, at(a), at(b))).collect();
            assert_eq!(publish(&late_pairs), Ok(true));
            assert_eq!(twins(&bound), None);
            std::ptr::write_volatile(&raw mut late[3], first[3]);
            assert_eq!(publish(&late_pairs), Ok(true));
            assert!(twins(&bound).is_some());
            // It shows something else there from now on.
            std::ptr::write_volatile(&raw mut late[3], record(50));
            assert_eq!(publish(&late_pairs), Ok(true));
            assert_eq!(twins(&bound), None);
            // A view that shows nothing, one that is its own twin, and one with two twins.
            let empty = [0; 4];
            let refused = |pairs: &[(&Words, &Words)]| {
                let pairs: Vec<_> = pairs.iter().map(|(a, b)| (0, at(a), at(b))).collect();
                assert!(publish(&pairs).is_err());
                assert!(!ready());
            };
            refused(&[(&first[0], &empty)]);
            refused(&[(&empty, &empty)]);
            refused(&[(&first[0], &first[0])]);
            refused(&[(&first[0], &second[0]), (&first[0], &second[1])]);
            assert!(!ready());
        }
    }

    /// Run by the test above, as the views of both sets are known to the whole program.
    unsafe fn a_table_of_the_second_set_is_the_titles_but_for_the_probes(first: &[Words], second: &[Words]) {
        // Ten slots. The layout names 0 and 7, 3, and 5, by class. The others hold whatever was there.
        let mut layout = [0u32; 10];
        layout[2] = 10 | 1 << 16 | 1 << 24;
        layout[3] = 1 << 8 | 1 << 24;
        layout[6..10].copy_from_slice(&[0, 7 << 16, 3 << 16, 5 << 16]);
        let mut title = [record(77); 10];
        (title[7], title[5], title[1]) = (first[2], first[4], first[0]);
        let mut table = [[9u64; 4]; 10];
        // SAFETY: tables and a layout of ours.
        let own = unsafe {
            assert!(crate::tablefill::add_tables(&[(table.as_ptr() as u64, layout.as_ptr() as u64)]));
            fill_table(table.as_mut_ptr() as u64, title.as_ptr() as u64, layout.as_ptr() as u64)
        };
        assert_eq!(own, Some(2));
        let kept = [9; 4];
        let expected = [title[0], kept, kept, title[3], kept, second[4], kept, second[2], kept, kept];
        assert_eq!(table, expected);
        assert_eq!(crate::tablefill::unfilled(table.as_ptr() as u64), crate::tablefill::Described::Persistent(0));
    }

    #[test]
    fn a_program_without_one_of_the_views_has_no_second_look() {
        let all = [(0, 0, 35, 11), (1, 0, 33, 11), (13, 0, 46, 10), (15, 0, 79, 2), (17, 1, 0, 10)];
        assert_eq!(
            views_at(&all, &GATHERS[0].1),
            Some([(0, 35, 11), (0, 33, 11), (0, 46, 10), (0, 79, 2), (1, 0, 10)])
        );
        assert_eq!(views_at(&all[1..], &GATHERS[0].1), None);
        assert_eq!(views_at(&all, &GATHERS[1].1), None);
    }

    /// The contracts of the shader folder name the same views as the forms read.
    #[test]
    fn the_registers_are_those_of_the_shader_folder() {
        let contracts = [
            include_str!("../../../shaders/replace/2dc364df5d3278b8.compute.tsrvs"),
            include_str!("../../../shaders/replace/940c2635dc1312f4.compute.tsrvs"),
        ];
        for ((_, registers), contract) in GATHERS.iter().zip(contracts) {
            let rows: Vec<Vec<&str>> = contract
                .lines()
                .filter(|line| !line.starts_with('#'))
                .map(|line| line.split_whitespace().skip(1).collect())
                .collect();
            let views: Vec<&[&str]> = registers.iter().map(|&register| &rows[usize::from(register)][..]).collect();
            assert_eq!(views, [["0", "35", "raw"], ["0", "33", "raw"], ["0", "46", "buf"], ["0", "79", "tex2d"], ["1", "0", "buf"]]);
        }
    }
}
