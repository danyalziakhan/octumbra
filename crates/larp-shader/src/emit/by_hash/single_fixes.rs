// Fixes for single programs. They stay out of the translator's digest (`translation_format::stock_source`)
// and key only the programs they name, so no other saved shader is made again.
use super::Feed;

/// CS_RaytracingResolve for people. They test a scalar register that holds a number on one path
/// and a stale lane mask on another. Such a test is one compare for the whole wave.
/// The rule is from larp-more-better, pull request 830 (GPL-3.0-or-later). It changes no other
/// program of this title version.
const NUMBER_OR_MASK: [u64; 20] = [
    0x0ae6_9044_bfd1_5035, 0x1a10_89a1_8f7f_f5f8, 0x203f_78ef_ece5_bbdf, 0x38e7_dedf_37c9_0130,
    0x4e69_dc87_70bf_27fc, 0x52ab_310c_43b9_f99c, 0x5c10_a560_26ce_13dd, 0x695f_ebfd_5efc_ed05,
    0x7b95_6e1f_6d56_609f, 0x810e_4e3c_f423_7f07, 0x82d4_69a7_fec6_4cb4, 0x842d_e0c3_2bc8_dcc5,
    0x9674_4a8c_d6c0_588f, 0xa126_6cc7_391a_e0d6, 0xa732_84b6_0aa3_03ed, 0xb740_639a_48e6_88c6,
    0xbe85_f65a_5865_6cec, 0xe2b8_58e5_6873_1a51, 0xf018_c205_b519_9d39, 0xfcd4_5c3d_0020_311b,
];

/// The writers of lamp shadows traced in screen space alone. Each stores one packed byte into two
/// atlases. These are the stores into the atlas the lighting reads (table 1 +0x160). It holds
/// `lit_byte` of that byte (shaders/replace/shadow_atlas_byte.hlsli).
const LIT_STORES: [(u64, &[usize]); 2] =
    [(0xeb9a_057a_81d1_8c42, &[0x6410]), (0xe6ac_855a_4cdd_b16d, &[0x70b0, 0x70c4])];

/// Road materials whose four normal reads take a gradient from a neighbor that may not have made
/// its coordinates, which shows as dark specks under headlights. `Module::road_normal_gradients`
/// corrects them. The list is from Vodka Continued by ClemEsBot1 (GPL-3.0-or-later).
const ROAD_NORMALS: [u64; 41] = [
    0x023e_53b0_8ce0_1357, 0x0746_f240_954d_3125, 0x1359_95ff_ecbc_861a, 0x149e_9a12_03ec_ddb3,
    0x17f0_5cc0_a2ff_4316, 0x1dd9_6b17_7b71_fda2, 0x2af2_776a_4074_8f7f, 0x3c42_417f_3375_057e,
    0x419e_bf0b_f457_bb1c, 0x4963_85b7_a540_0d0e, 0x52c5_4614_953c_faf4, 0x54fa_c5d3_e86f_9aa3,
    0x5a94_c88f_2ee4_0bc8, 0x5bfc_2711_d761_4aac, 0x64d9_a8c6_5c92_7eaf, 0x6687_e330_10d0_4fa8,
    0x67e0_5575_327a_87af, 0x6b6d_b9f1_a526_daeb, 0x6c3a_24ab_3406_c760, 0x6de7_0414_a201_c811,
    0x6e9e_6af0_7741_8e4b, 0x6fa6_7c6b_b8d4_2ea3, 0x70cb_520e_f827_5799, 0x71f3_18de_cc12_33b0,
    0x7302_48aa_a698_7cc1, 0x7da1_402a_bc1d_4af4, 0x811d_ef3a_36d9_1267, 0x89a4_90ad_57e1_8211,
    0x95d1_4fac_2a5b_5840, 0xb6b2_c652_37da_725c, 0xb77b_6edd_733f_b420, 0xb99b_21da_73f6_267e,
    0xbb23_eaac_564f_1d86, 0xbba9_63a7_3239_297d, 0xcbfe_ba8f_ce1d_d1ae, 0xce86_cdee_a9f1_b2c7,
    0xd54b_a0ff_001d_abdd, 0xe5b2_121a_02f4_f741, 0xec61_eb0b_02eb_d410, 0xf583_acad_6877_a928,
    0xf6f8_ce9d_dc56_4d30,
];

