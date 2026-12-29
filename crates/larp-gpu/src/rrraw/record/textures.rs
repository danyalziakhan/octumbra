//! Saves which streamed textures are on the card and their levels up to 1024x1024, to find the texture of a surface
//! and test it offline. `textures.txt` has a line for each texture, `textures.bin` the rows without padding.
//! Runs on the recorder's thread, with copies on lists of its own.
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;

use windows::Win32::Graphics::Direct3D12::*;

use super::super::hit;
use crate::host::Host;
use crate::mips::Shown;

/// For the bytes of all levels together.
const MOST: u64 = 300 << 20;
/// Everything up to one side is saved before the larger levels.
const SIDES: [u32; 3] = [256, 512, 1024];
/// Copied at once.
const BATCH: u64 = 16 << 20;
const PLACED: u64 = D3D12_TEXTURE_DATA_PLACEMENT_ALIGNMENT as u64;

/// One level of one texture, `bytes` long without padding.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Level {
    texture: usize,
    /// The level of the host texture.
    level: u32,
    side: u32,
    bytes: u64,
}

/// The levels to save, small ones of all textures first, and how many do not fit into `most` bytes.
fn choose(levels: &[Level], most: u64) -> (Vec<Level>, usize) {
    let (mut chosen, mut left, mut cut) = (Vec::new(), most, 0);
    let mut smallest = 0;
    for largest in SIDES {
        for level in levels.iter().filter(|level| level.side > smallest && level.side <= largest) {
            if level.bytes <= left {
                left -= level.bytes;
                chosen.push(*level);
            } else {
                cut += 1;
            }
        }
        smallest = largest;
    }
    (chosen, cut)
}

/// Where a level lies in the buffer that the card fills.
struct Placed {
    footprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    rows: usize,
    row: usize,
    /// With the padding of its rows.
    bytes: u64,
}

fn place(device: &ID3D12Device, desc: &D3D12_RESOURCE_DESC, level: u32, at: u64) -> Option<Placed> {
    let (mut footprint, mut rows, mut row, mut bytes) = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 0, 0, 0);
    // SAFETY: outputs for one subresource of a live texture's description.
    unsafe {
        device.GetCopyableFootprints(desc, level, 1, at, Some(&mut footprint), Some(&mut rows), Some(&mut row), Some(&mut bytes));
    }
    (bytes != 0 && bytes != u64::MAX).then_some(Placed { footprint, rows: rows as usize, row: row as usize, bytes })
}

/// Appends the rows of `placed` from the card's buffer, without their padding.
fn pack(card: &[u8], placed: &Placed, into: &mut Vec<u8>) {
    let start = placed.footprint.Offset as usize;
    for row in 0..placed.rows {
        let at = start + row * placed.footprint.Footprint.RowPitch as usize;
        into.extend_from_slice(&card[at..at + placed.row]);
    }
}

/// Why the levels of a texture cannot be copied.
fn unreadable(texture: &Shown) -> Option<&'static str> {
    let desc = texture.hosted.desc();
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.DepthOrArraySize != 1 {
        Some("no plain 2D texture")
    } else if texture.object {
        Some("in use as an object")
    } else if texture.hosted.made().is_none() || !texture.hosted.settled() {
        Some("still loading")
    } else {
        None
    }
}

fn copy(list: &ID3D12GraphicsCommandList, into: &ID3D12Resource, from: &[(&Shown, u32, Placed)]) {
    let resting = |texture: &Shown| texture.hosted.rest();
    let mut seen = HashSet::new();
    let moved: Vec<(&ID3D12Resource, D3D12_RESOURCE_STATES)> = from
        .iter()
        .filter(|(texture, ..)| !resting(texture).contains(D3D12_RESOURCE_STATE_COPY_SOURCE))
        .filter(|(texture, ..)| seen.insert(std::sync::Arc::as_ptr(&texture.hosted)))
        .filter_map(|(texture, ..)| Some((texture.hosted.made()?, resting(texture))))
        .collect();
    let barriers = |back: bool| -> Vec<_> {
        moved.iter().map(|&(texture, rest)| {
            let reads = rest | D3D12_RESOURCE_STATE_COPY_SOURCE;
            let (before, after) = if back { (reads, rest) } else { (rest, reads) };
            crate::host::transition(texture, before, after)
        }).collect()
    };
    let there = barriers(false);
    if !there.is_empty() {
        // SAFETY: live textures in their resting state.
        unsafe { list.ResourceBarrier(&there) };
    }
    for (texture, level, placed) in from {
        let Some(texture) = texture.hosted.made() else { continue };
        // SAFETY: borrowed interfaces that live through the call. The footprint lies inside the buffer.
        unsafe {
            let borrowed = |resource: &ID3D12Resource| std::mem::transmute_copy(resource);
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: borrowed(into),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: placed.footprint },
            };
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: borrowed(texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: *level },
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
        }
    }
    let back = barriers(true);
    if !back.is_empty() {
        // SAFETY: as above.
        unsafe { list.ResourceBarrier(&back) };
    }
}

