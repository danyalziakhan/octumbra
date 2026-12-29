//! Snapshot hair colour and width uploads when recording the copy (#4932, larpcity/larp#3450).
//!
//! The title fills three small textures from buffers every frame: two with the
//! colours along a strand, one with its widths. Each character
//! references rows whose positions can change as characters come and go. At
//! 30 fps the title can reuse the buffer before submission, so a deferred copy
//! can pair this frame's row indices with next frame's rows.
//!
//! The descriptor tables of the programs that read them identify the textures
//! ([`note_with`]). Subsequent uploads to one are read at recording in `crate::list`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::{Acquire, Relaxed, Release}};

use crate::descriptor::View;

/// The hair resolve's programs (`CS_ResolveToGBufferTiled_0` to `_7`).
const RESOLVE: [&str; 8] = [
    "1c8165626a581de4",
    "0ccc14877cbec21e",
    "a83a0864ccef9b67",
    "738350c1a01b713a",
    "d240837d597ce9d1",
    "f7fecc64e2b98ed5",
    "0c0380d9ec648626",
    "54bcc8478432ba15",
];
/// Makes the strands' vertices (`CSGenerateHairVB`), with the widths.
const STRAND_VERTICES: &str = "72f552f4553fb5f9";

/// Where a program's first table (root slot 0) holds the views of the two
/// colour textures and the width texture, in bytes; `None`: it reads another
/// texture there. The resolve's slot 30 is a wetness mask, not the widths.
pub(crate) type Places = [Option<u64>; 3];
const RESOLVE_PLACES: Places = [Some(31 * 32), Some(32 * 32), None];
const VERTEX_PLACES: Places = [None, None, Some(30 * 32)];

/// The three textures, as the last program that reads each named it (0: none yet).
///
/// `holds()` stays lock-free on the recording hot path, while `note_with()`
/// and `forget()` synchronize through `lock` + `forgets` so a translator that
/// resolved a view right before `Resource::drop` revoked it can never publish
/// a stale address after `forget()` ran.
struct Tables {
    slots: [AtomicUsize; 3],
    forgets: AtomicU64,
    lock: Mutex<()>,
}

static TABLES: Tables = Tables::new();

impl Tables {
    const fn new() -> Tables {
        Tables {
            slots: [const { AtomicUsize::new(0) }; 3],
            forgets: AtomicU64::new(0),
            lock: Mutex::new(()),
        }
    }

    #[cfg(test)]
    fn note(&self, views: [Option<View>; 3]) {
        self.note_with(|| views.clone());
    }

    /// Resolve views outside our lock (avoiding lock ordering with the
    /// descriptor registry) and publish them only if no resource release
    /// interleaved between lookup and publication.
    fn note_with(&self, mut read_views: impl FnMut() -> [Option<View>; 3]) {
        for _ in 0..2 {
            let before = self.forgets.load(Acquire);
            let views = read_views();
            // Characters dispatch this many times a frame: nothing to publish, no lock.
            if self.slots.iter().zip(&views).all(|(table, view)| match view {
                Some(View::Shader(resource, _)) => table.load(Relaxed) == *resource,
                _ => true,
            }) {
                return;
            }
            let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            if self.forgets.load(Acquire) != before {
                continue;
            }
            for (table, view) in self.slots.iter().zip(views) {
                if let Some(View::Shader(resource, _)) = view {
                    table.store(resource, Release);
                }
            }
            return;
        }
    }

    fn holds(&self, resource: usize) -> bool {
        resource != 0 && self.slots.iter().any(|t| t.load(Relaxed) == resource)
    }

    /// The title released `resource`: a new object at its address is not a
    /// table until a program names it.
    fn forget(&self, resource: usize) {
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        self.forgets.fetch_add(1, Release);
        for table in &self.slots {
            if table.load(Relaxed) == resource {
                table.store(0, Release);
            }
        }
    }
}

/// Where the program `hash` holds views of the tables, if it reads any.
pub(crate) fn places(hash: &str) -> Option<Places> {
    if RESOLVE.contains(&hash) {
        Some(RESOLVE_PLACES)
    } else {
        (hash == STRAND_VERTICES).then_some(VERTEX_PLACES)
    }
}

/// A program that reads tables runs with the views `read_views` finds at its [`Places`].
pub(crate) fn note_with(read_views: impl FnMut() -> [Option<View>; 3]) {
    TABLES.note_with(read_views);
}

/// The title released the object `resource` (`crate::resource`).
pub(crate) fn forget(resource: usize) {
    if resource != 0 {
        TABLES.forget(resource);
    }
}