/// The G-buffer programs that cut fur layers: on bodies and on the ground, each plain and with
/// alpha clip, and the same four for mirrors. `Module::cheaper_fur` leaves out work whose result
/// is not used. The output is the same.
const LAYERED_FUR: [u64; 8] = [
    0x7e29_8c40_5883_1916, 0xa565_0efa_ef27_41c6, 0x8606_d59b_97c4_bcde, 0x21f9_7483_e8f5_b579,
    0xe7d7_6f8e_aa6a_0360, 0xa11a_c2e3_83d7_13c2, 0x9c70_7380_b6da_2a2b, 0xa780_9ab1_1aac_4484,
];

/// A vehicle paint program whose buffer reads wait for each other, although their addresses are known
/// early. `Module::reads_together` moves them up. The output is the same.
const EARLY_READS: [u64; 1] = [0x19ac_d330_dacc_8f32];

/// The same for texture reads as well. A program for lamps.
const EARLY_TEXTURES: [u64; 1] = [0x48e7_4d16_cbfa_45e3];

/// Two programs for simple models of far objects, the second for burning ones. Each reads three textures in three loops, each loop
/// once for every texture in the wave. A helper lane leaves such a loop on its own, and its quad then reads a wrong texture level.
/// `Module::read_own_textures` lets each lane read its own at once.
const TEXTURE_LOOPS: [u64; 2] = [0x59b1_ba49_4f18_c894, 0xb8ca_32a6_899b_87fb];

/// A material whose float operations are written without the `fast` flag. The driver then keeps their order, which
/// is more exact and here also faster.
const EXACT_FLOATS: [u64; 1] = [0x47ec_4323_5084_505f];

/// Products of 0 and infinity or NaN. The console's `v_mul_legacy_f32` gives 0, a plain multiply NaN.
const EXACT_PRODUCTS: [(u64, &[usize]); 7] = [
    // Deferred lighting divides the diffuse color by 1 - reflectance and multiplies it back.
    (0xeb85_ee57_dc64_978f, &[0x0fd8, 0x0fdc, 0x0fe0]),
    (0x5a53_c4e2_b914_4bea, &[0x10c8, 0x10cc, 0x10d0]),
    (0xe719_b4c6_e4da_60b5, &[0x0fd8, 0x0fdc, 0x0fe0]),
    // A layer with a weight of 0 whose normal is NaN, as with constant texture coordinates.
    (0xf24d_ca16_05df_76a6, LAYER_WEIGHTS),
    (0x07f1_c16d_f26b_ed93, LAYER_WEIGHTS),
    // CS_SkyRadianceCache_Camera_BlurAndApply: the map coordinate of a direction of zero.
    (0x7ec3_2976_ba4a_1227, &[0x06a4, 0x06a8]),
    // The reflection filter weighs an infinite color with 1 / infinity.
    (0x4031_c6c0_5fa7_ec48, &[0x0278, 0x027c, 0x0280, 0x0284, 0x0288]),
];
const LAYER_WEIGHTS: &[usize] = &[
    0x3580, 0x3590, 0x35a8, 0x5e8c, 0x607c, 0x60f4, 0x6274, 0x6278, 0x68dc, 0x68e0, 0x68e4, 0x68e8,
    0x68ec, 0x68f0, 0x6bd0, 0x6bd4, 0x7108, 0x710c, 0x7110,
];

