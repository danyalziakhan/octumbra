//! The speeds the title stores for the objects it draws, beside those taken from their matrices. Written as
//! `speeds.csv` with each press but the one for textures. An object at rest has to end up with 0.
use std::fmt::Write;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// Objects with a speed, over all frames of a press.
const MOST: usize = 100_000;

/// One object in one frame. Speeds are packed as the title does it.
#[derive(Clone, Copy)]
pub struct Speed {
    pub frame: u32,
    pub drawable: usize,
    /// The place of its table of methods in the program.
    pub kind: usize,
    pub title: u32,
    pub ours: u32,
    pub object: [f32; 3],
    /// The places in the matrix of this frame and in the last one's, where the kind has them.
    pub places: Option<[[f32; 3]; 2]>,
}

static ON: AtomicBool = AtomicBool::new(false);
static TAKEN: Mutex<Vec<Speed>> = Mutex::new(Vec::new());

/// Whether a recording wants speeds.
#[inline]
pub fn wanted() -> bool {
    ON.load(Relaxed)
}

pub fn note(speed: Speed) {
    let mut taken = TAKEN.lock().unwrap_or_else(|e| e.into_inner());
    if taken.len() < MOST {
        taken.push(speed);
    }
}

pub(super) fn start() {
    TAKEN.lock().unwrap_or_else(|e| e.into_inner()).clear();
    ON.store(true, Relaxed);
}

/// Ends the recording and writes what came in.
pub(super) fn save(into: &Path) {
    ON.store(false, Relaxed);
    let taken = std::mem::take(&mut *TAKEN.lock().unwrap_or_else(|e| e.into_inner()));
    if let Err(error) = std::fs::write(into.join("speeds.csv"), text(&taken)) {
        tracing::warn!(%error, "raw reflection recorder: the speeds were not written");
    }
}

fn text(taken: &[Speed]) -> String {
    let mut text = String::from("frame,drawable,kind,title,ours,x,y,z,now_x,now_y,now_z,last_x,last_y,last_z\n");
    for speed in taken {
        let Speed { frame, drawable, kind, title, ours, object: [x, y, z], places } = speed;
        let _ = write!(text, "{frame},{drawable:x},{kind:x},{title:08x},{ours:08x},{x},{y},{z}");
        match places {
            Some(places) => places.as_flattened().iter().for_each(|v| _ = write!(text, ",{v}")),
            None => text.push_str(",,,,,,"),
        }
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_has_the_columns_of_the_first() {
        let speed = |places| Speed {
            frame: 7, drawable: 0x10, kind: 0x20, title: 1, ours: 0, object: [1.5, -2.0, 3.0], places,
        };
        let text = text(&[speed(None), speed(Some([[1.0; 3], [2.0; 3]]))]);
        let columns: Vec<_> = text.lines().map(|line| line.split(',').count()).collect();
        assert_eq!(columns, [14; 3]);
        assert_eq!(text.lines().nth(2), Some("7,10,20,00000001,00000000,1.5,-2,3,1,1,1,2,2,2"));
    }
}