fn read(buffer: &ID3D12Resource, bytes: u64) -> Option<Vec<u8>> {
    let mut mapped = std::ptr::null_mut();
    let range = D3D12_RANGE { Begin: 0, End: bytes as usize };
    // SAFETY: a readback buffer of at least that size, which the card is done with.
    unsafe {
        buffer.Map(0, Some(&range), Some(&mut mapped)).ok()?;
        let read = std::slice::from_raw_parts(mapped.cast::<u8>(), bytes as usize).to_vec();
        buffer.Unmap(0, Some(&D3D12_RANGE::default()));
        Some(read)
    }
}

/// Writes the levels in batches and returns those that arrived, with their place in the file.
fn write_levels(
    host: &Host,
    textures: &[Shown],
    levels: &[Level],
    file: &mut impl std::io::Write,
) -> Result<Vec<(Level, u64)>, String> {
    let buffer = hit::make_buffer(
        &host.device, BATCH, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST,
    )?;
    let (mut saved, mut end, mut next) = (Vec::with_capacity(levels.len()), 0u64, 0);
    while next < levels.len() {
        let (first, mut used, mut batch) = (next, 0u64, Vec::new());
        while let Some(level) = levels.get(next) {
            let texture = &textures[level.texture];
            let at = used.next_multiple_of(PLACED);
            let Some(placed) = place(&host.device, texture.hosted.desc(), level.level, at).filter(|p| at + p.bytes <= BATCH)
            else { break };
            used = at + placed.bytes;
            batch.push((texture, level.level, placed));
            next += 1;
        }
        if batch.is_empty() {
            return Err("a level is too large".into());
        }
        // Owned, as a card that does not finish keeps them for good.
        let held = (buffer.clone(), batch.iter().map(|(texture, ..)| texture.hosted.clone()).collect::<Vec<_>>());
        host.run_alone(held, |list, (into, _)| copy(list, into, &batch)).ok_or("the card did not finish")?;
        let card = read(&buffer, used).ok_or("the copies could not be read")?;
        let mut packed = Vec::with_capacity(card.len());
        for ((.., placed), level) in batch.iter().zip(&levels[first..next]) {
            saved.push((*level, end + packed.len() as u64));
            pack(&card, placed, &mut packed);
        }
        file.write_all(&packed).map_err(|error| error.to_string())?;
        end += packed.len() as u64;
    }
    file.flush().map_err(|error| error.to_string())?;
    Ok(saved)
}

fn table(textures: &[Shown], saved: &[(Level, u64)]) -> String {
    let mut lines: Vec<String> = textures.iter().map(|t| {
        let (path, index) = t.content.map_or(("-".into(), "-".into()), |c| (format!("{:08x}", c.path), c.index.to_string()));
        let desc = t.hosted.desc();
        format!(
            "handle={:x} texinfo={:x} path={path} index={index} kind={} size={}x{} levels={} first={} asked={} \
             host={}x{} host_levels={} format={} why={}",
            t.handle, t.texinfo, if t.loaded { "loaded" } else { "streamed" }, t.size[0], t.size[1], t.levels, t.first,
            t.asked, desc.Width, desc.Height, desc.MipLevels, desc.Format.0,
            unreadable(t).unwrap_or("-").replace(' ', "_"),
        )
    }).collect();
    // The title's level, its place in the file and its bytes.
    for (level, at) in saved {
        let texture = &textures[level.texture];
        let _ = write!(lines[level.texture], " level{}={at}:{}", texture.base + level.level, level.bytes);
    }
    lines.join("\n") + "\n"
}

/// All levels of the textures up to the largest side.
fn levels(host: &Host, textures: &[Shown]) -> Vec<Level> {
    let mut seen = HashSet::new();
    let mut levels = Vec::new();
    for (texture, shown) in textures.iter().enumerate() {
        // Two handles may show the same one.
        if unreadable(shown).is_some() || !seen.insert(std::sync::Arc::as_ptr(&shown.hosted)) {
            continue;
        }
        let desc = shown.hosted.desc();
        for level in shown.first - shown.base..u32::from(desc.MipLevels) {
            let side = (desc.Width as u32).max(desc.Height).checked_shr(level).unwrap_or(0).max(1);
            if side <= SIDES[SIDES.len() - 1] && let Some(placed) = place(&host.device, desc, level, 0) {
                levels.push(Level { texture, level, side, bytes: (placed.rows * placed.row) as u64 });
            }
        }
    }
    levels
}

