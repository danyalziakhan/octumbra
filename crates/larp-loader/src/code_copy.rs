//! A second copy of title functions that works on other data.
//!
//! The copy lies within reach of the image. Each address an instruction names is worked out again: inside the copy for
//! code that was copied too, where the caller wants it for the rest. So the title's own code can be run once more over a
//! second set of its static data.

use std::ops::Range;

use iced_x86::{ConstantOffsets, Decoder, DecoderOptions, FlowControl, Instruction, OpKind, Register};
use windows_sys::Win32::System::Diagnostics::Debug::{
    FlushInstructionCache, IMAGE_RUNTIME_FUNCTION_ENTRY, RtlAddFunctionTable,
};
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// `jmp [rip+0]` and the address, padded.
const RELAY: usize = 16;

#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    #[error("the code is not the one the copy was written for ({0:#x})")]
    OtherCode(u64),
    #[error("the instruction at title+{0:#x} cannot be moved")]
    Instruction(usize),
    #[error("the function at title+{0:#x} has unwind data of another kind")]
    Unwind(usize),
    #[error("the address named at title+{0:#x} is out of reach")]
    Reach(usize),
    #[error("no room for the copy")]
    NoRoom,
}

/// An address that copied code names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Named {
    /// The instruction, as an offset in the image.
    pub by: usize,
    /// What it names, as an offset in the image. An address before the image wraps.
    pub to: usize,
    /// The bytes it reads or writes there. 0 where it only forms the address, and for code.
    pub bytes: usize,
    /// It calls or jumps there.
    pub code: bool,
}

pub struct CodeCopy {
    base: usize,
    /// The copied ranges, as offsets in the image, and where each lies now.
    regions: Vec<(Range<usize>, usize)>,
}

struct Site {
    named: Named,
    /// Where the 32-bit field lies, and what its value counts from.
    field: usize,
    next: usize,
}

impl CodeCopy {
    /// Where the copy of the code at `rva` lies.
    pub fn at(&self, rva: usize) -> Option<usize> {
        self.regions.iter().find(|(from, _)| from.contains(&rva)).map(|(from, at)| at + (rva - from.start))
    }

    /// The image the code was copied from.
    pub fn base(&self) -> usize {
        self.base
    }
}

