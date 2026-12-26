//! Gives hair its own sun shadows at every `rt_local_shadows` level.
//!
//! Cause and patch are from larp-more-better (`apps/larp/src/hair.rs`, GPL-3.0-or-later).
//!
//! Image offsets are for title version 1.0.2.1. The hair programs `CS_ShadowRenderTiledMiscHair*`
//! only get tiles inside a box of type 4. The strand-hair submit (+0x3b0180) adds that box when
//! bit 28 of the hair's draw flags is set.
//!
//! The code at +0x3b10a5 makes the bit from three bytes. +0x5b28110 sets them once at boot, and
//! only when `rt_local_shadows` is above Low. At Low there is no box, so backlit hair glows.
//!
//! The patch always sets bit 28. It leaves the bytes alone because they also turn on ray-traced
//! lamp shadows. The title drops boxes when its list is full (+0x516e2d0), so it cannot overrun.

/// `cmp byte [rip+..], 0 ; je ; mov cl, [..] ; or cl, [..] ; mov eax, [rbp-10h] ; movzx ecx, cl ;
/// and ecx, 1 ; shl ecx, 1Ch ; jmp +5`.
/// The path without the flag follows at +0x3b10c8. Both meet at +0x3b10cd.
const BIT28_AT: usize = 0x3b_10a5;
const BIT28: [u8; 35] = [
    0x80, 0x3d, 0x34, 0x9a, 0x9c, 0x08, 0x00, 0x74, 0x1a, 0x8a, 0x0d, 0x75, 0x8b, 0x9a, 0x08, 0x0a,
    0x0d, 0x6e, 0x8b, 0x9a, 0x08, 0x8b, 0x45, 0xf0, 0x0f, 0xb6, 0xc9, 0x83, 0xe1, 0x01, 0xc1, 0xe1,
    0x1c, 0xeb, 0x05,
];
/// `mov eax, [rbp-10h] ; mov ecx, 10000000h ; jmp +3b10cd ; nop5`.
/// Replaces the first three instructions, 15 bytes. The rest of the block is never reached.
const SET_BIT28: [u8; 15] = [
    0x8b, 0x45, 0xf0, 0xb9, 0x00, 0x00, 0x00, 0x10, 0xeb, 0x1e, 0x0f, 0x1f, 0x44, 0x00, 0x00,
];

/// Patches the title image of `size` bytes mapped at `base`.
/// Any other build of the title is left alone.
///
/// # Safety
/// `base` is the mapped title image, `size` bytes long, and no title code runs yet.
pub unsafe fn install(base: usize, size: usize) {
    // SAFETY: as this function's contract.
    match unsafe { set_bit28(base, size) } {
        Ok(()) => tracing::info!("hook: hair sun shadows at every rt_local_shadows level (title+{BIT28_AT:#x})"),
        Err(e) => tracing::warn!("hook: hair sun shadows not placed: {e}; backlit hair may glow"),
    }
}

unsafe fn set_bit28(base: usize, size: usize) -> Result<(), String> {
    if BIT28_AT + BIT28.len() > size {
        return Err("the image is too small (another build?)".into());
    }
    // SAFETY: inside the mapped image, checked just above.
    let found = unsafe { std::slice::from_raw_parts((base + BIT28_AT) as *const u8, BIT28.len()) };
    if found != BIT28 {
        return Err(format!("title+{BIT28_AT:#x} has other code (another build?)"));
    }
    // SAFETY: the whole block was compared above and is entered only at its first byte.
    // Whole instructions replace whole instructions and end in a jump to the block's end.
    // No title code runs yet.
    unsafe { larp_loader::patch(base + BIT28_AT, &BIT28[..SET_BIT28.len()], &SET_BIT28) }.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_paths_end_where_the_titles_block_ends() {
        const END: usize = 0x3b_10cd;
        assert_eq!((SET_BIT28[8], BIT28_AT + 10 + SET_BIT28[9] as usize), (0xeb, END));
        assert_eq!((BIT28[33], BIT28_AT + BIT28.len() + BIT28[34] as usize), (0xeb, END));
    }

    #[test]
    fn whole_instructions_are_replaced_and_only_bit_28_is_set() {
        // cmp byte [rip+d32], imm8 (7); je rel8 (2); mov cl, [rip+d32] (6).
        assert_eq!((&BIT28[..2], BIT28[7], &BIT28[9..11]), (&[0x80, 0x3d][..], 0x74, &[0x8a, 0x0d][..]));
        assert_eq!(SET_BIT28.len(), 7 + 2 + 6);
        assert_eq!(SET_BIT28[3], 0xb9);
        assert_eq!(u32::from_le_bytes(SET_BIT28[4..8].try_into().unwrap()), 1 << 28);
    }

    #[test]
    fn another_build_or_a_short_image_is_left_alone() {
        let image = vec![0xccu8; 0x3b_2000];
        let base = image.as_ptr() as usize;
        // SAFETY: a buffer of ours of that size. Its bytes differ, so nothing is written.
        unsafe {
            assert!(set_bit28(base, image.len()).is_err());
            assert!(set_bit28(base, BIT28_AT + 8).is_err());
        }
        assert!(image.iter().all(|&b| b == 0xcc));
    }
}
