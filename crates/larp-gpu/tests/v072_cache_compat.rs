//! Release guard for v0.7.2 (eeb86ae). Run after building larp with the release DXC.
//! Set OCTUMBRA_SHADER_REPLACE_DIR to check a staged package instead of the build tree.
//! Before building, use `-- --skip shipped_replacements` to check just the source invariants.
//! A new executable still changes the manifest identity. These checks guard the
//! formats and key inputs, not actual driver acceptance or a warm launch.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

include!("../src/retired_shaders.rs");

const SHADER: &str = include_str!("../src/shader_cache.rs");
const MANIFEST: &str = include_str!("../src/pipeline/manifest.rs");
const BLOBS: &str = include_str!("../src/pipeline/blobs.rs");
const CREATED: &str = include_str!("../src/pipeline/created.rs");
const SAMPLERS: &str = include_str!("../src/pipeline/samplers.rs");
const MAKE: &str = include_str!("../src/pipeline/make.rs");
const HOST: &str = include_str!("../src/pipeline/host.rs");

fn repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

#[test]
fn disk_formats() {
    for (source, declaration) in [
        (SHADER, r#"const MAGIC: &[u8; 4] = b"VSH5";"#),
        (SHADER, "CacheKey::for_version(id, 2, &input)"),
        (
            MANIFEST,
            r#"const FILE_PREFIX: &str = "warm-manifest-v2-";"#,
        ),
        (MANIFEST, r#"const MAGIC: &[u8; 8] = b"VICMAN02";"#),
        (MANIFEST, r#"const VERSION: &[u8] = b"warm-manifest-v2";"#),
        (MANIFEST, "const IDENTITY: usize = 32;"),
        (MANIFEST, "const HEADER: usize = MAGIC.len() + IDENTITY;"),
        (MANIFEST, "const RECORD: usize = 32;"),
        (BLOBS, r#"const TAG: &[u8; 8] = b"VICBLOB1";"#),
        (BLOBS, "const HEADER: usize = 8 + 8 + 16;"),
        (CREATED, r#"const TAG: &[u8; 8] = b"VICPSOS1";"#),
        (CREATED, r#"const SHADERS_TAG: &[u8; 8] = b"VICPSHD1";"#),
        (
            CREATED,
            r#"const STAGES: [&str; 8] = ["vertex", "pixel", "domain", "hull", "geometry", "compute", "amplification", "mesh"];"#,
        ),
        (SAMPLERS, "const GENERATION: u32 = 1;"),
        (
            HOST,
            "Version: windows::Win32::Graphics::Direct3D12::D3D_ROOT_SIGNATURE_VERSION_1_1,",
        ),
    ] {
        assert!(
            source.lines().any(|line| line.trim() == declaration),
            "changed v0.7.2 declaration: {declaration}"
        );
    }
    let key = larp_pipeline::CacheKey::for_version("shader.dxil", 2, b"v072");
    assert_eq!(
        key.to_hex(),
        "0c0ea0fe3bb6cd93cb1ae92edfbc83b044a9e31106b0912894c3b327ae465a83"
    );
}

// Conservative source snapshots. Normalize checkout line endings and frame
// inputs separately so moving bytes from one input to the next is visible.
fn pin(label: &str, inputs: impl IntoIterator<Item = impl AsRef<str>>, expected: &str) {
    let mut hash = blake3::Hasher::new();
    for input in inputs {
        let text = input.as_ref().replace("\r\n", "\n");
        hash.update(&(text.len() as u64).to_le_bytes());
        hash.update(text.as_bytes());
    }
    let actual = hash.finalize().to_hex();
    assert_eq!(actual.as_str(), expected, "{label} changed since v0.7.2");
}

/// `text` without the marked raw reflection blocks, which no stock program's key covers
/// (`translation_format::stock_source`).
fn stock(text: &str) -> String {
    let mut inside = false;
    text.replace("\r\n", "\n")
        .split_inclusive('\n')
        .filter(|line| match line.trim() {
            "// rr-raw:begin" => {
                inside = true;
                false
            }
            "// rr-raw:end" => {
                inside = false;
                false
            }
            _ => !inside,
        })
        .collect()
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            paths.extend(files(&entry.path()));
        } else {
            paths.push(entry.path());
        }
    }
    paths.sort();
    paths
}

#[test]
fn translation_inputs() {
    // build() hashes both the translator and shader_cache.rs itself.
    pin(
        "translator",
        larp_shader::sources().iter().copied().chain([SHADER]).map(stock),
        "4c642324efac62b2d88d64cbae892250ef226a654b420534bb9a06a9953c54fc",
    );
    // Per-program rules are deliberately excluded from sources().
    let src = repo().join("crates/larp-shader/src/emit");
    let rules = files(&src.join("by_hash"))
        .into_iter()
        .filter(|path| {
            path.extension().is_some_and(|e| e == "rs")
                && !path.ends_with("reflection_tests.rs")
                && !path.ends_with("sun_tile_tests.rs")
                && !path.ends_with("rr_raw.rs")
                && !path.ends_with("single_fixes.rs")
        })
        .chain([src.join("sites/table.rs")])
        .map(|path| fs::read_to_string(path).unwrap());
    let rules = rules.map(|text| stock(&text));
    pin(
        "per-program rules",
        rules,
        "fbc3383ad6fc57e501d392e65c1e5a362e6fa370d3b5471ddd136c21f1d30cf1",
    );
}

// The private key builders have no single version number. Limit the snapshots
// to the relevant sections so e.g. changing the worker queue stays possible.
fn section<'a>(source: &'a str, start: &str, end: &str) -> &'a str {
    let from = source
        .find(start)
        .unwrap_or_else(|| panic!("missing {start}"));
    source[from..]
        .split_once(end)
        .unwrap_or_else(|| panic!("missing {end} after {start}"))
        .0
        .trim_end_matches('\r')
}

#[test]
fn pipeline_keys() {
    // 16x anisotropic filtering (`LARP_ANISO_16`, on by default) moved three of
    // these: the identity names it, `build` raises the static samplers it is
    // for, and `samplers.rs` lists their 16x forms after the title's 27. The
    // names of the pipelines without one stay (`places_lookup_encodes_title_and_unlisted_with_generation`),
    // and so do all of them with the option off: measured, 6857 of 6857 were
    // read from an earlier build's cache, and 45 of 6859 made again with it on.
    // The forms for raw reflections and hit corners and the tile lists AMD keeps moved the identity, as `active` decides on them.
    pin(
        "warm identity",
        [
            section(MANIFEST, "impl Parts {", "fn exe_hash()"),
            // Off, the marked block leaves nothing out:
            // `material_masks_are_left_out_only_where_raw_reflections_are_asked_for`.
            &stock(section(
                include_str!("../src/shader_replace.rs"),
                "pub(crate) fn identity()",
                "fn folder()",
            )),
        ],
        "fe38f1bde032b005039e3653fce390613c92c1bcaa053e71f44aef3bb2c20b32",
    );
    pin(
        "pipeline keys",
        [
            section(MAKE, "pub(crate) fn key_of", "\n}"),
            section(MAKE, "fn quad_key(", "\n}"),
            section(BLOBS, "pub(crate) fn name(", "\n}"),
            section(BLOBS, "fn path_of(", "\n}"),
            section(CREATED, "const FILE:", "const STAGES:").trim(),
            section(HOST, "pub(crate) fn describe(", "#[cfg(test)]"),
        ],
        "3f88bd2a41c58cf2603f4537b4f6b412052103f0639891dc9adc1b25206f0fc0",
    );
    // Stage selection, shared SRVs and descriptor flags affect the serialized
    // root even before the first root parameter is pushed. Start at fn build(
    // because HostPipeline::new intentionally routes only the two NVIDIA
    // sun-tile compute shaders to lean=true without altering fn build or any
    // other pipeline's root signature or blob key.
    pin(
        "root signature and blob inputs",
        [
            section(HOST, "const RECTANGLES:", "pub(crate) struct Stage"),
            section(HOST, "pub(crate) fn table_srv_range_flags(", "\n}"),
            section(HOST, "fn build(", "let make = |desc:"),
            section(HOST, "fn code_bytes", "\n#[cfg(test)]"),
        ],
        "791d77491eb5a00c05991d79f459686e5ce7e4f8f87a6b305a1cf18faab65521",
    );
    // Include the conversion both to and from sampler words, as well as
    // the ordered table and the places appended to the serialized root.
    pin(
        "static sampler encoding",
        [section(SAMPLERS, "type Words =", "\n#[cfg(test)]")],
        // The snapshot includes Wine priming (#3377). Native places and descriptor fields are unchanged.
        "e627e777d017f6248386f11554199c4af3cb7c988aaa0f969c35b7ed230bae37",
    );
    // Identical keys still miss if the host bucket or payload format moves.
    pin(
        "pipeline blob directory and payload",
        [
            section(
                BLOBS,
                "pub fn use_pipeline_cache(",
                "pub(crate) fn save_created(",
            ),
            section(BLOBS, "const TAG:", "fn hex_pair("),
        ],
        "5fd62137430a8b0d9804e5d61106493350da9db0e39b9e329d18a59fd6d8c074",
    );
}

#[test]
fn replacement_inputs() {
    // A stale build tree must not hide a source edit, addition or removal.
    let dir = repo().join("shaders/replace");
    let sources = files(&dir)
        .into_iter()
        .filter(|path| path.extension().is_some_and(|e| e != "md"))
        .flat_map(|path| {
            [
                path.strip_prefix(&dir)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                fs::read_to_string(path).unwrap(),
            ]
        });
    let build = include_str!("../../../apps/larp/build.rs");
    pin(
        "replacement sources and compiler options",
        sources.chain([
            section(build, "const STAGES:", "fn modified(").to_owned(),
            section(build, "fn compile(", "fn stage_replacements(").to_owned(),
            section(build, "fn replacements()", "compile_pending(jobs,").to_owned(),
        ]),
        "fc2b91049225647cf29abbc7a0e7a7f4c6fa760c1641ac11c9d0e44c463b4c5b",
    );
}

// larp-gpu has no SHA-256 dependency. Use one batch of the platform's
// checksum tool, with file names passed as data, never as shell code.
fn sha256(dir: &Path, names: &[String]) -> Vec<String> {
    #[cfg(windows)]
    let output = Command::new("powershell.exe")
        .current_dir(dir)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"$ErrorActionPreference = 'Stop'
            foreach ($name in $env:OCTUMBRA_HASH_FILES.Split('|')) {
                (Get-FileHash -LiteralPath $name -Algorithm SHA256).Hash.ToLowerInvariant()
            }"#,
        ])
        .env("OCTUMBRA_HASH_FILES", names.join("|"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let hashes: Vec<_> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.split_whitespace().next().unwrap().to_owned())
        .collect();
    assert_eq!(hashes.len(), names.len());
    hashes
}

#[test]
fn shipped_replacements() {
    let package = std::env::var_os("OCTUMBRA_SHADER_REPLACE_DIR");
    let dir = package
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| repo().join("target/shader-replace"));
    assert!(
        dir.is_dir(),
        "missing {}: build larp first or set OCTUMBRA_SHADER_REPLACE_DIR to a staged shader-replace folder",
        dir.display()
    );
    let expected: BTreeMap<_, _> = SHA256SUMS
        .lines()
        .map(|line| {
            let (digest, name) = line.split_once("  ").unwrap();
            (name, digest)
        })
        .collect();
    assert_eq!(expected.len(), 224);
    let mut names = Vec::new();
    for path in files(&dir) {
        let name = path
            .strip_prefix(&dir)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        let Some((stem, ext)) = name.rsplit_once('.') else {
            continue;
        };
        if !matches!(
            ext.to_ascii_lowercase().as_str(),
            "dxil" | "views" | "interface" | "cbvs" | "srvs" | "tsrvs" | "tuavs"
        ) {
            continue;
        }
        // apps/larp builds retired shaders too. Only the packager excludes them.
        if package.is_none() && RETIRED.contains(&stem) {
            continue;
        }
        assert!(
            expected.contains_key(name.as_str()),
            "unexpected replacement: {name}"
        );
        names.push(name);
    }
    names.sort();
    for name in expected.keys() {
        assert!(
            names.binary_search_by(|s| s.as_str().cmp(name)).is_ok(),
            "missing replacement: {name}"
        );
    }
    for (name, digest) in names.iter().zip(sha256(&dir, &names)) {
        assert_eq!(
            digest,
            expected[name.as_str()],
            "v0.7.2 SHA-256 mismatch: {name}"
        );
    }
    // The host recognizes the road program it guards by the digest in its
    // container. With a stale one it would take ours for a player's own file.
    let road = fs::read(dir.join("d4f7cbbbf181e452.pixel.dxil")).unwrap();
    let digest: Vec<String> = road[4..20].iter().map(|b| format!("0x{b:02x}")).collect();
    assert!(
        include_str!("../src/shader_replace.rs").contains(&digest.join(", ")),
        "update ROADS in shader_replace.rs: {}",
        digest.join(", ")
    );
}

