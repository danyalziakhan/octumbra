# Optional forms of replacement shaders

A file here is another form of the file in `shaders/replace` whose name begins with the same program:

| Program | Used |
| --- | --- |
| `b1eb5db361c10621` | Always, unless `LARP_LAMP_SHADOW_SMOOTHING=0` is set |
| `34fb51b8a0312e82.raw` | In frames with raw reflections |

The code is in the file in `shaders/replace`, behind the name defined here. The compiled `.dxil` is built
into `octumbra.exe` (`FORMS` and `RAW_BOUNCED_LIGHT` in `crates/larp-gpu/src/shader_replace.rs`). It only stands in for the bundled file.

After a change to either source, run `scripts/compile-forms.ps1`. Then update the values the tests name.