/// Only uploads to a known table texture need a snapshot. A destination
/// described by a placed footprint is a buffer.
pub(crate) fn read_at_recording(footprint: bool, resource: usize) -> bool {
    let read = !footprint && TABLES.holds(resource);
    if read {
        static LOGGED: std::sync::Once = std::sync::Once::new();
        LOGGED.call_once(|| tracing::info!("hair tables: snapshotting colour and width uploads at recording (#4932)"));
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_textures_the_last_resolve_named_are_tables() {
        let tables = Tables::new();
        // Before the first resolve none is, the null object neither.
        assert!(!tables.holds(0) && !tables.holds(0x10));
        tables.note([Some(View::Shader(0x10, None)), Some(View::Shader(0x20, None)), None]);
        assert!(tables.holds(0x10) && tables.holds(0x20) && !tables.holds(0x30));
        // A view that is missing or of another kind leaves the one known.
        tables.note([None, Some(View::Constant(0x30, 256)), None]);
        assert!(tables.holds(0x10) && tables.holds(0x20) && !tables.holds(0x30));
        // Made again by the title: the new one, and no longer the old.
        tables.note([Some(View::Shader(0x40, None)), None, None]);
        assert!(tables.holds(0x40) && !tables.holds(0x10));
        // The width texture, named by another program: the colors stay.
        tables.note([None, None, Some(View::Shader(0x50, None))]);
        assert!(tables.holds(0x50) && tables.holds(0x40) && tables.holds(0x20));
    }

    #[test]
    fn a_released_table_is_forgotten_and_only_it() {
        let tables = Tables::new();
        tables.note([Some(View::Shader(0x10, None)), Some(View::Shader(0x20, None)), None]);
        tables.forget(0x10);
        assert!(!tables.holds(0x10) && tables.holds(0x20));
        // Another object released: the tables stay.
        tables.forget(0x30);
        assert!(tables.holds(0x20));
        // Named again by a later resolve: a table again.
        tables.note([Some(View::Shader(0x10, None)), None, None]);
        assert!(tables.holds(0x10) && tables.holds(0x20));
    }

    #[test]
    fn only_a_copy_into_a_table_texture_is_read_at_recording() {
        TABLES.note([Some(View::Shader(0x7a10, None)), Some(View::Shader(0x7a20, None)), None]);
        assert!(read_at_recording(false, 0x7a10) && read_at_recording(false, 0x7a20));
        // Into a buffer by footprint, or into any other texture: at the submission.
        assert!(!read_at_recording(true, 0x7a10));
        assert!(!read_at_recording(false, 0x7a30) && !read_at_recording(false, 0));
        forget(0x7a10);
        assert!(!read_at_recording(false, 0x7a10) && read_at_recording(false, 0x7a20));
        forget(0x7a20);
    }

    #[test]
    fn a_table_copy_keeps_the_rows_it_had_when_recorded() {
        // The title's buffer of this frame's rows, copied into the list's upload memory.
        let mut rows = vec![0x11u8; 64 * 4 * 150];
        let mut upload = vec![0u8; rows.len()];
        crate::host::fill_at_recording(upload.as_mut_ptr(), rows.as_ptr(), rows.len());
        // The title writes the next frame's rows there before the submission.
        rows.fill(0x22);
        assert!(upload.iter().all(|&b| b == 0x11), "the copy took the next frame's rows");
    }

    #[test]
    fn pipeline_flags_give_each_hair_program_its_own_places() {
        use crate::indirect::PipelineFlags;
        use crate::pipeline::host::Stage;

        for hash in RESOLVE {
            let stage = Stage::test_stage("compute", hash, None);
            assert_eq!(PipelineFlags::new(&[stage]).hair_tables, Some([Some(0x3e0), Some(0x400), None]), "{hash}");
        }
        let vertices = Stage::test_stage("compute", "72f552f4553fb5f9", None);
        assert_eq!(PipelineFlags::new(&[vertices]).hair_tables, Some([None, None, Some(0x3c0)]));
        let water = Stage::test_stage("compute", "9a33a94e28209a2f", None);
        assert_eq!(PipelineFlags::new(&[water]).hair_tables, None);
        assert_eq!(PipelineFlags::new(&[]).hair_tables, None);
    }

    #[test]
    fn the_resolve_is_told_by_its_whole_hash() {
        assert!(places("1c8165626a581de4").is_some() && places("54bcc8478432ba15").is_some());
        assert!(places("1c81").is_none() && places("").is_none());
    }

    #[test]
    fn forget_between_lookup_and_publish_does_not_store_released_resource() {
        let tables = Tables::new();
        let mut live = true;
        let mut calls = 0;
        tables.note_with(|| {
            calls += 1;
            if live {
                // Simulate a translator reading a live View right before
                // Resource::drop revokes the descriptor and calls forget().
                live = false;
                tables.forget(0x90);
                [Some(View::Shader(0x90, None)), Some(View::Shader(0xa0, None)), None]
            } else {
                // After descriptor revocation, the released view reads as None
                // while the still-live sibling resolves normally.
                [None, Some(View::Shader(0xa0, None)), None]
            }
        });
        assert_eq!(calls, 2);
        assert!(!tables.holds(0x90), "released resource must not be re-published");
        assert!(tables.holds(0xa0), "surviving sibling should still be published");

        // If releases keep interleaving on both attempts, skip publishing stale views.
        tables.note_with(|| {
            tables.forget(0xb0);
            [Some(View::Shader(0xb0, None)), None, None]
        });
        assert!(!tables.holds(0xb0));
    }
}
