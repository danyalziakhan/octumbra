# Optional forms of replacement shaders

A file here is another form of the file in `shaders/replace` whose name begins with the same program:

| Program | Used |
| --- | --- |
| `b1eb5db361c10621` | Always, unless `LARP_LAMP_SHADOW_SMOOTHING=0` is set |
| `34fb51b8a0312e82.raw` | In frames with raw reflections |
| `2dc364df5d3278b8.look`, `940c2635dc1312f4.look` | While there is a second set of light probes |
| `08e50a381bf0a55d`, `0fa0a1fcb90a8d21`, `381ef16494cc782d`, `41d9434155880e8a`, `6d7fe7745ab9c6d8`, `8e5d070d8d4793ea` | On NVIDIA, where the driver can read a hit triangle. All six or none |

The code is in the file in `shaders/replace`, behind the name defined here. The compiled `.dxil` is built
into `octumbra.exe` (`FORMS`, `CORNER_FORMS`, `RAW_BOUNCED_LIGHT` and `SECOND_LOOK` in `crates/larp-gpu/src/shader_replace.rs`). It only stands in for the bundled file.

After a change to either source, run `scripts/compile-forms.ps1`. Then update the values the tests name.