// Updated 926c46bab3b86bd6.compute.dxil, the 13 guarded ray-query
// replacement shaders, and the 5 PR #2460 (#1601) shadow-tile tracers with
// Windows SDK 10.0.26100.0 DXC. Added d4f7cbbbf181e452.pixel.dxil
// (the concrete road, #4431) with the same DXC. Updated 2dc364df5d3278b8 and
// 940c2635dc1312f4 (surface reads before the probe loop). Other files come from
// the published vodka-win64.zip (SHA-256
// 1409b689d96a380bb0b36298226e581eb538212732ccae8a753325f211e23760).
const SHA256SUMS: &str = "\
3e68b0d45f4420f44f6eb2dd9a4a1860c1c7642bf044a464373b07d22f9689e9  002e93a6cc2aa355.compute.dxil
6966a9bf74af8a97bd952c3130005f3454dd7bbd10531dcb146c7825ef1fa9b4  002e93a6cc2aa355.compute.interface
0694d3cf4d668885086090694e2df4e54acd1b50ec8faba2c91b3738da7bc890  002e93a6cc2aa355.compute.views
98c9883e51a6439358a1d435fe1ca461565fd700aef4bec8ab2a0948c221e4b5  02737aba304c298a.compute.dxil
5ce5d266ed52f99f228d49938d7b7ce23511aac1b999d70ef44da85c6875dac6  02737aba304c298a.compute.views
0f7849cad301384d027ec1c6f2a25aa69979cd6810207fb85a360541e02a5d48  07c93bfb77fecebb.compute.dxil
5e27d940fcf62c283b5940330170041d732a099b5198be6e5400b9c504d07553  07c93bfb77fecebb.compute.interface
def182a6eccc4e230efbaf5463da4a40246a70b6c93b20ac5d0b555c10354979  07c93bfb77fecebb.compute.views
ce0cdabf5cfdb9036cdb796ea97632234d589e599a437350a10da375bc6807a4  07fb4c723c4241ed.compute.dxil
fb86098da7fa0e57972fda1e54cace9a47b6b1cf8db236b479e9bd2e2bc75a05  0873f80dd84a3c5c.compute.dxil
dccf0ad09ae51baa5e15b6336ed72ff4a5e480ee2f0669b3011af419f1b98402  0873f80dd84a3c5c.compute.views
1dafff9388a3ca8c3824592604b6b56b09816cb320d4d6e5fc9df43400abb7ab  08e50a381bf0a55d.compute.dxil
f40ebddba940798f8261f5fa5d2dd8cf55d44acf88462ae315874ff92292d0b3  08e50a381bf0a55d.compute.views
0fdd8edc9633f6e71497cc7dece601cb1425e5098a292b937f5d3caeabc164d2  0908c3a85098c08c.compute.dxil
64872595ff79b8faaad43c8377241f315c5a33b3c78860e36da7a4f2e647978e  0a2ea81ca59d6510.mesh.dxil
2e263a87d5f1861fb71eab30a141719830e6a4fe291962e6e8565a7dfdaa7516  0a2ea81ca59d6510.mesh.tsrvs
2b648af97334ef7a3784544820bb995d4343f3eaa5eb07496dffe0271a6f025c  0aa7934094794dbf.compute.dxil
49009dfab394b97b7df30fcccb115befe82cd25fa80b4b20c3dd6eab7b6bd9e6  0e64f14fae060d04.compute.dxil
bed308a782cc550eec2139e6a168f1201505b37232a5c4c8783c153dd0a4c4d5  0e64f14fae060d04.compute.interface
07a6a56ef8081fedb054154abc5caa90debfe3db377e2ce1dbcb694e95f736ca  0e64f14fae060d04.compute.views
ae4996866962bd6a1c8f66506483b44ad9506381ccda981c9e731618b5826762  0e90505eff274aa4.compute.dxil
463a908c4d4b0e6a6eea9ba3d712b6b8d1ee53a08922b0a215e6f5b6a7b5d9dc  0f9382de73901605.compute.dxil
cd835a6f6753c9e4edc8c671e444c5be1012a85f81baf7639278b6d9259a72eb  0f9382de73901605.compute.views
35aec7467f1372e45c3e337339f5468877b18fa035f93d0d7c075b8c892dc396  0fa0a1fcb90a8d21.compute.dxil
da249b45f77f4bec799b31f06db0c1763697c90305970e0c272b056541a00d7c  0fa0a1fcb90a8d21.compute.views
14c3b258ece2c1123af07d176f878cbe715c8a8c145384fb8479aeb880c0977b  117143a278e9a631.compute.cbvs
809589073931d65cfdf81156009feb36971f8b05f4c31a624f3a5d11e28d1530  117143a278e9a631.compute.dxil
ff7ff1da4985d48b0f6264fbfae049fae07c7dd13022d48444f73aa3049f43a8  117143a278e9a631.compute.srvs
3fcd4445eaa27018d5a2c29a2465d45eceef4e315efcafcfa38b3710ca342f62  117143a278e9a631.compute.tsrvs
2c18725655ecb65a918de8cb048728a17c253f25945e2dc72799dea2812bf232  117143a278e9a631.compute.tuavs
8e145baf5cc9635a653dbf552ea0c7e30e201d180436dc971de12d057d0ac734  1250dc0656b3c091.compute.dxil
de73eaa758fad2c0e4a55e0d39a3d5f29932c0fc0d3899e7a1b2feaba2c36670  1250dc0656b3c091.compute.views
8f2e21a8c094e5fb2a80f25f538eded5e589eb4e798fa453226d5fcac74d69dd  136986812880cead.compute.dxil
9ceceedd1b03675869a85b223629ec9ff1da03ad5171c0f49880fa855ce94280  17829ac71aab4e8d.compute.dxil
755be56bd17ca178df03d5068a82e7f871e97553f6c9e0f93ed046d3606bcaa4  17829ac71aab4e8d.compute.views
e75b7cebd50def3779f54e47a9e6cc29e86868e73c92133d85508de4ca846cf9  191ecaed66eea3b1.compute.dxil
2a5f7d7948e873778fe532456d66d0a06c59948de2da7ce5062eab9ddfc5c854  1aa247ed3653b616.compute.dxil
a2ac4f6301fcc7590c01706e127de36e83e2cbe91638c5fa0552542bca62bef4  1f1fbd86759b3da2.compute.dxil
6bb4d2ef07469837b855d595496ab7d67137b0c96a194d3639fdfd67dc696fec  221925bf9ed4e06e.compute.dxil
e990425751e47790bf2cb141915968e58618f37954592c3634a953274b171e2c  221925bf9ed4e06e.compute.views
e4a9a259ec9b88384ca327982d3d54fba54fe700aa350101ef820274d75605f5  22f3f0f74693bff9.compute.dxil
257b11f2c30b0edeee9606422e3d0c02f6c10469db7b9e707dd3c5d12ebc7090  22f3f0f74693bff9.compute.views
e23b8ceb1be7337e717ebf50f3f2eb07f9244efb3b44743f1d5f82c56124b25d  2561af9577c47289.compute.dxil
5403e2afd06a962552e0ccb92ca74c3e90bb21f4c1346644b1ab9426bf2350a7  29f7805ffefc2e63.mesh.dxil
2e263a87d5f1861fb71eab30a141719830e6a4fe291962e6e8565a7dfdaa7516  29f7805ffefc2e63.mesh.tsrvs
3ab6ba2d15c3b19de301ab737c06395931cfcd616b697560b2a1f87d7156713c  2dc364df5d3278b8.compute.cbvs
f1fae2f20e2f77f61d838a42a98e529d9256201447e5e98d870786f09c87f08a  2dc364df5d3278b8.compute.dxil
f9fa7c5a957679e82bbc71c58876bb8aa4f77ad3f1ff15df305e053498db89aa  2dc364df5d3278b8.compute.srvs
e8a9e9e7c187d46b2fd4f1fe833448801e9fb10c3f51ab1284d0fe11795fd96a  2dc364df5d3278b8.compute.tsrvs
b6278e47bf62a41455afea4ff537355986365a4b1d62f0801f4f44d2ce79db51  2dc364df5d3278b8.compute.tuavs
3125e45a19b90502f630efa33582809a4f64a65450e6c3d3ac019ed95bbac56b  306e8053bb5c7b83.compute.dxil
559c0dc4c830eb3d4d08bcc072edd826633972a4d6e44e99d4c0436d274b221f  306e8053bb5c7b83.compute.views
a0b703a22cffc14320370c9734d17ebc6bd09a63d04b7aab3e5c9a555c6b1da5  32ed072b9f845048.compute.dxil
fd77e535ebd0d5b9ff4979196d2648489921e3d2dfe803ebb327f0327de49d71  32ed072b9f845048.compute.views
263fe8a1076c8d02e4884568126f944bfd40fb252230d5fa1d3b25fc730a74e5  34fb51b8a0312e82.compute.cbvs
f04f7db64b9d6a7b5ab13354b983ca67af4240d059a9bcb16a384020d7c79bf8  34fb51b8a0312e82.compute.dxil
588c9d502849876853d5342914ab70ed92d6b79eadc9757433ea4cc6d158b8e6  34fb51b8a0312e82.compute.srvs
a4bf2c4862347108f0b6d3149dfb6c23be10d8b5634a5b20383949e820c53307  34fb51b8a0312e82.compute.tsrvs
791a1e13ffb5dc1779fd1480c9444c4b10ea13feec9fbbf81265b21c74c3cdcc  34fb51b8a0312e82.compute.tuavs
eeb2c97af4eb6932bffc6706dc9b1b1f6d0d58bcb11aa378ef1e5e247f90a543  3592426e3e9142d8.compute.dxil
a68d650b56dc0c9e07602d5956bf2a01d938e40254231dc3771727634b3d08e0  3592426e3e9142d8.compute.views
ec9ff09a80b6b2b5f0aa769b96a28f1b409c07287e9898eacde7cdfd0cffe3f1  36f04a4ed0ad1d9b.compute.dxil
9f7d6e95ea1400b4df9bb9795394dedf86ee5e64a3c9e9335efb9ab1be4ba45b  36f04a4ed0ad1d9b.compute.views
18c54b305de26cb61f5d0f6ad90b4f7b87e56a5069affeba2efa68d27997c4de  381ef16494cc782d.compute.dxil
81aec84ef1ad0581d8176ffb27f2a625181fe34339918fa1a31140bbc3aa995d  381ef16494cc782d.compute.views
1e0e07592c83be0a6021295415edd204e9b1a399cad4954651c6a257efddfb81  3adb6fc86da11a5b.compute.dxil
9a7d6f30c5e89433516bcf11dc51f94955c97702dae1ed276dd78b860bbc3f32  3adb6fc86da11a5b.compute.views
71a6c86cd6615f57a5a977286f52a4bf6cbe6cdf22157b7231184b15c01cc72d  3d121c93c7f9a057.compute.dxil
39bd22beeb4c3b6dfaa66ff3dc6b478ad8a2dd0c3b4fde249dc38d1798dbbbbe  3d121c93c7f9a057.compute.views
f98d8561d3397c4bbfb7d9d00cad14a2a9e01cd9f98f45a61ab99e086d99899e  41d9434155880e8a.compute.dxil
c3a36e4999f2fa3c5f1a5836d523b9a617403ba7e40a1c8849f2bde9c2f3e069  41d9434155880e8a.compute.views
7bef9f9abbad6c360ab2fc66542b2c207d7bf9c137a39464f79cb523e568eb92  43ce3255529b200a.compute.dxil
950eb83d8833d2d9ace127d29a81100451d974b85caf1a12cd3c9cda020207bf  43ce3255529b200a.compute.views
262a67c033337143f558ade21ab630f56ca1912b5a8001de0873796204dd672d  43fc2af1f70920f1.pixel.cbvs
83782f3f05b9e40909b56a11400b5154b635c56e73be5b74476bf5ea94120608  43fc2af1f70920f1.pixel.dxil
bd4f7ae391be14d5bb610510e7b7d5010c26ed5314bd9b102cb6f055ba7448b9  43fc2af1f70920f1.pixel.srvs
49031fb3ab7dcac15672a4415d1296735cd19e03e4227bea6ade454d39f63b64  43fc2af1f70920f1.pixel.tsrvs
434a458e49263db7e86b6ba61664b58ecaa36e5e7737f5e51d35f6326953e020  47c46db387f30d7e.compute.dxil
060fa5c40fcf96c6e182d1faf2f86309e30d496d0a2b9a2bc4d99f86f90d0ba2  47c46db387f30d7e.compute.views
ab9179b7f9982c85e9b1a6d3de2e8b2d797c53ec701203514f029f28191b3c5f  4e816e1ef600ddcf.compute.dxil
8cfd2807ff00c3ec4d7e7eeac31ac2e2f60d720d7e126a84ea4381b4167d18dc  4e816e1ef600ddcf.compute.views
9d3276e02497ca7ceadc1fffac8e9552faf785367b94fdbe465e62a0f3b290dc  4e9b58cc637d9272.compute.dxil
f7c5dcd0c02c74228991b845990ebb91e0810d6f746957f48cb7292a2dc9da08  51ada146938b49a2.compute.dxil
dccf0ad09ae51baa5e15b6336ed72ff4a5e480ee2f0669b3011af419f1b98402  51ada146938b49a2.compute.views
84d93fff9fe35fcb6d40c24a5a6d64d419409893558f756f67dad91d63bbab9d  534b3645dd344ab2.compute.dxil
438a1cdb9f3964b50effc31dec12a5856c493d50bd919e023ae981f6eee15399  534b3645dd344ab2.compute.views
75031b21f5d03fb243218d467af4f40dd5c0825dd76ce45a764391e08fdaa180  559d9f0184e15fe3.compute.dxil
eb8231d2dc6b47f5878dba9e47ebdedfca2d9098c8f73d0d1f351effd825d790  559d9f0184e15fe3.compute.views
cf45aa5ce4682cc6d060b6293a07d569138f4712c827fe27b2059049eb9ec6fa  5f13c9550dc4ab39.compute.dxil
3369e75620ab7bc3534e6e47df2dc0c04177ef81795b969a182a17cd50ec2799  5f13c9550dc4ab39.compute.views
6fc0aaabcf05bd0b8e3e74ee529b12492f44dcab8792424dee293efee417f42d  645f920002a6a43f.compute.dxil
2212f5068355d78f487bd3cef85fa88228656504306e7a69de30b790b6693549  645f920002a6a43f.compute.views
8ddd646abcc51f4325b7ee40f073107ee50e2b06f516f06b5a4678fddb5575e9  64ea0f3428db6a24.pixel.cbvs
886354ce7a9072f6aa281dc03c99334c32a23cc732374d4322e60aac230ed6a9  64ea0f3428db6a24.pixel.dxil
451011a7b9f427f75c502b3d5555da2d98b5a01b2bd3e6ff3369a0fcb6ef16cf  64ea0f3428db6a24.pixel.srvs
5c44ece6e107c4cf8697b8a64a096f4404d9fb55f5c7c517983726ab9ac192d9  64ea0f3428db6a24.pixel.tsrvs
ac5ff877832befe1562088f9de5427227e5b731f93b2241282f9c582c45a38bf  6539386abadf88c7.pixel.cbvs
886354ce7a9072f6aa281dc03c99334c32a23cc732374d4322e60aac230ed6a9  6539386abadf88c7.pixel.dxil
451011a7b9f427f75c502b3d5555da2d98b5a01b2bd3e6ff3369a0fcb6ef16cf  6539386abadf88c7.pixel.srvs
e072437dc6ceda54c85e46bb9aa127dd4880e02a1d2693ecf2acd1694c25357a  6539386abadf88c7.pixel.tsrvs
e007530df7f85687e36cce8065166211d8efea5a204f1a3f6bbce31eb1322670  65de113e23fa4fdd.compute.cbvs
1a909982d8f043bf53346b844cabbdc68092825042e2e43704e75b09fea03514  65de113e23fa4fdd.compute.dxil
b0053ec008b8442247d86b8c70e8c109bc449665ad0398cba01d1cfb9ee43a82  65de113e23fa4fdd.compute.srvs
e1bf3eea202e1659ab6781643bbbfe8084080005828c88ddfa8694e69024cbd6  65de113e23fa4fdd.compute.tsrvs
3dd19fd57863609cd06ff21c027ed1966e338133817f7a8d344d0de0d8bf99b4  65de113e23fa4fdd.compute.tuavs
958bc67f03e364b1a5d515ffa7bdfd479bea5fc892408b91232affa483d2246e  67353810417f6c19.compute.dxil
27dcd10f4e35d36ec092de37afefe3401cea9740cd2c0c211a282273042a947b  6871d6e4b3ac9a10.compute.dxil
1512e093f2cb573c513293a6099d1cd91eb8b3d4be04f334d9a50e3a741ec4c2  693d1d787d4a22eb.compute.dxil
3110bc3c3d0a6b2a78599f0fd0a476da24417e9f7ddd08ca7890d584210d67e1  693d1d787d4a22eb.compute.views
d0305be8ead7c4813b31f897ba68a8594c5b0b6cc293130a592129c20d152b22  6d7fe7745ab9c6d8.compute.dxil
0becc4dda929ecae4474756eab4eb6f1490df9c5512cf67afcd3956db236ac05  6d7fe7745ab9c6d8.compute.views
b372126cc3a64f1147828893f41a2bb199b95621781df5f7965abb28e25b170f  6f225b641c5b0708.compute.dxil
91efa433d6c6d4f8dfdc64f6d43cd6a56503f08f5541b543999d259eb94216af  7c1419b5888b6d38.compute.dxil
c341207ffe65247deaa85313a78d1cf6e4488c2266a4f272d92c9baf75942cf5  7c649c422f6208e4.pixel.dxil
316901bfc41af1f46376129ba7c077922903208cc6bd74b8e6cffbb9c27fef1e  7ec122fc9eedf367.compute.dxil
b6b2ed92e901bf81a8a688cde2caa07ec55b37f09cdb3887fd0e33c59fbe30f7  7ec122fc9eedf367.compute.views
bf8db596bad34e7d66a06dec3bb7ea8ceacf98b88941ed5f2bb59271acce08dc  813783478ebb80e6.compute.dxil
a5b0a7ef1da45cde0399b4eaff2c654e2c3dd583b5571698abe014867b2d18fa  813783478ebb80e6.compute.views
28b3a972307fcbd4504158fcc49348081aae9f6594797a7d996897f04ac16434  881646f629ed5b13.compute.dxil
ff9e5c562d38e404780e46b3da5757695d3939524f32087eaba5875f23a824f7  881646f629ed5b13.compute.views
9ef1160a9353bcc4bd8361133ae15e136371944ea23b13082bc5b5077b540c1c  8e5d070d8d4793ea.compute.dxil
a81f22f176a967040b0cf3218035a6033b7d8bd52f5312cb840a65e0a6623426  8e5d070d8d4793ea.compute.views
368356df89d5449183fa812f507ec30c5ecdeb9ee305aa0830a459880db68cfb  926c46bab3b86bd6.compute.dxil
07aa70956a08631f1ce8e2aa4c8352ee5bfb309f9b818f29bbf1ac5cd010a481  940c2635dc1312f4.compute.cbvs
0f6a0db8f69d66f879959f75bd8ad55b5c9c1bd1f038ca0783a73bd05848e2be  940c2635dc1312f4.compute.dxil
4c37b06ab9fbcfd276dd1d231f4faf84997cb55a5f8384b83c6672dc1a092335  940c2635dc1312f4.compute.srvs
67fa050f4c5b80605847cb8bf75989ae891544a183954f973f3f8874d55bd1b6  940c2635dc1312f4.compute.tsrvs
feac2e1a39a8ffdb4d10c533a45143e5dd6925b659978bb669379ed3e47e564a  940c2635dc1312f4.compute.tuavs
2999bca67de6ef2db50442c2f537e9fb2683158b7cdfba14ba64479bb33b5fef  96ccb14ef981fd85.compute.dxil
25677f5d15a51a38a087ef2beb41d4466366f3b941ed3aa2156753c18452d154  96ccb14ef981fd85.compute.interface
c169b8c3c33f97d77cbe8df831bf2571ffb8859ad72f345a0f603f37ed197c7d  96ccb14ef981fd85.compute.views
ccc82dd424d382343186a16d0d402db886e93ebe1f836740213e3f0205ef2eea  9701445db7a7e2f9.compute.dxil
1e9a33983fcabb6cbd822feb4c5060d66d1cfa9cbf01db4bb8b84687cbd0cd42  9701445db7a7e2f9.compute.views
166cb21e80ab8c3f93b98cb38cd9a79f30abadb4066eafb0e6cfd97ae08f9ab7  9ac4b1d124bf5473.compute.dxil
dfe1e22d022d76d22a95529637510e5bbd9d40fa6d9e657c217ba37736560196  9ac4b1d124bf5473.compute.views
75fc0dcc67f7359b4157f0f79e91fc8b3a7e03ac52ee87949a9e9c577dbbd51a  9ad3577822ed8af2.compute.dxil
17d3659c4770899d12def69ca7b7795156439bacae4c65df6ff1a0669914f745  9ad3577822ed8af2.compute.views
b8f5f9bcf479824b1c1b5048e3c82e74fd054e95841475d6ecc51b676f0a406b  a10179ab7eda0dc3.compute.dxil
8647048d59fbbdf0c519fcb3353f4f972d3c0f666ed6fb7ae75fb5a809240204  a1b20bc47e3c9597.compute.dxil
60a0ae625445f43508fc832a5c00c06c16f7d4dc029f5a442962a9ff39aa54ae  a1b20bc47e3c9597.compute.views
27a395fe3ddcc7129e8ae51d14346f27636036ddba2c831e1a11e196d44423d5  a1bf269d5b19f025.compute.dxil
eac80916daf5f2e219aba86bd6ffd70c66c7a930180b407d244274b8c6a05214  a25ed0e3d4d521ba.compute.dxil
4b51a9d7bfc8907caee7bc855ac56f1ade488377563ee6314de3299a94bb8985  a41f0b553a07e79d.compute.dxil
1ef7a318a7708b89dacd840f5daefd0b86b8079c3025b8ac75e6325ca52025db  a41f0b553a07e79d.compute.views
dd4af32fb33991269b9993c64756512b3f42353824ce5cfae7189b4540c1103b  a6a6702e5c2a8ba9.mesh.dxil
6520f4a5c504b6f3b247033425c3c2ce4271e1b82f01d1d21d482aa622db0dcd  a6a6702e5c2a8ba9.mesh.srvs
0659259c18242616cea5c0602bd6766b699f5deea3e144a9898249b823494982  a6a6702e5c2a8ba9.mesh.tsrvs
889892c62b63cef3873727a6ddc78581ed1fdde7dcad37f84b4afea2a4d6d6af  a74a0746279f960d.compute.dxil
36d34a66e2a89bb7e188a36582918c12d393a00448f8aa86ef84fe0153457b9e  a74a0746279f960d.compute.views
6b3f6fa9dfc887f741f67ed20c82da71b95457631602878171e8424922f4fedd  a96bb7e19625fc8d.compute.dxil
953d7d99daf34c87389230aff6d16bb19965c5714440f69f70d828fe566f4b9c  a96bb7e19625fc8d.compute.views
769bc03d75280783a3c8a5cde4a61a634ccdd69bf7ed2337ad6c5f8846f72923  aeb93e0888250bd3.compute.dxil
36d34a66e2a89bb7e188a36582918c12d393a00448f8aa86ef84fe0153457b9e  aeb93e0888250bd3.compute.views
34078f891e71de6af9eb1f7728aa03e5c948b757ce87f5cdd16801e6ac79444f  afeea48bbb9913ad.compute.dxil
1d8b63b9c006caec74bd5a99d07b43d3afa4855beeaf0887e136664b25fd22a7  afeea48bbb9913ad.compute.views
c34804d3a396bd14490a36b88bad173a014b5f512a4c7ea437a6baa852815e0a  b0f711280e298008.compute.dxil
cf1cfaa12817a72745b6da9133ce4c9983caee0b6b2287b8aa0ac7ced54411dc  b0f711280e298008.compute.views
0aa7f0d41606b890fbffff0aab3ec777b89dc6228468d9c2601b32fa1553a8e3  b1317a69b11072be.compute.dxil
c037f432833e5b56213caa3a5fa0e89e3aeee68d1915068bac708c524b473137  b1e1f8b58b12a8bb.compute.dxil
59f7c3690e7f50a83e608c39038f4410b8fba6a11ae1dc55f973a86b1d4f22c9  b1e1f8b58b12a8bb.compute.views
d9fa22339f016884db03e208428c8a69d8df2215fe1c9bb3308c48b95857fcb4  b1eb5db361c10621.compute.dxil
7563c4f2a19f11f2a7cd3ff70619a2a865a43bc274cedb70fcf4378982d7f535  b58eb3ca6ee46427.compute.dxil
a68d650b56dc0c9e07602d5956bf2a01d938e40254231dc3771727634b3d08e0  b58eb3ca6ee46427.compute.views
36ed2cab0336d5dae48541db7d90a32e702604edf9f05a8dd1f6fd2f5d836b6a  b8f3f7979d6bbc50.compute.dxil
58850d35d2d38b9f68b32cb3b11980fe99ef53e8dc4c7febd587661ae5c2232d  b96880482a17f632.compute.dxil
cb9696c6a4683016dda166f310db8d77f9bd485ee01c882a39ebc3e8cd67eadd  be1e7049f0bd75d0.compute.dxil
220e6d1292fb91d352972a030aaab3fe1aa947aecf88a556de88013bb402695d  be1e7049f0bd75d0.compute.views
6aaace7673dacdec4aa50cd86b1765f7e0261ea53177ffc7e10ed6dcc969c5c5  be59cd593738e557.compute.dxil
aabaf83916b7ba0df5302f9275d0a4ae4f0c11de99ce6a3dd3c24cdb7f6da018  be59cd593738e557.compute.views
7601c379076af0e8f3ef759670edaa2f37ff571c27fde942f8bb965bae3d3ec7  c07823591d4c66c0.compute.dxil
5769812c79dfe6013b068bf9ce721003e9d3082a7cebb731a7c766b1d0f1ff35  c2d3fdeffa839418.compute.dxil
bc9cba98501220aab033617aa1a82d34df6e7c3ce62891c2a106b956b5d9df4d  c2d3fdeffa839418.compute.views
1294af1fc5f21c6b7b3a36aa3f425ce86584d916d1f83138b42573c843471200  c3f65a5eb6b8cbb3.pixel.dxil
c959db46c446f14f83a03d91d656e1ada5c8a81877928b8eb404bde13964bd95  c4183d3cbee28e8e.compute.dxil
cb9696c6a4683016dda166f310db8d77f9bd485ee01c882a39ebc3e8cd67eadd  c44697c4f620d86e.compute.dxil
220e6d1292fb91d352972a030aaab3fe1aa947aecf88a556de88013bb402695d  c44697c4f620d86e.compute.views
b7b10ce45f054ac86f7d5e4c524d55e67a01d48d0c2b350028c74867930dc70e  ca91c1392fd098a4.compute.dxil
0d558d0d5b03276d37ebd62d074564f12b80b01acd57715ddf09d2fe5338f30e  ca91c1392fd098a4.compute.views
a074329d53e698900aaeb9b091c2ca631d4fb9c96c5eea217f92052b8964839a  caf96a3229145fa6.compute.dxil
157563441e3f0547aeafd7fcfd46d77bf24ecff93b8ea67d0564b701447a2f20  caf96a3229145fa6.compute.views
b196ea9da16d79f8669f2d38a8e82a7369ba243d256c89c695481e771c6cc09a  d3c330847c597f3c.compute.dxil
cde38afb8b66967100e33c7690ac81ea0422b4ffe8cab28aeb4a10a66897032f  d4f7cbbbf181e452.pixel.dxil
04b49cb90ad78491be59d04952abc188f7d3899f99829cb695341975ce7f9d73  d50c03da6d935d87.compute.dxil
7ef577d66712aa1179396624ad5dc4103d117ee22e2a63710f37737e358b7f80  d50c03da6d935d87.compute.views
b7b10ce45f054ac86f7d5e4c524d55e67a01d48d0c2b350028c74867930dc70e  d5f6125b52723fc9.compute.dxil
15ce69f9b71202d83b3048b7bf6308ec8a2c4098858804a56935cf54859769bd  d5f6125b52723fc9.compute.views
52f924e575a9c07d64eca5cab66ee4a07c3cdfc62a974258465fa3fff1c154d0  d72397c79be4bd1a.compute.dxil
8ddd646abcc51f4325b7ee40f073107ee50e2b06f516f06b5a4678fddb5575e9  d9fcb8a4425fc59b.pixel.cbvs
83782f3f05b9e40909b56a11400b5154b635c56e73be5b74476bf5ea94120608  d9fcb8a4425fc59b.pixel.dxil
bd4f7ae391be14d5bb610510e7b7d5010c26ed5314bd9b102cb6f055ba7448b9  d9fcb8a4425fc59b.pixel.srvs
49031fb3ab7dcac15672a4415d1296735cd19e03e4227bea6ade454d39f63b64  d9fcb8a4425fc59b.pixel.tsrvs
e70d0d45452ee829a8895fb7fc68aeec432cf9a0bab381408132e4d2120a6aa0  dbdbf36298727135.compute.dxil
9b8f516fc98e901b055893712d5806bb4ab8550315e24a0f9098a0d2d1d12dc5  dbdbf36298727135.compute.interface
ec1d216bf4128d1c3d74126bf2194cdcfc591cb677ce8b28e6051b5af8a4f8c4  dbdbf36298727135.compute.views
838a6c058d8d4bdf1c76d18ed6effc4d4cec733a44e8144a3360b0efb09ba182  df4b2c7798c14c90.mesh.dxil
4f3e5fff696e1c94edb878b80305d9b84ffc683aeefa26401327cb4d197c2357  df4b2c7798c14c90.mesh.tsrvs
b2ef31a9f01a0d4f6145d119919a80e33bb303b0b4673832b047652577e9ab6a  e4a9f58e3acfcf7b.compute.dxil
7f318032e5f6a62eb156563074d8ed66bcf99a68d4fed2962250dae683037124  e4a9f58e3acfcf7b.compute.interface
f21bb37e3d7eda0e7c734a3f67a81ef08e78b9533b40a164d95fb02ba11eab97  e8c962358d862e3f.compute.dxil
f0813cdae4d06a4f837e9302ca1738f4205843138f75688ca9f74b510d03ffe2  e8c962358d862e3f.compute.views
5a201898bf3d7eb68e2be76c56797e6fab17ed4376b09de23faef0e2085fee8e  e9c39e7efe3c508d.compute.dxil
0dc50cd9ebd53cbf1627df3f7c4b3ae62f90e3dda065b1fcf6a8b41129787bd3  e9c39e7efe3c508d.compute.views
28e2d8de7f754012c678d2fb01d4f98197f3b2a2f2e17742bb7fdf10d6e709ca  eae3498e6553afa8.compute.dxil
9a06085f1f4e6d55e6c842eb594b0e81b4fed132f7b750e991399568f7235f94  ecbdc68c0c21db6f.compute.dxil
ea97f235f62c45c0e6a9ff8f7d77b4ecafce891c9738b44e35cc0bd3ae95a008  f0c91b4d2578f5bf.compute.cbvs
94efab82a9d3905592a1983482f3b7a313f3dacadf201c9d3a3aae9feb7947a8  f0c91b4d2578f5bf.compute.dxil
96e9a094a8b6502b3fb389b4111a873eb9cac8d2c67b4ee31ba6169aa9ad7d03  f0c91b4d2578f5bf.compute.srvs
25c26b541adf19c3eb0d890fea6ea1468dcd9dcfd05ae94db208d44670c3ab00  f0c91b4d2578f5bf.compute.tsrvs
f17cb8e57c176cce1bea2ec88f95bd281ed8ef18a5480f1c4db6fb2c86e98b3d  f0c91b4d2578f5bf.compute.tuavs
46d0d996492f6c9c29402888641a500eca565bddb58d9a2b50ec536b685148f4  f22a76fcb967ee59.compute.dxil
b7684cbc57897c4dffa4fa9a78878ab217da8b1f41a36294adc7383915543d7b  f22a76fcb967ee59.compute.views
c855f6afe093ed3f5d86126af72669027e672f0624c27cfcc92e3ba13f0b7f83  f607780aa8e502d0.compute.dxil
c7c66b35da4ad9482a3305119455e7685d0898106e492358a4663dd1267f721a  f607780aa8e502d0.compute.views
53a4d46ab8162aff49fe1757f93365a8859cccaf1d0c42d1a2aa3f9af6306757  f656e96a62bb116b.compute.dxil
ac53950bf1fa8f2f7808de8923e794b0f57d9afee22e78c75c59e91b81a1877b  f656e96a62bb116b.compute.views
463a908c4d4b0e6a6eea9ba3d712b6b8d1ee53a08922b0a215e6f5b6a7b5d9dc  f76abe011ea678b3.compute.dxil
3b1b5dba8ec8e207e232ce3952a748acda5c7d0e7e38d4145772cddc14749fbc  f76abe011ea678b3.compute.views
b91c06568d38413fd99b1d9025ab2bd1739b12209dd3f0dbcf6790f069a1831c  fb515ca95d694c18.compute.dxil
bd80b02ebb430507d2e48411f2ffac5aadf8275dbed9c41a9017690730448902  fb515ca95d694c18.compute.views
1914ef6705b9d8b27fad0b847a3f391d06c516503132a71cd6fefda84b08c2ca  fd08d25a8c755b78.mesh.dxil
2e263a87d5f1861fb71eab30a141719830e6a4fe291962e6e8565a7dfdaa7516  fd08d25a8c755b78.mesh.tsrvs
dbd7a9f404ecb1ca6c2857d926247a71a31b69d66ab47970a058b043065dc203  ffd9788ba9fec033.compute.dxil
b062bcbae0784633e844c091168ccc1a0abd39a49ced1e243ce3b8761eae179e  ffd9788ba9fec033.compute.views
4059608e0315fce87fa5ff88383e6fa858a3173a0ea9342b9287fdedf8cfac43  nvidia-od/191ecaed66eea3b1.compute.dxil
";