/// Saves them into `folder` and says in words what came of it.
pub(super) fn save(folder: &Path) -> String {
    let Some(host) = crate::host::host() else { return String::new() };
    let mut textures = crate::mips::shown();
    // The nearest have all their levels. They go first where room is short.
    textures.sort_by_key(|t| (t.first, std::cmp::Reverse(t.size)));
    let (chosen, cut) = choose(&levels(host, &textures), MOST);
    let saved = std::fs::File::create(folder.join("textures.bin"))
        .map_err(|error| error.to_string())
        .and_then(|file| write_levels(host, &textures, &chosen, &mut std::io::BufWriter::new(file)))
        .and_then(|saved| {
            std::fs::write(folder.join("textures.txt"), table(&textures, &saved)).map_err(|error| error.to_string())?;
            Ok(saved)
        });
    match saved {
        Ok(saved) => {
            let megabytes = saved.iter().map(|(level, _)| level.bytes).sum::<u64>() >> 20;
            tracing::info!(textures = textures.len(), levels = saved.len(), cut, megabytes, "raw reflection recorder: textures saved");
            let limit = if cut > 0 { format!(" The limit left out {cut} levels.") } else { String::new() };
            format!(" {} textures, {megabytes} MB.{limit}", textures.len())
        }
        Err(why) => {
            tracing::warn!(why, "raw reflection recorder: the textures were not saved");
            format!(" No textures: {why}.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(texture: usize, level: u32, side: u32, bytes: u64) -> Level {
        Level { texture, level, side, bytes }
    }

    #[test]
    fn small_levels_of_every_texture_come_before_large_ones() {
        let near = [level(0, 0, 2048, 64), level(0, 1, 512, 16), level(0, 2, 256, 4)];
        let far = [level(1, 0, 256, 4), level(1, 1, 128, 1)];
        let all = [near, [far[0], far[1], level(2, 0, 512, 16)]].concat();
        assert_eq!(choose(&all, 1000), (vec![near[2], far[0], far[1], near[1], all[5]], 0));
        assert_eq!(choose(&all, 9), (vec![near[2], far[0], far[1]], 2));
        // One that does not fit leaves its room to the next.
        assert_eq!(choose(&all, 5), (vec![near[2], far[1]], 3));
    }

    #[test]
    fn the_chosen_levels_never_pass_the_limit() {
        let all: Vec<Level> = (0..4000).map(|i| level(i, 0, 1 << (i % 11), 1 + (i as u64 * 7919) % 350_000)).collect();
        let (chosen, cut) = choose(&all, MOST);
        assert!(chosen.iter().map(|l| l.bytes).sum::<u64>() <= MOST);
        assert!(cut > 0);
        assert_eq!(chosen.len() + cut, all.iter().filter(|l| l.side <= 1024).count());
    }

    #[test]
    fn rows_are_packed_without_their_padding() {
        let card: Vec<u8> = (0..=255).cycle().take(2048).collect();
        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT { Offset: 512, ..Default::default() };
        footprint.Footprint.RowPitch = 256;
        let mut packed = vec![9];
        pack(&card, &Placed { footprint, rows: 3, row: 5, bytes: 517 }, &mut packed);
        assert_eq!(packed, [&[9][..], &[0, 1, 2, 3, 4].repeat(3)].concat());
    }

    #[test]
    fn the_table_names_a_texture_and_where_its_levels_lie() {
        let shown = Shown {
            handle: 0x4000_0000_0100_0002, texinfo: 0xabc0, content: Some(crate::mips::Content { path: 0xbeef, index: 7 }),
            loaded: false, object: false, size: [1024, 512], levels: 11, first: 2, asked: 1, base: 1,
            hosted: crate::texevents::Hosted::for_compaction_test(0),
        };
        let saved = [(level(0, 1, 256, 32768), 0), (level(0, 2, 128, 8192), 32768)];
        assert_eq!(
            table(&[shown], &saved),
            "handle=4000000001000002 texinfo=abc0 path=0000beef index=7 kind=streamed size=1024x512 levels=11 first=2 \
             asked=1 host=0x0 host_levels=0 format=0 why=no_plain_2D_texture level2=0:32768 level3=32768:8192\n"
        );
    }

    #[test]
    #[ignore = "requires D3D12"]
    fn copied_levels_are_the_textures() {
        let host = crate::host::host().unwrap();
        let mut fixture = crate::rrraw::energy::tests::Fixture::on_device(host.device.clone());
        let size = [37u32, 11];
        let pixels: Vec<u8> = (0..size[0] * size[1] * 4).map(|i| (i * 7 + 3) as u8).collect();
        let format = windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM;
        let texture = fixture.texture(size, format, 4, &pixels, crate::rrraw::energy::GUIDES_READ, false);
        fixture.run();
        // SAFETY: a live texture.
        let placed = place(&host.device, &unsafe { texture.GetDesc() }, 0, 512).unwrap();
        let buffer = hit::make_buffer(
            &host.device, BATCH, D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST,
        ).unwrap();
        let shown = Shown {
            handle: 0, texinfo: 0, content: None, loaded: false, object: false, size, levels: 1, first: 0, asked: 0, base: 0,
            hosted: crate::texevents::Hosted::for_compaction_test(0).moved(texture, 0),
        };
        let bytes = 512 + placed.bytes;
        let batch = [(&shown, 0, placed)];
        host.run_alone(buffer.clone(), |list, into| copy(list, into, &batch)).unwrap();
        let mut packed = Vec::new();
        pack(&read(&buffer, bytes).unwrap(), &batch[0].2, &mut packed);
        assert_eq!(packed, pixels);
    }
}
