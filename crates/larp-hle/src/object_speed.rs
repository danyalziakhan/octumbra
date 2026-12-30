//! The speed of objects that carry a matrix of their own.
//!
//! title+0x8_EEE0 packs how far a drawable moved into 32 bits at `drawable+0xF4`: the object's place less the
//! place in the drawable's last matrix. For objects drawn with an offset both differ while nothing moves. Loose
//! shoes on a shelf then "move" 1 m in each frame, and bounced light and shadows there lose their history.
//!
//! Once an object is updated, its drawable holds the matrices of this frame and of the last one. Their
//! difference replaces the word. For all other objects that is the title's own value, to the bit.

use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use larp_gpu::object_speeds as speeds;

/// The first 16 hex digits of the supported build's BLAKE3 hash.
const KNOWN_BUILD: &str = "b99f876b74d4a77f";

/// In the job that updates drawables: `mov rcx, [rdx+0x28]; add rax, rbx`, with the object in `rdx`.
const TAKE: usize = 0x04ee_aa14;
const TAKE_OLD: [u8; 7] = [0x48, 0x8b, 0x4a, 0x28, 0x48, 0x01, 0xd8];
/// Does the same and keeps `rdx` in the job's unused stack slot, `[rsp+0x20]` there.
const TAKE_STUB: [u8; 13] = [0x48, 0x8b, 0x4a, 0x28, 0x48, 0x01, 0xd8, 0x48, 0x89, 0x54, 0x24, 0x28, 0xc3];
/// `mov eax, 1` behind the update. Every register a call may change is free there.
const DONE: usize = 0x04ee_a9f5;
const DONE_OLD: [u8; 5] = [0xb8, 0x01, 0x00, 0x00, 0x00];

/// The method that unpacks a drawable's last matrix, and where the kinds with it keep both places.
const LAST_MATRIX: usize = 0xb8;
const KINDS: [(usize, Places); 3] =
    [(0x0550_5f10, Places(0x70, 0xb0)), (0x035a_6620, Places(0x70, 0xb0)), (0x055b_f750, Places(0x190, 0x210))];

/// Offsets of the place in this frame's matrix and in the last one's.
#[derive(Clone, Copy)]
struct Places(usize, usize);

static BASE: AtomicUsize = AtomicUsize::new(0);

/// `mov rcx, [rsp+0x28]; mov rax, updated; jmp rax`. [`updated`] returns to the job.
fn done_stub() -> [u8; 17] {
    let mut stub = [0x48, 0x8b, 0x4c, 0x24, 0x28, 0x48, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xe0];
    stub[7..15].copy_from_slice(&(updated as *const () as usize).to_le_bytes());
    stub
}

/// # Safety
/// `base` is the mapped title image and no title thread runs yet.
pub unsafe fn install(blake3_hex: &str, base: usize) {
    if !blake3_hex.to_ascii_lowercase().starts_with(KNOWN_BUILD) {
        return;
    }
    BASE.store(base, Relaxed);
    // SAFETY: as this function's contract. `call_stub` checks the bytes before it writes. The second stub reads
    // what the first one keeps, so it goes in last.
    let installed = unsafe {
        larp_loader::call_stub(base + TAKE, &TAKE_OLD, &TAKE_STUB)
            .and_then(|()| larp_loader::call_stub(base + DONE, &DONE_OLD, &done_stub()))
    };
    match installed {
        Ok(()) => tracing::info!("object speed: taken from the matrices of two frames"),
        Err(e) => tracing::warn!(error = ?e, "object speed: not installed"),
    }
}

/// Runs behind each update, on the thread that made it. Returns the 1 the job adds to its counter.
extern "system" fn updated(object: usize) -> u32 {
    // SAFETY: the title just updated this object's drawable, and no other thread has it during the job.
    unsafe {
        let drawable = read::<usize>(object + 0x28);
        let speed = (drawable + 0xf4) as *mut u32;
        let title = speed.read();
        if title == 0 {
            return 1;
        }
        let places = places(drawable);
        if let Some([now, last]) = places {
            speed.write(pack(std::array::from_fn(|i| now[i] - last[i])));
        }
        if speeds::wanted() {
            speeds::note(speeds::Speed {
                frame: read(drawable + 0x10),
                drawable,
                kind: read::<usize>(drawable).wrapping_sub(BASE.load(Relaxed)),
                title,
                ours: speed.read(),
                object: place(object + 0x70),
                places,
            });
        }
    }
    1
}

unsafe fn read<T: Copy>(at: usize) -> T {
    // SAFETY: by the callers.
    unsafe { (at as *const T).read() }
}