const NUMBER_TAG: u64 = 0x4f43_4649_5800_0001;
const LIT_TAG: u64 = 0x4f43_4649_5800_0002;
#[cfg(test)]
thread_local! {
    /// Leaves the road and fur rewrites out, for a test that compares both translations.
    pub(crate) static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
const ROAD_TAG: u64 = 0x4f43_4649_5800_0003;
const EXACT_TAG: u64 = 0x4f43_4649_5800_0004;
const FUR_TAG: u64 = 0x4f43_4649_5800_0005;
const ARRAY_TAG: u64 = 0x4f43_4649_5800_0007;
const EARLY_TAG: u64 = 0x4f43_4649_5800_0008;
const TEXTURES_TAG: u64 = 0x4f43_4649_5800_0009;
const LOOPS_TAG: u64 = 0x4f43_4649_5800_000a;
const FLOATS_TAG: u64 = 0x4f43_4649_5800_000b;

thread_local! {
    static NUMBER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) struct Entered(bool);

impl Drop for Entered {
    fn drop(&mut self) {
        NUMBER.set(self.0);
    }
}

/// Turns on what applies to the program `hash` until the result is dropped.
pub(crate) fn enter(hash: u64) -> Entered {
    Entered(NUMBER.replace(NUMBER_OR_MASK.contains(&hash)))
}

pub(crate) fn number_or_mask() -> bool {
    NUMBER.get()
}

pub(in crate::emit) fn lit_store(hash: u64, offset: usize) -> bool {
    LIT_STORES.iter().any(|(h, at)| *h == hash && at.contains(&offset))
}

pub(in crate::emit) fn exact_product(hash: u64, offset: usize) -> bool {
    EXACT_PRODUCTS.iter().any(|(h, at)| *h == hash && at.contains(&offset))
}

pub(crate) fn road_normals(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    ROAD_NORMALS.contains(&hash)
}

pub(crate) fn layered_fur(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    LAYERED_FUR.contains(&hash)
}

pub(crate) fn early_reads(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    EARLY_READS.contains(&hash)
}

pub(crate) fn early_textures(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    EARLY_TEXTURES.contains(&hash)
}

pub(crate) fn texture_loops(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    TEXTURE_LOOPS.contains(&hash)
}

pub(crate) fn exact_floats(hash: u64) -> bool {
    #[cfg(test)]
    if PLAIN.get() {
        return false;
    }
    EXACT_FLOATS.contains(&hash)
}

/// A lamp shadow program that keeps an array of 12 words in registers, v5 to v16. Its index is at most 11, as
/// `11eeb27c2d15980d` holds the lowest and highest word to that. Without a limit, each access is compared with
/// all registers behind the array as well.
const SHORT_ARRAY: u64 = 0x2620_6188_6907_2a85;

/// How many registers an indexed read or write can reach.
pub(crate) fn array_len(hash: u64) -> u8 {
    #[cfg(test)]
    if PLAIN.get() {
        return u8::MAX;
    }
    if hash == SHORT_ARRAY && !crate::emit::host_is_amd() { 12 } else { u8::MAX }
}

pub(super) fn feed(hash: u64, f: &mut Feed) -> bool {
    let number = NUMBER_OR_MASK.contains(&hash);
    if number {
        f.u64(NUMBER_TAG);
    }
    let lit = LIT_STORES.iter().find(|e| e.0 == hash);
    if let Some((_, at)) = lit {
        f.u64(LIT_TAG);
        f.list(at, |f, &at| f.usize(at));
    }
    let road = road_normals(hash);
    if road {
        f.u64(ROAD_TAG);
    }
    let exact = EXACT_PRODUCTS.iter().find(|e| e.0 == hash);
    if let Some((_, at)) = exact {
        f.u64(EXACT_TAG);
        f.list(at, |f, &at| f.usize(at));
    }
    let fur = layered_fur(hash) && !crate::emit::host_is_amd();
    if fur {
        f.u64(FUR_TAG);
    }
    let early = early_reads(hash) && !crate::emit::host_is_amd();
    if early {
        f.u64(EARLY_TAG);
    }
    let textures = early_textures(hash) && !crate::emit::host_is_amd();
    if textures {
        f.u64(TEXTURES_TAG);
    }
    let loops = texture_loops(hash) && !crate::emit::host_is_amd();
    if loops {
        f.u64(LOOPS_TAG);
    }
    let floats = exact_floats(hash) && !crate::emit::host_is_amd();
    if floats {
        f.u64(FLOATS_TAG);
    }
    let array = array_len(hash) != u8::MAX;
    if array {
        f.u64(ARRAY_TAG);
    }
    number
        || lit.is_some()
        || road
        || exact.is_some()
        || fur
        || early
        || textures
        || loops
        || floats
        || array
}

#[cfg(test)]
mod tests {
    use crate::emit::by_hash::{CODE, Code};

    #[test]
    fn both_halves_of_a_group_meet_before_a_plant_batch_is_signed_off() {
        const BARRIER: u32 = 0xbf8a_0000;
        // Code length and key, the first lane's branch, the wait before the count is read.
        const PROGRAMS: [(usize, u64, usize, usize); 6] = [
            (21376, 0x0d55_91d8_3a5a_8bcb, 0x4ee8, 0x4f30),
            (11136, 0x0454_e1ad_b35e_9aac, 0x26c8, 0x2710),
            (8832, 0x3038_4946_b5c4_c819, 0x1e74, 0x1eb0),
            (8832, 0x9b23_a084_7bc3_2624, 0x1e74, 0x1eb0),
            (19584, 0x3f88_2082_9385_7e16, 0x4808, 0x4850),
            (19584, 0xf37f_3f88_02d6_64ce, 0x4800, 0x4848),
        ];
        for (len, fnv, before, after) in PROGRAMS {
            let rules: Vec<&Code> = CODE.iter().filter(|r| r.len == len && r.fnv == fnv).collect();
            let [count, read] = rules[..] else { panic!("{fnv:#018x}: {} rules", rules.len()) };
            assert_eq!((count.from, read.from, read.to), (before, after, after + 4), "{fnv:#018x}");
            assert_eq!(count.to, before + 4 * count.words.len(), "{fnv:#018x}");
            assert!(count.to <= read.from && read.to <= len, "{fnv:#018x}");
            assert_eq!((count.words[0], read.words), (BARRIER, &[BARRIER][..]), "{fnv:#018x}");
            // The other lanes still pass the count and not the second meeting.
            assert_eq!(count.words[2] >> 16, 0xbf88, "{fnv:#018x}: s_cbranch_execz");
            let target = before + 12 + 4 * (count.words[2] & 0xffff) as usize;
            assert!((count.to..=read.from).contains(&target), "{fnv:#018x}: to {target:#x}");
            assert!(!count.every_host && !read.every_host, "{fnv:#018x}");
        }
    }

    /// Runs the first words of the light grid's program for one tile and gives its left, right, top
    /// and bottom edge as parts of the picture.
    fn light_grid_edges(size: [u32; 2], tile: [u32; 2]) -> [f32; 4] {
        const FNV: u64 = 0xe7e7_54db_dba2_9163;
        let rule = CODE.iter().find(|r| r.len == 47232 && r.fnv == FNV).unwrap();
        assert_eq!(rule.words.len() * 4, rule.to - rule.from);
        let code: Vec<u8> = rule.words.iter().chain(&[0xbf81_0000]).flat_map(|w| w.to_le_bytes()).collect();
        // The view's constants are in s16 until the program loads others over them.
        let (mut view, mut s, mut v) = (true, [0u32; 128], [0f32; 256]);
        for i in crate::gfx10::decode(&code).unwrap() {
            let text = i.text(true).replace(',', "");
            let words: Vec<&str> = text.split_whitespace().collect();
            let read = |name: &str, v: &[f32; 256]| match name.strip_prefix('v') {
                Some(n) => v[n.parse::<usize>().unwrap()],
                None => match name.strip_prefix("lit(0x") {
                    Some(n) => f32::from_bits(u32::from_str_radix(n.trim_end_matches(')'), 16).unwrap()),
                    None => name.parse().unwrap(),
                },
            };
            let to = words.get(1).and_then(|r| r.strip_prefix('v')).and_then(|r| r.parse::<usize>().ok());
            match (words[0], to) {
                ("s_buffer_load_dwordx2", _) if words[2] == "s[16:19]" && words[3] == "0x000044" => {
                    assert!(view && words[1] == "s[44:45]");
                    s[44..46].copy_from_slice(&size.map(|n| (n as f32).to_bits()));
                }
                ("s_buffer_load_dwordx4", _) if words[1] == "s[16:19]" => view = false,
                ("v_cvt_f32_u32", Some(to)) if ["v0", "v1"].contains(&words[2]) => {
                    v[to] = tile[usize::from(words[2] == "v1")] as f32;
                }
                ("v_rcp_iflag_f32", Some(to)) if words[2].starts_with('s') => {
                    v[to] = 1.0 / f32::from_bits(s[words[2][1..].parse::<usize>().unwrap()]);
                }
                ("v_add_f32", Some(to)) => v[to] = read(words[2], &v) + read(words[3], &v),
                ("v_mul_legacy_f32", Some(to)) => {
                    let x = read(words[2], &v) * read(words[3], &v);
                    v[to] = if words.last() == Some(&"clamp") { x.clamp(0.0, 1.0) } else { x };
                }
                _ => {}
            }
        }
        [v[44], v[42], v[43], v[41]]
    }

    #[test]
    fn a_tile_of_the_light_grid_covers_its_own_pixels() {
        for size in [[1472, 832], [1280, 720], [1920, 1080], [1968, 1104], [2960, 1664], [3440, 1440]] {
            let count = size.map(|n: u32| n.div_ceil(32));
            for x in 0..count[0] {
                for y in 0..count[1] {
                    let edges = light_grid_edges(size, [x, y]);
                    let right = [(x, 0), (x + 1, 0), (y, 1), (y + 1, 1)]
                        .map(|(n, axis)| (n * 32).min(size[axis]) as f32 / size[axis] as f32);
                    for (edge, right) in edges.into_iter().zip(right) {
                        assert!((edge - right).abs() < 1e-6, "{size:?} tile {x} {y}: {edge} for {right}");
                    }
                    // Where 32 divides the size, the edges are the title's own to the last bit.
                    if size == [1472, 832] {
                        let part = |n: u32, of: u32| n as f32 * (1.0 / of as f32);
                        let title = [part(x, count[0]), part(x + 1, count[0]), part(y, count[1]), part(y + 1, count[1])];
                        assert_eq!(edges.map(f32::to_bits), title.map(f32::to_bits), "tile {x} {y}");
                    }
                }
            }
        }
    }
}