fn hash(state: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(state, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The addresses that the code of `region` names. The digest covers every byte but 32-bit displacements, as other patches
/// may move what those name.
fn sites(base: usize, region: &Range<usize>, code: &[u8], digest: &mut u64, out: &mut Vec<Site>) -> Result<(), CopyError> {
    let mut decoder = Decoder::with_ip(64, code, (base + region.start) as u64, DecoderOptions::NONE);
    let mut instruction = Instruction::default();
    while decoder.can_decode() {
        decoder.decode_out(&mut instruction);
        let by = (instruction.ip() as usize) - base;
        if instruction.is_invalid() {
            return Err(CopyError::Instruction(by));
        }
        let start = by - region.start;
        let bytes = &code[start..start + instruction.len()];
        let offsets: ConstantOffsets = decoder.get_constant_offsets(&instruction);
        let next = by + instruction.len();
        let mut masked = [0u8; 16];
        masked[..bytes.len()].copy_from_slice(bytes);
        if offsets.has_displacement() && offsets.displacement_size() == 4 {
            masked[offsets.displacement_offset()..][..4].fill(0);
        }
        let near = matches!(instruction.op0_kind(), OpKind::NearBranch64 | OpKind::NearBranch32 | OpKind::NearBranch16);
        if near {
            let to = (instruction.near_branch_target() as usize).wrapping_sub(base);
            let inside = region.contains(&to);
            if offsets.immediate_size() == 4 {
                masked[offsets.immediate_offset()..][..4].fill(0);
                if !inside {
                    let named = Named { by, to, bytes: 0, code: true };
                    out.push(Site { named, field: by + offsets.immediate_offset(), next });
                }
            } else if !inside {
                return Err(CopyError::Instruction(by));
            }
        } else if matches!(instruction.flow_control(), FlowControl::IndirectBranch) {
            // A jump table would lead back into the title's own code.
            return Err(CopyError::Instruction(by));
        } else if instruction.is_ip_rel_memory_operand() {
            if instruction.memory_base() != Register::RIP || offsets.displacement_size() != 4 {
                return Err(CopyError::Instruction(by));
            }
            let to = (instruction.ip_rel_memory_address() as usize).wrapping_sub(base);
            let named = Named { by, to, bytes: instruction.memory_size().size(), code: false };
            out.push(Site { named, field: by + offsets.displacement_offset(), next });
        }
        *digest = hash(*digest, &masked[..bytes.len()]);
    }
    Ok(())
}

/// The functions of the image that begin in `region`: begin, end and unwind data.
///
/// # Safety
/// `base` is a mapped image.
unsafe fn functions(base: usize, region: &Range<usize>) -> Vec<[u32; 3]> {
    // SAFETY: the headers of a mapped image name its function table.
    unsafe {
        let u32_at = |at: usize| ((base + at) as *const u32).read_unaligned();
        let optional = u32_at(0x3c) as usize + 24;
        let (table, size) = (u32_at(optional + 112 + 24) as usize, u32_at(optional + 112 + 28) as usize);
        std::slice::from_raw_parts((base + table) as *const [u32; 3], size / 12)
            .iter()
            .filter(|f| region.contains(&(f[0] as usize)) && f[0] < f[1])
            .copied()
            .collect()
    }
}

/// Copies the code of `regions` (offsets in the image, whole functions). `aim` says where an address outside of them
/// lies for the copy. None leaves it as it is. Nothing is copied when `digest` is not the code's.
///
/// # Safety
/// `base` is a mapped image whose code no thread changes meanwhile. What `aim` answers fits the instruction and lives as
/// long as the process.
pub unsafe fn copy_code(
    base: usize,
    regions: &[Range<usize>],
    digest: u64,
    aim: impl Fn(&Named) -> Result<Option<usize>, CopyError>,
) -> Result<CodeCopy, CopyError> {
    let mut found = 0xcbf2_9ce4_8422_2325;
    let mut named = Vec::new();
    let mut entries = Vec::new();
    let mut length = 0usize;
    let mut placed = Vec::new();
    for region in regions {
        // SAFETY: mapped code, by contract.
        let code = unsafe { std::slice::from_raw_parts((base + region.start) as *const u8, region.len()) };
        sites(base, region, code, &mut found, &mut named)?;
        // SAFETY: by contract.
        entries.extend(unsafe { functions(base, region) });
        placed.push((region.clone(), length));
        length += region.len().next_multiple_of(16);
    }
    if found != digest {
        return Err(CopyError::OtherCode(found));
    }
    let relays = length;
    length += named.iter().filter(|site| site.named.code).count() * RELAY;
    let unwind = length;
    // Each unwind data has at most 255 codes.
    length += entries.len() * (4 + 512);
    let table = length;
    length += entries.len() * size_of::<IMAGE_RUNTIME_FUNCTION_ENTRY>();
    let block = crate::tls::near_block(base, 0, length).map_err(|_| CopyError::NoRoom)? as usize;
    let copy = CodeCopy { base, regions: placed.into_iter().map(|(r, at)| (r, block + at)).collect() };

    for (region, at) in &copy.regions {
        // SAFETY: mapped code, copied into fresh memory of its size.
        unsafe { std::ptr::copy_nonoverlapping((base + region.start) as *const u8, *at as *mut u8, region.len()) };
    }
    let mut relay = block + relays;
    for Site { named, field, next } in &named {
        let mut to = match copy.at(named.to) {
            Some(to) => to,
            None => aim(named)?.unwrap_or(base.wrapping_add(named.to)),
        };
        let at = |rva: usize| copy.at(rva).ok_or(CopyError::Instruction(rva));
        // The end of a region's last instruction lies just behind it.
        let from = at(next - 1)? + 1;
        if named.code && i32::try_from(to as i64 - from as i64).is_err() {
            // SAFETY: room for one relay a branch was set aside.
            unsafe {
                std::ptr::copy_nonoverlapping([0xffu8, 0x25, 0, 0, 0, 0].as_ptr(), relay as *mut u8, 6);
                ((relay + 6) as *mut u64).write_unaligned(to as u64);
            }
            to = relay;
            relay += RELAY;
        }
        let value = i32::try_from(to as i64 - from as i64).map_err(|_| CopyError::Reach(named.by))?;
        // SAFETY: a 32-bit field of an instruction in the copy.
        unsafe { (at(*field)? as *mut i32).write_unaligned(value) };
    }

    let mut info = block + unwind;
    for (i, [begin, end, data]) in entries.iter().enumerate() {
        let from = base + *data as usize;
        // SAFETY: unwind data of the mapped image. It goes into the room set aside.
        unsafe {
            let head = (from as *const [u8; 4]).read();
            // Version 1 with no handler and no chain. Codes come in pairs.
            if head[0] != 1 {
                return Err(CopyError::Unwind(*begin as usize));
            }
            let bytes = 4 + usize::from(head[2]).next_multiple_of(2) * 2;
            std::ptr::copy_nonoverlapping(from as *const u8, info as *mut u8, bytes);
            let at = copy.at(*begin as usize).ok_or(CopyError::Unwind(*begin as usize))? - block;
            ((block + table) as *mut [u32; 3])
                .add(i)
                .write_unaligned([at as u32, at as u32 + (end - begin), (info - block) as u32]);
            info += bytes.next_multiple_of(4);
        }
    }
    let mut before = 0;
    // SAFETY: our own block, complete now. The table lies in it and lives as long as the process.
    unsafe {
        if VirtualProtect(block as *const _, length, PAGE_EXECUTE_READ, &mut before) == 0 {
            return Err(CopyError::NoRoom);
        }
        FlushInstructionCache(GetCurrentProcess(), block as *const _, length);
        if !RtlAddFunctionTable((block + table) as *const _, entries.len() as u32, block as u64) {
            return Err(CopyError::NoRoom);
        }
    }
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two functions, one that calls the other, the title's data and a function that stays. Laid out as an image.
    fn image() -> usize {
        let base = crate::tls::near_block(image as fn() -> usize as usize, 0, 0x4000).unwrap() as usize;
        let mut code = vec![0u8; 0x4000];
        let mut put = |at: usize, bytes: &[u8]| code[at..at + bytes.len()].copy_from_slice(bytes);
        put(0x3c, &0x100u32.to_le_bytes());
        put(0x118 + 112 + 24, &0x800u32.to_le_bytes());
        put(0x118 + 112 + 28, &24u32.to_le_bytes());
        for (at, word) in [0x1000u32, 0x1014, 0x900, 0x1100, 0x1109, 0x900].into_iter().enumerate() {
            put(0x800 + 4 * at, &word.to_le_bytes());
        }
        // sub rsp, 0x28
        put(0x900, &[1, 4, 1, 0, 4, 0x42, 0, 0]);
        // 1000: sub rsp, 0x28; call 1100; add eax, [2000]; add rsp, 0x28; (jmp over nothing) ret
        put(0x1000, &[0x48, 0x83, 0xec, 0x28, 0xe8, 0xf7, 0, 0, 0, 0x03, 0x05, 0xf1, 0x0f, 0, 0, 0x48, 0x83, 0xc4, 0x28, 0xc3]);
        // 1100: mov eax, [2004]; jmp 1200
        put(0x1100, &[0x8b, 0x05, 0xfe, 0x0e, 0, 0, 0xe9, 0xf5, 0, 0, 0]);
        // 1200: add eax, 1000; ret
        put(0x1200, &[0x05, 0xe8, 3, 0, 0, 0xc3]);
        put(0x2000, &[1, 0, 0, 0, 20, 0, 0, 0]);
        let mut before = 0;
        // SAFETY: fresh memory of that size.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), base as *mut u8, code.len());
            VirtualProtect(base as *const _, 0x4000, 0x40, &mut before);
        }
        base
    }

    const REGIONS: [Range<usize>; 2] = [0x1000..0x1014, 0x1100..0x110b];

    fn digest(base: usize) -> u64 {
        // SAFETY: the image above.
        match unsafe { copy_code(base, &REGIONS, 0, |_| Ok(None)) } {
            Err(CopyError::OtherCode(found)) => found,
            _ => panic!("0 is no digest"),
        }
    }

    extern "win64" fn other() -> u32 {
        7
    }

    #[test]
    fn a_copy_runs_over_other_data_and_the_original_over_its_own() {
        let base = image();
        let data = crate::detour::near_data(base, 16).unwrap();
        // SAFETY: data of ours, and code made for these signatures.
        unsafe {
            (data as *mut [u32; 2]).write([300, 4000]);
            let copy = copy_code(base, &REGIONS, digest(base), |n| {
                Ok((0x2000..0x2008).contains(&n.to).then(|| data + n.to - 0x2000))
            })
            .unwrap();
            let run = |at: usize| std::mem::transmute::<usize, extern "win64" fn() -> u32>(at)();
            assert_eq!(run(copy.at(0x1000).unwrap()), 300 + 4000 + 1000);
            assert_eq!(run(base + 0x1000), 1 + 20 + 1000);
            assert_eq!(copy.at(0x1200), None);
        }
    }

    #[test]
    fn a_call_can_lead_to_a_function_of_ours_far_away() {
        let base = image();
        let only = [0x1000..0x1014];
        // SAFETY: as above.
        unsafe {
            let Err(CopyError::OtherCode(digest)) = copy_code(base, &only, 0, |_| Ok(None)) else { panic!() };
            let copy = copy_code(base, &only, digest, |n| Ok(n.code.then_some(other as *const () as usize))).unwrap();
            let run: extern "win64" fn() -> u32 = std::mem::transmute(copy.at(0x1000).unwrap());
            assert_eq!(run(), 7 + 1);
        }
    }

    #[test]
    fn other_code_is_refused_and_moved_data_is_not() {
        let base = image();
        let known = digest(base);
        // SAFETY: the image above, which nothing runs.
        unsafe {
            // The first data word is named somewhere else.
            ((base + 0x100b) as *mut u32).write_unaligned(0xff5);
            assert_eq!(digest(base), known);
            // `sub` instead of `add`.
            ((base + 0x1009) as *mut u8).write(0x2b);
            assert_ne!(digest(base), known);
        }
    }
}
