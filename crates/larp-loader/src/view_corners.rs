//! The far corners of the area whose objects are drawn in full detail (Series 1.0.2.1).
//!
//! The title finds a corner (+0x55ca220) by inverting the view's three matrices in f32, with estimated
//! reciprocals. The far plane is thousands of units away and the near one a few hundredths. So a far corner
//! jumps by hundreds of units from frame to frame while the camera stands still, and objects at the edge
//! come and go. Here the far corner of the area's eight calls is solved in f64. The near one is right as it is.

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::script_report::{TITLE_HASH, read};

const CORNER_RVA: usize = 0x55c_a220;
const CORNER: [u8; 13] = [0x48, 0x81, 0xec, 0x88, 0x00, 0x00, 0x00, 0xc5, 0x78, 0x29, 0x6c, 0x24, 0x70];
const CALLS: [usize; 8] =
    [0xa1_c6c9, 0xa1_c6e6, 0xa1_c703, 0xa1_c720, 0xa1_c8ab, 0xa1_c8cd, 0xa1_c8ef, 0xa1_c914];
/// Camera, projection and viewport in a view: rows of f32, applied in this order.
const MATRICES: [usize; 3] = [0x40, 0x80, 0x200];

type Corner = unsafe extern "system" fn(*const u8, f32, f32, *mut [f32; 4], *mut [f32; 4]);

static TITLE: AtomicUsize = AtomicUsize::new(0);

/// Aims all eight calls at ours, or none.
///
/// # Safety
/// `base` is the mapped image with the original hash `hash`, and no title code runs yet.
pub unsafe fn exact_view_corners(hash: &str, base: usize) -> bool {
    if hash != TITLE_HASH || base == 0 || read(base + CORNER_RVA) != Some(CORNER) {
        return false;
    }
    let old = CALLS.map(|at| {
        let mut call = [0xe8; 5];
        call[1..].copy_from_slice(&((CORNER_RVA as i64 - at as i64 - 5) as i32).to_le_bytes());
        call
    });
    if CALLS.iter().zip(&old).any(|(at, old)| read(base + at) != Some(*old)) {
        return false;
    }
    TITLE.store(base + CORNER_RVA, Ordering::Release);
    // SAFETY: the calls were compared, and `corner` has the type of the function they call.
    CALLS.iter().zip(&old).all(|(at, old)| unsafe {
        crate::call_site(base + at, old, corner as *const () as usize)
    }.is_ok())
}

/// # Safety
/// As the title's own function: a view, a place in it, and room for both points.
unsafe extern "system" fn corner(view: *const u8, x: f32, y: f32, near: *mut [f32; 4], far: *mut [f32; 4]) {
    // SAFETY: the title's function, stored before a call was aimed here, with its own arguments.
    unsafe {
        let title: Corner = std::mem::transmute(TITLE.load(Ordering::Acquire));
        title(view, x, y, near, far);
        let matrices = MATRICES.map(|at| view.add(at).cast::<[[f32; 4]; 4]>().read_unaligned());
        if let Some(point) = far_point(&matrices, x, y) {
            far.write_unaligned(point);
        }
    }
}