/// The places in this frame's matrix and in the last one's. Unknown kinds, and those that never fill in their
/// matrices, have none.
///
/// # Safety
/// `drawable` is a live drawable of the title.
unsafe fn places(drawable: usize) -> Option<[[f32; 3]; 2]> {
    // SAFETY: by contract.
    unsafe {
        let method = read::<usize>(read::<usize>(drawable) + LAST_MATRIX).wrapping_sub(BASE.load(Relaxed));
        let (_, Places(now, last)) = KINDS.into_iter().find(|&(known, _)| known == method)?;
        let now = place(drawable + now);
        (now != [0.0; 3]).then(|| [now, place(drawable + last)])
    }
}

/// A packed place: x, y and z, then the map tiles of 32 m to add to x and y.
unsafe fn place(at: usize) -> [f32; 3] {
    // SAFETY: by the caller, 16 bytes of a matrix.
    let ([x, y, z], [tile_x, tile_y]) = unsafe { (read::<[f32; 3]>(at), read::<[i16; 2]>(at + 12)) };
    [x + f32::from(tile_x) * 32.0, y + f32::from(tile_y) * 32.0, z]
}

/// The title's packing at title+0x8_FB09: signs in bits 0, 9 and 18, eight bits above each, the shared exponent
/// on top.
fn pack(speed: [f32; 3]) -> u32 {
    let size = speed.map(|v| v.abs().min(65408.0));
    let most = size.into_iter().fold(2f32.powi(-16), f32::max);
    let scale = (most.to_bits() + 0x0780_4000) & 0x7f80_0000;
    let mut word = (scale << 4).wrapping_add(0x1000_0000);
    for i in 0..3 {
        let part = (size[i] + f32::from_bits(scale)).to_bits() & 0x1fe;
        word |= (part | u32::from(speed[i] < 0.0)) << (9 * i);
    }
    word
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
mod tests {
    use super::*;

    const TITLE_HASH: &str = "b99f876b74d4a77f";
    /// The table of loose clothing. Its update is replaced by [`moves`].
    const SHOE: usize = 0x0646_f1b0;
    const OTHER_LAYOUT: usize = 0x0646_eb40;

    #[repr(C, align(32))]
    #[derive(Clone)]
    struct Block([u8; 0x400]);

    impl Block {
        fn new() -> Box<Self> {
            Box::new(Self([0; 0x400]))
        }
        fn at(&self) -> usize {
            self.0.as_ptr() as usize
        }
        fn put<T: Copy>(&mut self, at: usize, value: T) {
            assert!(at + size_of::<T>() <= 0x400);
            // SAFETY: inside the block.
            unsafe { self.0.as_mut_ptr().add(at).cast::<T>().write_unaligned(value) };
        }
        fn word(&self) -> u32 {
            u32::from_le_bytes(self.0[0xf4..0xf8].try_into().unwrap())
        }
        fn put_place(&mut self, at: usize, [x, y, z]: [f32; 3]) {
            let tile = [x, y].map(|v| (v / 32.0).round());
            self.put(at, [x - tile[0] * 32.0, y - tile[1] * 32.0, z]);
            self.put(at + 12, tile.map(|v| v as i16));
        }
    }

    #[test]
    fn packing_keeps_signs_and_eight_bits_of_the_largest_part() {
        assert_eq!(pack([0.0; 3]), 0);
        for speed in [[0.0244f32, -0.05, 0.0], [1.5, 0.2, -0.01], [-10.0, 12.0, 3.0], [0.5, 0.0, -1.0]] {
            let word = pack(speed);
            let unit = 2f32.powi((word >> 27) as i32 - 24);
            for i in 0..3 {
                let part = word >> (9 * i) & 0x1ff;
                let value = (part & 0x1fe) as f32 * unit * if part & 1 == 1 { -1.0 } else { 1.0 };
                assert!((value - speed[i]).abs() <= 2.0 * unit, "{speed:?} {value}");
            }
        }
    }

    #[test]
    fn places_add_the_map_tiles() {
        let mut block = Block::new();
        block.put_place(0x70, [-5332.25, 3505.5, 66.0]);
        // SAFETY: inside the block.
        assert_eq!(unsafe { place(block.at() + 0x70) }, [-5332.25, 3505.5, 66.0]);
    }

    /// Stands in for a drawable's update. It leaves the word that the object holds at 0x200.
    extern "system" fn moves(drawable: usize, object: usize, _frame: u32) {
        // SAFETY: blocks of the test.
        unsafe { ((drawable + 0xf4) as *mut u32).write(read(object + 0x200)) };
    }

    /// Runs the title's own calculation from title+0x8_FAA3 up to the store, for an object and its drawable.
    unsafe fn title_word(base: usize, object: &Block, drawable: &Block) -> u32 {
        // SAFETY: the code reads both blocks, calls the drawable's method and writes the frame made here. It
        // returns at the byte put behind the store.
        unsafe {
            std::arch::asm!(
                "push rbx", "push rsi", "push rdi",
                "mov rbx, rcx", "mov rdi, rdx",
                "sub rsp, 0x200",
                "call rax",
                "add rsp, 0x200",
                "pop rdi", "pop rsi", "pop rbx",
                in("rcx") object.at(), in("rdx") drawable.at(), in("rax") base + 0x8_faa3,
                out("xmm6") _, out("xmm7") _,
                clobber_abi("system"),
            );
        }
        drawable.word()
    }

    #[test]
    #[ignore = "needs the title's program in LARP_TEST_IMAGE"]
    fn in_the_title_offset_objects_stand_still_and_the_rest_keeps_its_speed() {
        let image = std::fs::read(std::env::var("LARP_TEST_IMAGE").unwrap()).unwrap();
        let prepared = larp_loader::prepare(&image).unwrap();
        let folder = std::env::temp_dir().join("octumbra-speed-test");
        let image = larp_loader::load(&prepared, &folder).unwrap();
        let base = image.base();
        // SAFETY: the mapped program, of which no thread runs. The word's store stays, and a `ret` follows it.
        unsafe {
            install(TITLE_HASH, base);
            larp_loader::patch(base + 0x8_fbde, &[0xeb, 0x05], &[0xc3, 0x90]).unwrap();
        }
        let kind = |rva: usize| {
            let mut table = Block::new();
            // SAFETY: the title's table of methods.
            table.0[..0x200].copy_from_slice(unsafe { std::slice::from_raw_parts((base + rva) as *const u8, 0x200) });
            table.put(0x10, moves as *const () as usize);
            table
        };
        let (shoe, other, mut unknown) = (kind(SHOE), kind(OTHER_LAYOUT), kind(SHOE));
        unknown.put(LAST_MATRIX, base + 0x04ee_abd0);

        let still = [-5332.4, 3505.7, 66.3];
        let mut seed = 7u32;
        let mut random = |most: f32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((seed >> 8) as f32 / (1 << 23) as f32 - 1.0) * most
        };
        let (mut objects, mut drawables, mut expected) = (vec![], vec![], vec![]);
        let mut false_speeds = 0;
        for i in 0..4000 {
            let mut object = Block::new();
            let mut drawable = Block::new();
            let from: [f32; 3] = std::array::from_fn(|k| still[k] + random(40.0));
            let step = [0.0, 0.05, 2.0, 60.0][i % 4];
            let to = from.map(|v| if step == 0.0 { v } else { v + random(step) });
            let (table, now, last) = match i % 5 {
                0 | 1 => (&shoe, 0x70, 0xb0),
                2 | 3 => (&other, 0x190, 0x210),
                _ => (&unknown, 0x70, 0xb0),
            };
            // Odd kinds are drawn 1 m beside the object.
            let offset = if i % 5 == 1 || i % 5 == 3 { [0.6, -0.8, 0.1] } else { [0.0; 3] };
            object.put_place(0x70, to);
            drawable.put(0, if i % 5 == 4 { shoe.at() } else { table.at() });
            drawable.put_place(last, std::array::from_fn(|k| from[k] + offset[k]));
            drawable.put_place(now, std::array::from_fn(|k| to[k] + offset[k]));
            // SAFETY: blocks of the test, in the title's layout.
            let title = unsafe { title_word(base, &object, &drawable) };
            drawable.put(0, table.at());
            let own = offset != [0.0; 3];
            if own && step == 0.0 {
                assert_ne!(title, 0);
                false_speeds += 1;
            }
            // SAFETY: as above.
            let moved = unsafe { place(drawable.at() + now).into_iter().zip(place(drawable.at() + last)) };
            let moved: Vec<f32> = moved.map(|(a, b)| a - b).collect();
            expected.push(if own { pack([moved[0], moved[1], moved[2]]) } else { title });
            if own && step == 0.0 {
                assert_eq!(expected.last(), Some(&0));
            }
            object.put(0x200, title);
            object.put(0x28, drawable.at());
            objects.push(object);
            drawables.push(drawable);
        }
        assert_eq!(false_speeds, 400);

        // The job itself, from two threads, over the title's list of objects.
        let list: Vec<[usize; 4]> = objects.iter().map(|o| [o.at(), 1 << 32, 0, 0]).collect();
        let counter = [0u32, list.len() as u32];
        // SAFETY: the title's globals for the list and the frame, and its job, which returns at the list's end.
        unsafe {
            ((base + 0x77a_e168) as *mut usize).write(list.as_ptr() as usize);
            ((base + 0x77a_e494) as *mut u32).write(5);
            let job: extern "system" fn(usize) = std::mem::transmute(base + 0x04ee_a9a0);
            let counter = counter.as_ptr() as usize;
            std::thread::scope(|s| {
                s.spawn(|| job(counter));
                s.spawn(|| job(counter));
            });
        }
        let wrong: Vec<_> = (0..4000).filter(|&i| drawables[i].word() != expected[i]).collect();
        assert!(wrong.is_empty(), "{} wrong, first {:?}", wrong.len(), wrong.first());
    }
}
