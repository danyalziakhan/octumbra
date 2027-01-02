# Optional forms of replacement shaders

A file here is another form of the file in `shaders/replace` whose name begins with the same program:

| Program | Used |
| --- | --- |
| `b1eb5db361c10621` | While `rt_local_shadows_smoothing` is on |
| `191ecaed66eea3b1` | While `directional_shadows_smoothing` is on |
| `1250dc0656b3c091.leaves`, `fb515ca95d694c18.leaves`, `ffd9788ba9fec033.leaves`, `693d1d787d4a22eb.leaves`, `7ec122fc9eedf367.leaves` | While `rt_directional_shadows_outlines` is on |
| `96ccb14ef981fd85`, `0e64f14fae060d04`, `002e93a6cc2aa355`, `07c93bfb77fecebb`, `dbdbf36298727135` | While Ray Reconstruction runs |
| `34fb51b8a0312e82.raw` | In frames with raw reflections |
| `2dc364df5d3278b8.look`, `940c2635dc1312f4.look` | While there is a second set of light probes |
| `577248728544d74b.fog` | While `fog_smoothing` is on. It stands in for the title's own program, as there is no file for that in `shaders/replace` |
| `08e50a381bf0a55d`, `0fa0a1fcb90a8d21`, `381ef16494cc782d`, `41d9434155880e8a`, `6d7fe7745ab9c6d8`, `8e5d070d8d4793ea` | On NVIDIA, where the driver can read a hit triangle. All six or none |

The code is in the file in `shaders/replace`, behind the name defined here. The compiled `.dxil` is built
into `octumbra.exe` (`SMOOTH_LAMPS`, `SMOOTH_SUN`, `SUN_LEAVES`, `MOVING_NOISE`, `CORNER_FORMS`, `RAW_BOUNCED_LIGHT` and `SECOND_LOOK` in `crates/larp-gpu/src/shader_replace.rs`). It only stands in for the bundled file.

After a change to either source, run `scripts/compile-forms.ps1`. Then update the values the tests name.