/// The point that the matrices put at (`x`, `y`) and depth 1. `None` if there is no single one.
fn far_point(matrices: &[[[f32; 4]; 4]; 3], x: f32, y: f32) -> Option<[f32; 4]> {
    let [camera, projection, viewport] = matrices.map(|m| m.map(|row| row.map(f64::from)));
    let product = |a: [[f64; 4]; 4], b: [[f64; 4]; 4]| {
        a.map(|row| std::array::from_fn(|c| (0..4).map(|k| row[k] * b[k][c]).sum::<f64>()))
    };
    let all = product(product(camera, projection), viewport);
    // point * all = (x, y, 1, 1), one equation for each column.
    let target = [f64::from(x), f64::from(y), 1.0, 1.0];
    let mut rows: [[f64; 5]; 4] =
        std::array::from_fn(|c| std::array::from_fn(|k| if k < 4 { all[k][c] } else { target[c] }));
    for col in 0..4 {
        let pivot = (col..4).max_by(|&a, &b| rows[a][col].abs().total_cmp(&rows[b][col].abs()))?;
        rows.swap(col, pivot);
        let lead = rows[col];
        for row in &mut rows[col + 1..] {
            let k = row[col] / lead[col];
            for (v, l) in row.iter_mut().zip(lead) {
                *v -= k * l;
            }
        }
    }
    let mut point = [0.0; 4];
    for i in (0..4).rev() {
        let known: f64 = (i + 1..4).map(|k| rows[i][k] * point[k]).sum();
        point[i] = (rows[i][4] - known) / rows[i][i];
    }
    let [x, y, z, w] = point;
    let point = [(x / w) as f32, (y / w) as f32, (z / w) as f32, 1.0];
    point.iter().all(|v| v.is_finite()).then_some(point)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A camera with its three axes as columns, the title's kind of projection and a view of 416x240.
    fn view(at: [f32; 3], jitter: [f32; 2]) -> [[[f32; 4]; 4]; 3] {
        let (s, c) = (0.6f32, 0.8f32);
        let axes = [[c, 0.0, s], [s, 0.0, -c], [0.0, 1.0, 0.0]];
        let along = |k: usize| -(0..3).map(|i| at[i] * axes[i][k]).sum::<f32>();
        let camera = std::array::from_fn(|r| match r {
            3 => [along(0), along(1), along(2), 1.0],
            _ => [axes[r][0], axes[r][1], axes[r][2], 0.0],
        });
        let (near, far) = (0.05, 10_000.0);
        let depth = far / (near - far);
        let projection = [
            [1.21875, 0.0, 0.0, 0.0],
            [0.0, 2.166_667, 0.0, 0.0],
            [jitter[0], jitter[1], depth, -1.0],
            [0.0, 0.0, near * depth, 0.0],
        ];
        let viewport =
            [[208.0, 0.0, 0.0, 0.0], [0.0, -120.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [208.0, 120.0, 0.0, 1.0]];
        [camera, projection, viewport]
    }

    /// 13 steps of jitter, as with 1472x832 to 1920x1080.
    fn frames() -> Vec<[[[f32; 4]; 4]; 3]> {
        let halton = |mut i: u32, base: u32| {
            let (mut f, mut r) = (1.0f32, 0.0f32);
            while i > 0 {
                f /= base as f32;
                r += f * (i % base) as f32;
                i /= base;
            }
            r - 0.5
        };
        let frame = |i| view([-3805.496, -6096.4756, 2592.5566], [halton(i, 2) / 736.0, halton(i, 3) / 416.0]);
        (1..=13).map(frame).collect()
    }

    const PLACES: [(f32, f32); 4] = [(0.0, 0.0), (416.0, 0.0), (416.0, 240.0), (0.0, 240.0)];

    /// The longest way a corner goes from one frame to the next.
    fn jump(mut point: impl FnMut(&[[[f32; 4]; 4]; 3], f32, f32) -> [f32; 4]) -> f32 {
        let mut most = 0f32;
        for (x, y) in PLACES {
            let points: Vec<_> = frames().iter().map(|m| point(m, x, y)).collect();
            for pair in points.windows(2) {
                let way = (0..3).map(|k| (pair[0][k] - pair[1][k]).powi(2)).sum::<f32>().sqrt();
                most = most.max(way);
            }
        }
        most
    }

    #[test]
    fn a_far_corner_is_where_the_view_puts_it() {
        for (x, y) in PLACES {
            let m = view([-3805.496, -6096.4756, 2592.5566], [0.0; 2]);
            let point = far_point(&m, x, y).unwrap();
            // Where this projection has depth 1. In f32 that is about 1% off the plane it was made for.
            let far = f64::from(m[1][3][2]) / (f64::from(m[1][2][2]) + 1.0);
            // Seen from the camera: right, up, and back by the far plane.
            let from: [f64; 3] = std::array::from_fn(|k| (0..4).map(|i| f64::from(point[i]) * f64::from(m[0][i][k])).sum());
            let want = [
                (f64::from(x) / 208.0 - 1.0) * far / 1.21875,
                (1.0 - f64::from(y) / 120.0) * far / f64::from(2.166_667f32),
                -far,
            ];
            for (is, want) in from.iter().zip(want) {
                assert!((is - want).abs() < 0.0001 * far, "{from:?} for {want:?}");
            }
        }
    }

    #[test]
    fn a_far_corner_moves_by_the_jitter_alone() {
        assert!(jump(|m, x, y| far_point(m, x, y).unwrap()) < 20.0);
    }

    #[test]
    fn a_view_without_an_inverse_keeps_the_titles_point() {
        let mut m = view([0.0; 3], [0.0; 2]);
        m[1][0][0] = 0.0;
        assert_eq!(far_point(&m, 0.0, 0.0), None);
    }

    /// The title's function and ours in its mapped image, through one of the patched calls' target.
    ///
    /// # Safety
    /// `base` is the mapped image with the calls aimed at ours.
    pub(crate) unsafe fn compare_with_the_title(base: usize) {
        let ask = |f: Corner, m: &[[[f32; 4]; 4]; 3], x, y| {
            let mut slot = vec![0u128; 0x80];
            let (mut near, mut far) = ([0f32; 4], [0f32; 4]);
            // SAFETY: a view of ours with the matrices where the function reads them.
            unsafe {
                let at = slot.as_mut_ptr().cast::<u8>();
                for (m, offset) in m.iter().zip(MATRICES) {
                    at.add(offset).cast::<[[f32; 4]; 4]>().write(*m);
                }
                f(at, x, y, &mut near, &mut far);
            }
            (near, far)
        };
        // SAFETY: the title's function.
        let title: Corner = unsafe { std::mem::transmute(base + CORNER_RVA) };
        for (x, y) in PLACES {
            assert_eq!(ask(title, &frames()[0], x, y).0, ask(corner, &frames()[0], x, y).0);
        }
        let (before, after) = (jump(|m, x, y| ask(title, m, x, y).1), jump(|m, x, y| ask(corner, m, x, y).1));
        println!("a far corner's longest jump with the camera still: title {before}, ours {after}");
        assert!(before > 20.0 * after && after < 20.0);
    }
}
