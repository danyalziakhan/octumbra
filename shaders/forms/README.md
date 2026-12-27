# Optional forms of replacement shaders

A file here is another form of the file in `shaders/replace` whose name begins with the same program:

| Program | Used |
| --- | --- |
| `b1eb5db361c10621` | Always, unless `LARP_LAMP_SHADOW_SMOOTHING=0` is set |
| `34fb51b8a0312e82` | With the setting `steady_bounced_light` |
| `34fb51b8a0312e82.raw`, `.raw-steady` | In frames with raw reflections, without and with that setting |

The code is in the file in `shaders/replace`, behind the name defined here. The compiled `.dxil` is built
into `octumbra.exe` (`FORMS` in `crates/larp-gpu/src/shader_replace.rs`). It only stands in for the bundled file.

After a change to either source, run `scripts/compile-forms.ps1`. Then update the values the tests name.
