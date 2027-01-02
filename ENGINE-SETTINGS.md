# Engine settings

Reference for the graphics fields in the game's settings block: what reads them, what each level sets, which ones are dead, and what the consoles use. It is meant for developers who work with the same program.

Everything here holds for `game_scarlett_master.exe` of the Xbox Series version 1.0.2.1 only. Addresses are relative to the start of the image, so add `0x140000000` for the preferred base. Offsets are from the start of the settings block.

## Contents

- [Evidence](#evidence)
- [The settings block](#the-settings-block)
- [All offered fields](#all-offered-fields)
- [Dead fields](#dead-fields)
- [Equal levels](#equal-levels)
- [Levels out of order](#levels-out-of-order)
- [Console presets](#console-presets)
- [What the levels set](#what-the-levels-set)

## Evidence

| Term | Meaning |
| --- | --- |
| **Code** | The value was followed from the block to the instruction that uses it. |
| **Run** | The game's own function was executed on its own with different levels and the results were compared. |
| **Seen** | The value or its effect was read from the running game or its log. |
| **Open** | Not shown. |

A read is not a use. Several fields are read, clamped, stored or put on a list, and nothing acts on the result. So a first reader proves nothing until its output has been followed as well. The same goes for a name in the preset file.

"No reader found" comes from static analysis. It follows pointers to the block through registers, calls and block copies. Pointers that pass through memory can escape it. As a control, the same analysis finds readers for the fields known to work.

None of this shows how visible a difference is.

## The settings block

The block has `0x6F8` bytes. The system part starts at `0x450`, its graphics part at `0x460`, the advanced graphics part at `0x4E0` and the video part at `0x628`. Levels are stored as 32-bit integers: Low 0, Medium 1, High 2, Ultra 3.

| Address | What it is |
| --- | --- |
| `0xAAD3CE0` | Pointer to an object that holds the settings manager at `+0x8`. The current block is at `+0x848` in the manager |
| `0x504C1B0` | Getter used by most readers. Returns the system part, so subtract `0x450` from the offsets here |
| `0x1D70C40` | Makes a block the current one. The only writer of it |
| `0x22434A0` | Applies a block: hands the fields out to the systems that keep their own copy |
| `0x22448C0` | Compares two blocks and decides whether a change needs a frame reset |
| `0x5B37870` | Writes the built-in values at the start |
| `0x1D704F0` | Applies the entry of the preset file for the console |

There are three ways for a change to arrive:

- **Live:** the field is not in the comparison at `0x22448C0`, so the block changes at once. A reader that only runs while the renderer is made still misses it.
- **Reset:** the field is in the comparison. The manager keeps the change apart until the render thread makes its targets, pools and passes again.
- **Start:** Octumbra holds the change back until the next start. It does so where the value is read only while the renderer is made and the field is missing from the comparison, or where a live change caused a fault.

## All offered fields

"Offered" are the values in Octumbra, and "Change" is how Octumbra applies one. "First readers" are where the analysis first saw the field read. They are starting points and not proof of an effect.

| Field | Offset | Type | Offered | Change | First readers |
| --- | --- | --- | --- | --- | --- |
| `directional_shadow_quality` | `0x4A0` | I32 | Low, Medium, High, Ultra | Reset | `0xCC38BC`, `0xCC39D4`, `0xCC3CFE` and 3 more |
| `global_illumination_quality` | `0x4A8` | I32 | Low, Medium, High, Ultra | Reset | `0x1EE7BF2`, `0x1EEAA38`, `0x57097C9` |
| `lighting_quality` | `0x4B4` | I32 | Low, Medium | Live | `0xFF1566` |
| `local_shadow_quality` | `0x4B8` | I32 | Low, Medium, High, Ultra | Reset | `0x229C8D`, `0xCC1A8C`, `0xCC1EEC` and 2 more |
| `mirror_quality` | `0x4BC` | I32 | Low, Medium, High, Ultra | Reset | `0x1949E9`, `0x7B4CBD`, `0x25EF729` and 1 more |
| `particle_quality` | `0x4C0` | I32 | Low, Medium, High, Ultra | Live | `0x1D70B23`, `0x224361F`, `0x2243785` and 3 more |
| `reflection_quality` | `0x4C4` | I32 | Low, Medium | Start | `0x2243602`, `0x5702764` |
| `subsurface_scatter_quality` | `0x4C8` | I32 | Low, High | Reset | `0x570536F` |
| `tessellation` | `0x4D0` | I32 | Low, Medium, High, Ultra | Live | `0x2243738` |
| `alpha_transmission` | `0x4F4` | I32 | Low, Medium | Live | `0x224372D` |
| `bvh_quality` | `0x4F8` | I32 | Low, Medium, High, Ultra | Live | `0x2243751`, `0x56F6CCE` |
| `damage_models_enabled` | `0x4FC` | Bool | Off, On | Live | `0x224362D` |
| `decal_quality` | `0x500` | I32 | Low, High | Live | `0x2243639` |
| `decoration_resolution_shift` | `0x504` | I32 | 0, 1, 2, 3 | Reset | `0x1DBDDCE` |
| `deepsurface_quality` | `0x508` | I32 | Low, Medium, High, Ultra | Reset | `0x15EA2D1`, `0x224373E`, `0x57DB5EF` |
| `directional_screen_space_shadow_quality` | `0x50C` | F32 | 0, 1 | Live | `0x15EB1C7`, `0x5AD0A66` |
| `hair_gpu_memory_budget` | `0x51C` | I32 | Low, Medium, High, Ultra | Start | `0x5701E12` |
| `hair_simulation_quality` | `0x520` | I32 | Low, Medium, High, Ultra | Live | `0x224376A` |
| `lod_scale` | `0x524` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224360A` |
| `tex_lod_scale_global` | `0x528` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224368C` |
| `tex_lod_scale_mat_high` | `0x52C` | F32 | 0.0625, 0.125, 0.1875, 0.25, 0.375, 0.5, 1 | Live | `0x224368C` |
| `tex_lod_scale_mat_med` | `0x530` | F32 | 0.125, 0.25, 0.375, 0.5, 0.75, 1, 2 | Live | `0x224368C` |
| `tex_lod_scale_mat_low` | `0x534` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224368C` |
| `tex_lod_scale_buildings` | `0x538` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224368C` |
| `tex_lod_scale_objects` | `0x53C` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224366C` |
| `tex_lod_scale_hd` | `0x540` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224366C`, `0x224368C` |
| `tex_lod_scale_orphan_hd` | `0x544` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2, 4 | Live | `0x224367E` |
| `tex_lod_scale_lod` | `0x548` | F32 | 0.5, 1, 1.5, 2, 3, 4, 8 | Live | `0x224366C` |
| `tex_lod_scale_slod1` | `0x54C` | F32 | 1, 2, 3, 4, 6, 8, 16 | Live | `0x2243676` |
| `tex_lod_scale_slod2` | `0x550` | F32 | 2, 4, 6, 8, 12, 16, 32 | Live | `0x224369E` |
| `tex_lod_scale_slod3` | `0x554` | F32 | 4, 8, 12, 16, 24, 32, 64 | Live | `0x2243676`, `0x224369E` |
| `tex_lod_scale_slod4` | `0x558` | F32 | 8, 16, 24, 32, 48, 64, 128 | Live | `0x2243676`, `0x224369E` |
| `small_cull_threshold` | `0x55C` | F32 | 0, 0.5, 1, 2, 4 | Live | `0x2243651` |
| `max_tex_upgrades_per_frame` | `0x560` | I32 | 1, 2, 5, 10, 20, 40 | Live | `0x2243645` |
| `texture_streaming_quality` | `0x564` | I32 | Low, Medium, High, Ultra | Live | `0x2243661` |
| `lens_flares_screen_res_div_exponent` | `0x568` | I32 | 0, 1, 2, 3, 4 | Live | `0x5BCA780` |
| `motion_blur_limit` | `0x570` | F32 | 4, 8, 12, 16, 24, 32 | Live | See below |
| `motion_blur_scale` | `0x574` | F32 | 0.25, 0.5, 0.75, 1, 1.5, 2 | Live | See below |
| `ped_prop_max_texture_quality` | `0x580` | I32 | Low, Medium, High, Ultra | Live | `0x5CCBF29` |
| `rt_directional_shadows` | `0x588` | I32 | Low, Medium | Start | `0xCC38BF`, `0xCC39CE`, `0xCC3D01` and 3 more |
| `rt_local_shadows` | `0x58C` | I32 | Low, Medium | Start | `0xCC1EE5`, `0x1EDC9BE`, `0x3281D5F` and 1 more |
| `rt_lod_light_shadows` | `0x590` | Bool | Off, On | Live | `0x5D42B1B` |
| `rt_dynamic_shadows` | `0x591` | Bool | Off, On | Live | `0x5B28119` |
| `shadow_alpha_shadow_quality` | `0x59C` | I32 | Low, Medium, High | Start | `0xCC3B90` |
| `shadow_alpha_tinted_shadows` | `0x5A0` | Bool | Off, On | Live | `0xCC3B10`, `0x5AD0A73` |
| `shadow_grass_shadows` | `0x5A4` | I32 | Low, Medium | Live | `0x22436F4` |
| `shadow_particle_shadows` | `0x5A9` | Bool | Off, On | Live | `0xCC3B1F`, `0x5AD0A87` |
| `shadow_soft_shadows` | `0x5AC` | I32 | Low, Medium, High, Ultra | Reset | `0x5AD0B19` |
| `tree_quality` | `0x5C8` | I32 | Low, Medium, High, Ultra | Live | `0x22436FF`, `0x2243715` |
| `tree_tessellation_enabled` | `0x5CC` | Bool | Off, On | Live | `0x22436E9` |
| `imposter_quality` | `0x5D0` | I32 | Low, High, Ultra | Live | `0x224370A` |
| `vehicle_lod_bias` | `0x5D4` | F32 | -1, -0.5, 0, 0.5, 1 | Live | `0x2243720` |
| `vehicle_hd_count` | `0x5DC` | I32 | 0, 1, 2, 3, 4, 6, 8 | Live | `0x1A66060` |
| `volumetrics_lighting_quality` | `0x5E0` | I32 | Low, Medium, High, Ultra | Reset | `0x1EED965`, `0x22436D5` |
| `volumetrics_raymarch_resolution_unclamped` | `0x5E8` | Bool | Off, On | Start | `0x1EED98A` |
| `water_simulation_quality` | `0x604` | I32 | Low, Medium, High, Ultra | Reset | `0x5B830EC` |
| `water_surface_wave_sim_quality` | `0x608` | I32 | Low, Medium, High, Ultra | Live | `0x5B830EC` |
| `water_tessellation_quality` | `0x60C` | I32 | Low, Medium, High, Ultra | Live | `0x5B83101` |
| `world_height_shadow_quality` | `0x614` | F32 | 0, 1 | Live | `0x15EB2CA`, `0x5AD09FD` |
| `timecycle_quality` | `0x61C` | I32 | Low, Medium, High, Ultra | Live | `0x15E78C0`, `0x3281E3C`, `0x52A95C0` |
| `manual_mip_bias` | `0x620` | F32 | -2, -1.5, -1, -0.5, 0, 0.5, 1 | Start | `0x13F43FA` |

## Dead fields

Octumbra removed these 22 fields from its settings.

### No reader found

| Field | Offset | Type |
| --- | --- | --- |
| `desired_fps` | `0x49C` | U32 |
| `graphics_quality_preset` | `0x4AC` | F32 |
| `texture_quality` | `0x4D4` | I32 |
| `volumetrics_quality` | `0x4D8` | I32 |
| `water_quality` | `0x4DC` | I32 |
| `async_compute_enabled` | `0x4F0` | Bool |
| `grass_lod` | `0x518` | F32 |
| `ped_max_texture_quality` | `0x57C` | I32 |
| `pom_quality` | `0x584` | I32 |
| `shadow_long_shadows` | `0x5A8` | Bool |
| `sharpen_intensity` | `0x5B4` | F32 |
| `ssro_sample_count` | `0x5B8` | I32 |
| `transfer_queues_enabled` | `0x5C4` | Bool |
| `water_reflection_ssr` | `0x5F8` | Bool |
| `map_msaa` | `0x618` | Bool |

For `desired_fps` and `water_quality`, only copies of the whole block were found.

### Read without effect

| Field | Offset | What happens | Evidence |
| --- | --- | --- | --- |
| `weapon_max_texture_quality` | `0x610` | The setter at `0x1D903C0` stores it at `0xA9E8A10` and puts its object on an update list (`0x3339F40`). Three loops walk the list (`0x1BB6445`, `0x58A5F38`, `0x595FBD3`) and call methods 1 to 3. For this object all three are a bare `ret` (`0x5955790`, `0x4380`). | Code |
| `vehicle_max_texture_quality` | `0x5D8` | Copied at `0x1A6606B`. No reader of the copy found. | Code |
| `water_lighting_quality` | `0x5EC` | Copied at `0x5B830E1`. No reader of the copy found. | Code |
| `water_reflection_res_x` | `0x5F0` | Copied at `0x5B830CF`. No reader of the copy found. | Code |
| `water_reflection_res_y` | `0x5F4` | Copied at `0x5B830D8`. No reader of the copy found. | Code |
| `fur_display_quality` | `0x514` | See below. | Code, run |
| `vrs_enabled` | `0x619` | No effect in Octumbra. Another port may differ. See below. | Code, run |

The update list was only followed for the weapon field. The four copied fields were not checked for a similar detour.

### Fur

- `0x14B62D0` is the only reader, and it only asks whether the level is 2 or more. So Low equals Medium and High equals Ultra.
- From High on, `0x14B5E80` changes three values (`+0x28`, `+0x2C`, `+0x34`) in a temporary copy of the fur material on its caller's stack.
- Its two callers (`0x14B5B66`, `0x175DFE3`) read only `+0x0`, `+0x4`, `+0x10` to `+0x18`, `+0x20` and `+0x44` of that copy, and no pointer to it leaves them.
- **Run:** the function and what both callers do with the result, with 3,000 generated materials at all levels. From High on the copy changed for 2,902. Layer count, length, shader constants and draws changed for 0. Three controls that change a used value were noticed in 2,971, 881 and 3,000 cases.
- **Stand-ins in that run:** the settings getter, the material lookup and the draw call. A comparison of frames in the game is open.

### Variable-rate shading

The preset file names it off for Series S, Series X, PlayStation 5 and PlayStation 5 Pro. SafeMode leaves it out. (File) `0x5778743` is the only reader, in a set-up step that runs when its phase is 2.

- **On** sets the byte `0x8770388`. Only `0x25D01B5` and `0x25D0254` read it. They set a shading rate for some passes through `0x248C0D0`, and `0x32638` hands it to the command list with method `0x3F0`.
- **Off** goes to `0x5787800`, the set-up for a shading rate picture. It works only if the byte `0x8770340` is set. That byte is 0 in the program file, the one instruction that writes it writes 0, and no stored pointer leads to it. All readers of the other values are behind it.
- **Run:** the set-up step with the field off and on, for three tile sizes and 18 formats. Only `0x8770388` (on) and `0x8770390` to `0x8770397` (off) changed.
- **In Octumbra** method `0x3F0` is ignored, so the field changes nothing in either position. A port that carries the method out would draw some passes at a lower rate with the field on.
- A comparison of frames in the game is open.

## Equal levels

Octumbra offers the first name and maps the others to it.

| Field | Equal levels | Evidence |
| --- | --- | --- |
| `rt_directional_shadows` | Medium, High, Ultra | Code |
| `rt_local_shadows` | Medium, High, Ultra | Code |
| `reflection_quality` | Medium, High, Ultra | Code |
| `shadow_grass_shadows` | Medium, High, Ultra | Code |
| `alpha_transmission` | Medium, High, Ultra | Code |
| `lighting_quality` | Medium, High, Ultra | Code |
| `shadow_alpha_shadow_quality` | Medium, Ultra | Code |
| `subsurface_scatter_quality` | Low, Medium. High, Ultra | Code |
| `decal_quality` | Low, Medium. High, Ultra | Code |
| `imposter_quality` | Low, Medium | Code |
| `directional_screen_space_shadow_quality` | Clamped to 0 to 1 | Code |
| `world_height_shadow_quality` | Clamped to 0 to 1 | Code |

## Levels out of order

`directional_shadow_quality` selects the size of the sun's shadow map from a table at `0x63DEFF8`:

| Low | Medium | High | Ultra |
| --- | --- | --- | --- |
| 1536 | 1280 | 2048 | 4096 |

`shadow_alpha_shadow_quality` scales the map for see-through casters relative to the sun's map (`0x328F660`):

| Low | Medium | High | Ultra |
| --- | --- | --- | --- |
| 1/4 | 1/2 | 1 | 1/2 |

The function compares the level with Low and High only, and every other value gets half. So Medium and Ultra are the same for any size of the sun's map. (Code)

The program does not state a reason. A likely one is a limit on memory, as the share belongs to a preset in which the sun's map has the same level. High and Ultra then both end at 2,048 pixels. (Inferred from the sizes)

| Both fields at | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Sun's map | 1536 | 1280 | 2048 | 4096 |
| See-through map | 384 | 640 | 2048 | 2048 |

Set on its own, Ultra has no use. At a given size of the sun's map it is below High. That is why Octumbra does not offer it.

## Console presets

`data/settings/presets.zmt` holds five entries. Each carries its own name:

| Key | Entry |
| --- | --- |
| `0xDEADBEEF` | Xbox Series S |
| `0xBEEFBABE` | Xbox Series X |
| `0xCAFED00D` | PlayStation5 |
| `0xCAFEBABE` | PlayStation5 Pro |
| `0x7C3F7B63` | SafeMode |

The program writes its built-in values first (`0x5B37870`) and then the entry for the console. A field that an entry leaves out keeps the built-in value.

- **Series X: seen.** 63 of 66 fields had the expected value in the running game. The other three had a level that does the same or belong to a dead field.
- **PS5 and Series X have the same levels.** Differences between the two do not come from this block.
- **Series S, PS5 and PS5 Pro: read from the file, not run.** For fields that their entries leave out, the built-in values are those of the Xbox program. A PlayStation program may have others.
- The tables use the first name of equal levels. So `imposter_quality` is Low here and Medium in the file, and the ray-traced shadows of PS5 Pro are Medium here and High in the file.

### Fields that differ

| Field | Series S | Series X, PS5 | PS5 Pro |
| --- | --- | --- | --- |
| `motion_blur_scale` | 1 | 1 | 1.5 |
| `directional_shadow_quality` | Medium | High | Low |
| `global_illumination_quality` | Medium | Medium | High |
| `local_shadow_quality` | Low | High | Low |
| `tessellation` | Low | High | High |
| `bvh_quality` | Low | High | Ultra |
| `decoration_resolution_shift` | 1 | 0 | 0 |
| `hair_gpu_memory_budget` | Low | High | High |
| `hair_simulation_quality` | Low | High | High |
| `texture_streaming_quality` | Low | Medium | Medium |
| `rt_directional_shadows` | Low | Low | Medium |
| `rt_local_shadows` | Low | Low | Medium |
| `rt_lod_light_shadows` | Off | Off | On |
| `shadow_alpha_shadow_quality` | Low | Medium | High |
| `shadow_alpha_tinted_shadows` | Off | On | On |
| `shadow_grass_shadows` | Low | Medium | Medium |
| `tree_quality` | Low | Medium | Medium |
| `vehicle_hd_count` | 0 | 2 | 2 |
| `volumetrics_lighting_quality` | Low | Medium | Medium |
| `water_simulation_quality` | Medium | High | High |
| `water_surface_wave_sim_quality` | Medium | High | High |
| `timecycle_quality` | Low | Medium | Medium |
| `manual_mip_bias` | -1.5 | 0 | 0 |

Only the PS5 Pro entry names ray-traced sun and lamp shadows. Its shadow maps are at Low.

### Fields that are the same

| Field | Level |
| --- | --- |
| `motion_blur_limit` | 16 |
| `lighting_quality` | Medium |
| `mirror_quality` | High |
| `particle_quality` | Medium |
| `reflection_quality` | Low |
| `subsurface_scatter_quality` | Low |
| `alpha_transmission` | Medium |
| `damage_models_enabled` | On |
| `decal_quality` | High |
| `deepsurface_quality` | High |
| `directional_screen_space_shadow_quality` | 0 |
| `lod_scale` | 1 |
| `tex_lod_scale_global` | 1 |
| `tex_lod_scale_mat_high` | 0.25 |
| `tex_lod_scale_mat_med` | 0.5 |
| `tex_lod_scale_mat_low` | 1 |
| `tex_lod_scale_buildings` | 1 |
| `tex_lod_scale_objects` | 1 |
| `tex_lod_scale_hd` | 1 |
| `tex_lod_scale_orphan_hd` | 1 |
| `tex_lod_scale_lod` | 2 |
| `tex_lod_scale_slod1` | 4 |
| `tex_lod_scale_slod2` | 8 |
| `tex_lod_scale_slod3` | 16 |
| `tex_lod_scale_slod4` | 32 |
| `small_cull_threshold` | 1 |
| `max_tex_upgrades_per_frame` | 5 |
| `lens_flares_screen_res_div_exponent` | 2 |
| `ped_prop_max_texture_quality` | Ultra |
| `rt_dynamic_shadows` | On |
| `shadow_particle_shadows` | On |
| `shadow_soft_shadows` | High |
| `tree_tessellation_enabled` | Off |
| `imposter_quality` | Low |
| `vehicle_lod_bias` | 0 |
| `volumetrics_raymarch_resolution_unclamped` | Off |
| `water_tessellation_quality` | Low |
| `world_height_shadow_quality` | 0 |

## What the levels set

A field that is missing here has a reader, but its levels have not been followed to the end. Names of rows are interpretations unless an address shows the use.

### Ray-traced shadows

- **`rt_directional_shadows`:** Low is not off. It traces distant shadows at half resolution, and near ones come from shadow maps. From Medium on near shadows are traced too, with a mask at full resolution and the game's own denoiser. The renderer takes the level when it is made, and a live change asks for no reset. (Code, seen)
- **Leaves and fences in these shadows:** the game's programs take a flat card of leaves for solid and let rays through every other cut-out, so a wire fence casts no ray-traced sun shadow. The programs for PS5 Pro read the texture of both. Bits 0 to 2 of the 116-byte material record name the kind, and the cutoff is at +84. Octumbra reads the texture at the PS5 Pro preset, which is its default. That switch, `rt_directional_shadows_outlines`, is not a field of the title. (Code. For PS5 Pro: a published rewrite of its programs, and footage)
- **`rt_local_shadows`:** the scene at `0x84CEA58` is made once with 33 instance lists above Low and one at Low. Two switches for nearby lamps are set at the start only above Low (`0x5B28110`), and the passes are skipped without them (`0x142A7E4`, `0x35D7D6D`). (Code, seen)
- **`rt_lod_light_shadows`:** a pass of its own (`0x3284A00`) that does not look at `rt_local_shadows`. (Code)

### `mirror_quality`

Table at `0x68BEC10`, 28 bytes for each level, read by `0x1949B0`. All four levels differ. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Largest mirror picture, share of the render size | 0.5 | 0.75 | 1 | 1 |
| Smallest share of that picture in use | 0.05 | 0.05 | 0.1 | 0.25 |
| Mirror pixels for each screen pixel | 0.75 | 1 | 1 | 2 |
| Two integers for the mirror shader | 1, 4 | 2, 8 | 4, 16 | 8, 32 |
| Strength of an extra pass | 0 | 0.33 | 0.66 | 1 |

The names of the rows are interpretations.

### `tree_quality`

`0x5EB7870` sets four values from the level. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Distance of the flat stand-in (`0x68BD138`) | 1 | 1 | 1.5 | 2 |
| Another distance value (`0x68BD13C`) | 0.075 | 0.075 | 0.225 | 0.3 |
| `0x7676558` | 3 | 0 | 0 | 0 |
| Flag `0x8770148` | Off | On | On | On |

Only the stand-in moves. The last mesh of a tree keeps its end distance, so above Medium a gap can open in which the tree is missing. At High and Ultra, Octumbra moves the meshes of 403 trees as well. What the last two values do is open.

### Texture distances

`0x4FD0680` works out a squared distance limit:

`limit² = base x (global x kind x model stage)² x (detail factor)²`

- **Kind:** `tex_lod_scale_buildings` or `tex_lod_scale_objects`, else 1.
- **Model stage:** `hd`, `orphan_hd` (a detailed model without a simpler version), `lod`, then `slod1` to `slod4`.
- **Detail factor:** `tex_lod_scale_mat_high`, `_mat_med` and `_mat_low`. Despite the names these are no materials. They are the limits for full detail, one mip level less and two mip levels less. Beyond the last one the texture is at its lowest level.

### `texture_streaming_quality`

Read at `0x21F9650`. All four levels differ. High sets a flag (`0x7128845`), which turns a value of one of the two streaming objects from 2 to 3 (`0x1DAFC2`). Ultra also changes `0x6842F74` from 25 to 50 and `0x6842F78` from 2 to 1. At Low two distances count double (`0x6842F80`, `0x6842F84`) and five search steps are left out. It does not change the size of textures, only what the game looks for to load ahead. (Code)

### `volumetrics_raymarch_resolution_unclamped`

Used once, at `0x1EED98A`. Fog, clouds and light shafts are marched at 1/2 of the render size in place of 3/8. It sizes about 75 textures and buffers. (Code, run)

| Render size | Fog picture, off | Fog picture, on |
| --- | --- | --- |
| 1280x720 | 480x272 | 640x360 |
| 1472x832 | 552x312 | 736x416 |
| 1920x1080 | 720x408 | 960x540 |

### `motion_blur_scale`, `motion_blur_limit`

The strength is worked out for each frame at `0xA5CCC0`: menu slider x 0.1 x 0.2 x scale x min(1, 33.3 ms / frame time). The limit caps the streak and is held to 32 (`0xCA479D`). With the slider or the limit at 0, `0x88DCA0` answers "no blur" and the passes are skipped. (Code)

### `hair_gpu_memory_budget`

Read only at `0x5701E12`, where the hair buffers are made. That code runs at the start and is registered as a callback at `0x21B8844`, most likely for the frame reset. The field is not in the comparison at `0x22448C0`, so a change alone does not run it. Reserves about 47, 63, 94 or 126 MB, plus 5 to 19 MB. Whether hair goes missing at a low level is open. (Code)

### `bvh_quality`

Two parts, both set up while the renderer is made. All four levels differ. (Code. The second part was run for all four levels.)

| `0x325E740` | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Memory asked for | `0xFA00000` | `0x1F400000` | `0x1F400000` | `0x2BC00000` |
| Three limits, in millions | 1.05, 0.59, 0.79 | 3.1, 0.79, 1.05 | 3.1, 0.79, 1.05 | 6.3, 1.05, 1.05 |
| Flag `0x84207D8` | Off | Off | Off | On |

`0x5C137B0` fills about 40 numbers that decide which objects go into the structures.

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Reach (`0x6ADE5B0`) | 1,200 | 3,000 | 3,000 | 3,000 |
| `+0x40`, `+0x11C` | 400 | 400 | 600 | 600 |
| `+0xE4`, `+0x110` | 150 | 200 | 250 | 250 |
| `+0x108` | 160 | 200 | 240 | 240 |
| `+0x74` | 64 | 80 | 128 | 128 |

High and Ultra are equal in all of these numbers, so they pick the same objects. Ultra raises the limits. The flag also raises some limits for one frame, such as 1,024 in place of 384 (`0x6A8E95`). The reach caps one search step for objects to load as well (`0x1DAE59`). The meaning of the other numbers is open.

### `global_illumination_quality`

Table at `0x6B4D760`, 256 bytes for each level, read by `0x5451E10`. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Pixels between light probes (`+0x0`) | 32 | 32 | 32 | 8 |
| Probe layers (`+0x4`) | 2 | 4 | 4 | 1 |
| Size of the picture for reflection rays | 1/2 | 1/2 | 1/2 | 1 |
| Two filter numbers (`+0x2C`, `+0x30`) | 2 | 2 | 2 | 16 |
| Reflection factors (`+0x60`, `+0x68`, `+0x6C`) | 0.5 | 0.5 | 1 | 1 |
| `+0x64` | 1 | 1 | 2 | 1 |
| Reflection factors (`+0x70`, `+0x78`, `+0x7C`) | 0.25 | 0.25 | 0.5 | 1 |
| Shader features and stages for reflections (`+0xBC` to `+0xC0`) | Off | On | On | On |
| Switch for what goes into ray tracing (`+0xC2`) | Off | Off | On | On |

Medium and High have the same probes. Ultra has four times as many as High, by distance and layers together. The values from `+0xC4` to `+0xE4` were not followed.

### `lighting_quality`

Read only at `0xFF1566`, which compares it with 0. At Low three values of the lighting constants (`0x65C`, `0x660`, `0x664`) become 0. So Medium, High and Ultra are equal. All 89 calls of the getter were followed, with the 43 functions that receive the pointer, and the function that applies a block. The only other access copies the whole block. The names of the three values are open. (Code)

The neighbor at `0x4B0` is a different setting, most likely the hair quality, and Octumbra does not offer it. `0x59D8FC0` picks four sets of values with it. It is easily mistaken for the lighting level, as both are handed out near each other.

### `local_shadow_quality`

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Base size of a shadow map (`0x5ED7BD0`, `0xF7C7B0`) | 384 | 512 | 512 | 1024 |

High sets one object flag more than Medium (`0x14B458`), and ray-traced lamps set it as well. So the two are equal while `rt_local_shadows` is above Low. No reader was found for three further values of High. Ultra also sets `0x6B520B8` to 1.5 and the flag `0x765F66D`. (Code)

### `reflection_quality`

It sizes the cube pictures of the surroundings and has nothing to do with ray-traced reflections, which follow `global_illumination_quality`. Low has 128 pixels a side, all other levels 256 (`0x1C9BEA0`, `0x5702764`). (Code)

### `subsurface_scatter_quality`, `alpha_transmission`

- **`subsurface_scatter_quality`:** half the render size below High, the full size from High on (`0x570536F`). (Code)
- **`alpha_transmission`:** Low leaves out a drawing step (`0x25D333A`) and uses a second set of two values (`0x58A5900`). (Code)

### `tessellation`

Set in `0x2607A00`, used in `0x369B20` and `0x5356F00`. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Highest subdivision | 5 | 7 | 15 | 15 |
| Smallest edge in pixels, by interpretation | 4 | 2 | 1 | 0.5 |
| Distance factor (`0x68BA2D0`) | 0.5 | Not written | Not written | 1.5 |

The factor is 1 at the start. After a live change from Low or Ultra, Medium and High keep the old one until the next start. At Low only objects with a certain material property (`0x93D01569`) stay tessellated.

### `deepsurface_quality`

Tables at `0x65223C0` and `0x65223D0`, read by `0x57DB6B0`. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Area that can deform | 0.5 | 0.5 | 1 | 2 |
| Texture size | 512 | 1024 | 2048 | 4096 |

From Medium on the marks are equally fine and cover a larger area with each level.

### `decal_quality`, `decoration_resolution_shift`

- **`decal_quality`:** from High on decals are drawn up to 1.5 times as far away (`0x17763AC`). (Code)
- **`decoration_resolution_shift`:** each step halves the largest sizes of the detail stages for two kinds of decoration, from 2048, 300, 50 and 25 (`0x1DBDDCE`). Most likely these are pictures on people and clothes. (Code)

### `hair_simulation_quality`

Set in `0x59D8FC0`. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Step count (`0x69C3F24`) | 1 | 2 | 2 | 2 |
| Work numbers for two kinds of hair (`0x69C3F06`, `0x69C3F07`) | 40, 6 | 80, 7 | 100, 8 | 120, 10 |

### `volumetrics_lighting_quality`

Entries of 40 bytes at `0x8420D80`, read by `0x50CD6A0`. The sizes need a reset, the count and the factor follow at once. (Code)

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| Side of a square picture with five mip levels (`+0x0`) | 512 | 768 | 1536 | 2048 |
| Size of another texture (`+0x8`) | 24 | 32 | 32 | 32 |
| Count in the fog constants (`+0x18`, `0x545E3BC`) | 1 | 1 | 4 | 8 |
| Factor in the fog constants (`+0x20`, `0x545E1C2`) | 0.5 | 1 | 1 | 1 |

### Water

| | Low | Medium | High | Ultra |
| --- | --- | --- | --- | --- |
| `water_simulation_quality`: points a side, over 64 units (`0x6EE020`) | 128 | 256 | 512 | 1024 |
| `water_surface_wave_sim_quality`: texture size (`0x5ECD810`) | 256 | 512 | 1024 | 2048 |
| `water_tessellation_quality`: two grid sizes (`0x5B83070`) | 512, 128 | 768, 192 | 1024, 256 | 1024, 256 |

High and Ultra of `water_tessellation_quality` differ only in a set of 16 numbers from a data file (`0x5B82ED0`). Those numbers were not read. (Code)

### `particle_quality`

The level picks one of four entries at `0xA9246F8` (`0x5037A50`), and the entries come from a data file that was not read. At the start it also picks the effect library (`0x274655D`): `_lo` at Low, no ending at Medium, `_hi` at High and Ultra. So a live change does not bring another library. (Code)

### `timecycle_quality`

The program holds no numbers for it. A modifier can list other modifiers with the levels they count at, and the rest get a strength of 0 (`0x495030`). Which ones do so is in data files that were not read. (Code)

### Models, vehicles and loading

- **`imposter_quality`:** moves the size of the stand-in pictures by one step between Medium, High and Ultra (`0x5EB78D0`). (Code)
- **`ped_prop_max_texture_quality`:** caps a detail step from 0 to 3, which follows from the distance (`0xFE8540`). Whether a live change arrives is open. (Code)
- **`small_cull_threshold`:** the game's own name is `smallCullThreshold`, by its hash at `0x6C37B4C`. All seven readers put it into views for loading. `0x770C85` multiplies it by view angle / 45. `0x548E58C` compares the result with the angle under which an object appears, in degrees, worked out from its size and distance. An object below it is skipped, so it is not loaded. At 1 and a view of 45 degrees the limit is one degree. No reader in drawing code was found. (Code)
- **`max_tex_upgrades_per_frame`:** compared with a counter at `0x220392A` and `0x2203986`. No more upgrades start once it is reached. (Code)
- **`vehicle_lod_bias`:** a factor of 1 + value on the detail distances (`0x5518790`). So -1 makes all of them 0. (Code)
- **`vehicle_hd_count`:** read while the renderer is made (`0x1A66060`). At 0 vehicles also lose their finest detail step (`0x56B5089`). The code that compares a number of vehicles with it was not found. (Code)
- **`damage_models_enabled`:** when off, no damage record is made for an object that was hit (`0x3381A60`). (Code)
- **`tree_tessellation_enabled`:** acts on models with two marks, `0x40` and `0x4` (`0x4DACF52`). Which trees have them is open. (Code)

### Screen and height shadows, lens flares

- **`directional_screen_space_shadow_quality`:** blends between two pairs of numbers (`0x5AD0B50`). 0 is the lower pair and not off. (Code)
- **`world_height_shadow_quality`:** the same, with 8 and 50 at 0 and 16 and 200 at 1, most likely steps and distance. The game's data may replace these numbers. 0 is not off. (Code)
- **`shadow_alpha_tinted_shadows`, `shadow_particle_shadows`:** each runs a drawing loop of its own for the sun's shadow maps. They share a texture that is made only if one of them is on while the renderer is made. So turning one on needs a reset if both were off. (Code)
- **`rt_dynamic_shadows`:** lamps with a mark go on a list (`0x22C950`) and get a tracing step of their own (`0x3282720`). It works at Low of `rt_local_shadows` too. Which lamps carry the mark is open. (Code)
- **`lens_flares_screen_res_div_exponent`:** the screen size is divided by 2 to the power of the value (`0x5BCA770`). Made at a reset. (Code)
