<p align="center"><img src="design/octumbra.svg" width="128" alt=""></p>

<h1 align="center">Octumbra</h1>

Better light and shadows on graphics cards with 8 GB. The name joins *octo* for eight and *umbra* for shadow.
It is based on VODKA 0.9.2 and tuned for NVIDIA cards with 8 GB, such as the RTX 3070 Ti.

**You can build Octumbra yourself with one command.** A profile recorded in the game is included, so your build is fully optimized.

## What is different

- **Close textures stay sharp when video memory runs out.** VODKA 0.9.2 also blurs things right in front of you when the card is full. Octumbra takes detail from distant textures first. You can set each of five distances yourself.
- **Calm bounced light indoors.** Patches of light on chairs, shoes and bottles no longer slowly get brighter and darker. Octumbra measures this light from two sets of points in place of one and keeps no older light, so nothing leaves a trail.
- **Cleaner reflections with Ray Reconstruction.** Reflections could be built from the ray data of an older frame. Each view now keeps its own. Bright lamps keep their light in water and glass.
- **Fewer white specks on worn floors and seats.** A bright ray could stay in the reflections as a speck for several frames. It is now averaged with the same surface around it. Faint specks can remain.
- **Real leaf and fence shadows.** Leaves and fences cast their real shape in ray-traced sun shadows, as on the PS5 Pro.
- **Smoother ray-traced local shadows.** The filter never blurs wider than the game does, so there is less grain and contact shadows stay sharp.
- **Engine settings that are checked and do not mislead.** It is a priority of Octumbra to offer only settings that have an effect. Each one was traced through the game's code. The 22 that do nothing are gone, and so are the levels proven to equal another one. Names and descriptions say what a setting changes, and the menus tell you when it needs a restart. The findings and the reasons are in [ENGINE-SETTINGS.md](ENGINE-SETTINGS.md).
- **Console presets with the real console levels** for Series S, PS5 / Series X and PS5 Pro, read from the game's own list.
- **Faster startup and more map zoom.** A loaded save can start without the camera flight, and the pause menu map can zoom farther out and closer in.
- **Keys you expect on a PC.** Nitro, horn, radio stations and melee have keys of their own, 1 to 6 choose weapons on foot, and hints show the key you set.
- Less work for the graphics card and the processor with the same output.
- First-person view only in vehicles, as an option.
- Fixes for dark squares in lamp shadows, dots in sun shadows, glowing hair, stains on the wrong object and dark specks on roads.
- Fixes for crashes, for trees that vanish and for flicker with frame generation.
- Fixes for controllers, keyboard and mouse, such as short presses that were lost.

[CHANGELOG.md](CHANGELOG.md) lists all changes from VODKA 0.9.2 and where they came from.

[ENGINE-SETTINGS.md](ENGINE-SETTINGS.md) is a reference for developers. It lists the game's engine settings with the evidence: what reads them, which ones do nothing, which levels are equal and what the consoles use. What is not proven is marked.

> [!IMPORTANT]
> **No game content is included.** This repository contains no original game files, assets, saves, caches or proprietary SDK binaries. You need your own copy of the Xbox Series title. The project is independent of the game's developer and publisher and is not endorsed by them. The replacement shaders are written by hand or adapted from the translator's own output.

> [!WARNING]
> **Tested on one PC only:** NVIDIA GeForce RTX 3070 Ti 8 GB, Intel Core i5-12600K, 32 GB of memory and Windows 11. On other hardware, above all on AMD and Intel graphics cards, Octumbra has not been tried and may crash or show wrong pictures. If it does, please open an issue with your hardware, your driver version and the log. The untouched VODKA 0.9.2 is a good way to check whether Octumbra causes the fault.

## Requirements

- **Your own copy of the Xbox Series title.**
- **Windows 10 or 11, 64-bit.** Linux, Wine and Proton are not supported.
- **An NVIDIA RTX card with 8 GB or more.** Octumbra is tuned for these cards.
- **AMD Radeon RX 6000 or newer should work,** but it is not tested and nothing here is tuned for it.

## Build

1. Download or clone this repository into a short path, such as `C:\octumbra`.
2. Double-click `build.cmd`.
3. Start `octumbra-launcher.exe` in `dist\octumbra-win64`.

You don't have to install anything first or have administrator rights. The first run downloads the build tools from their publishers, including Microsoft's compiler and Windows SDK, Rust and Node.js. They stay in the `.toolchain` folder. By building, you accept their license terms.

After the downloads, a full build takes about 20 to 30 minutes. Most of that goes into optimizing Octumbra with a profile recorded in the game. You can [add your own play](#improve-the-profile-optional) to it.

If the build stops with an error, fix the cause and run `build.cmd` again. It continues where it left off. The logs are in `target\logs`.

To start over, open a terminal in the folder and run `build.cmd -Clean`. It asks before it deletes anything and leaves `dist` alone. `build.cmd -Help` lists the other options, such as building only the launcher.

The launcher downloads what your graphics card and settings need, such as DLSS. You can turn this off in its settings.

### Improve the profile (optional)

The file `pgo\octumbra.profdata` tells the compiler which parts of Octumbra are used most in the game, so it can make those faster. The included profile comes from flights through the city and from normal play. You can add your own play to it as often as you like. How much an added session changes the frame rate has not been measured.

You need a finished build in `dist\octumbra-win64` that already runs your game. Then open a terminal in the folder of this repository.

1. Build the recording version:

   ```
   .\build.cmd -PgoGenerate
   ```

2. Copy it next to your normal build:

   ```
   copy target\pgo\x86_64-pc-windows-msvc\release\octumbra.exe dist\octumbra-win64\octumbra-record.exe
   ```

3. In the launcher, open **Settings → Launcher → Folders** and choose `octumbra-record.exe` as the **Octumbra core**.
4. Play for about 30 minutes, with as much variety as possible: on foot and driving, in busy streets and indoors, by day and at night. The recording version is slower than normal. It saves every 30 seconds and needs about 1.2 GB of disk space an hour.
5. Close the game and the launcher, then add the recording to the profile:

   ```
   powershell -ExecutionPolicy Bypass -File scripts\merge-pgo.ps1
   ```

6. Run `.\build.cmd` again. Then choose `octumbra.exe` as the **Octumbra core** and delete `octumbra-record.exe`.

The merge keeps the entries of the old profile that still match and adds the new ones. Entries of functions that have changed or no longer exist are deleted. The recordings then move to `.toolchain\pgo\raw\merged`, so they are never counted twice.

If you change the source code, start again from step 1. Recordings made with an older recording version are skipped. To start over with your own recordings only, add `-Fresh` to the command in step 5.

## License and credits

Octumbra is licensed under **GPL-3.0-or-later**. See [LICENSE](LICENSE). Third-party source keeps its own notices.

### Octumbra

- **VODKA 0.9.2**, by skuza and contributors, is the base of this project. Most of the code is theirs.
- **[larp-more-better](https://github.com/larp-more-better/larp-more-better)** (GPL-3.0-or-later) provided the fix for glowing hair in sunlight and the finer distant trees. Its authors also provided:
  - **spartaque12** and **isitrunningonounce**: raw reflections with frame generation.
  - **nakedirony** and **Bionov**: bright sky in raw reflections.
  - **MaximiliumM**: lamp shadows, and light on people and hair.
  - **manupa14**: dots in sun shadows and vanishing far trees.
  - **brunofgmag**: four samples for contact shading.
- **[Jaxe](https://github.com/JaxeMaster/Jaxe)**: **Dexterzoo** fixed the dark squares in ray-traced lamp shadows, and the black decal tiles from an idea by **Pooldead**.
- **Vodka Continued** (GPL-3.0-or-later), by **ClemEsBot1**, provided the code that the smoother lamp shadows started from. Octumbra uses its own blur width and sampling, so contact shadows stay sharp. It also provided the wider fix for dark specks on roads, first written by **rison1337**, first person in vehicles, the nitro key and the idea of the field for extra variables. Its authors also provided:
  - **Selene0623**, after **iTwiixZ**, and **druideirabr**: safer saves and crash reports.
  - **Ibn_batutta**, **Ibn_razzi** and **corych**: memory fixes and savings in processor time.
  - **Sanjxz**: ray tracing and reflection fixes, one of them after work by **gamingwithhomie** and **ZakME**, and with **Lewis Wood** the replacement for an instruction that Intel processors lack.
  - **Sinkleberg**, after work by **sh4rron**: less video memory for ray tracing, and fixes for menu clicks and frame generation.
  - **grosterr**, **Habib**, **rodziggy**, **hombx** and **samblian**: missing object data, unused memory and stability.
  - **Ibn_batutta**, **zDiazG**, **hombx**, **Nikita** and **rodziggy**: controller, keyboard and mouse fixes.
- **[Tequila](https://github.com/recompdev/tequila)** (GPL-3.0-or-later), by **recompdev**, provided faster shaders for meshes on bones, plants near the ground, leaves and a part of the sun's shadow, the real shape of leaves and fences in sun shadows by **3DpCode**, after **808squigg** of VODKA PRO and **nightstorm1000** of AyyLMAO, the shaders that the contact shading and the fog smoothing are based on, the rule that keeps far bounced light calm, the frame timing for XeSS frame generation, a fix for shaders that could read a neighboring pixel's data, the fix for stains on the wrong object, saves that wait for other programs, and fixes for lost controller presses and PlayStation controllers. **BadmanMassive**, **dd-drs**, **PengVIn** and **Kelvaroq** found crashes with vehicles, people and models. **napfkuchen1** and **Elinchi** found crashes with road junctions, wheels and objects. **ssobii2** found with it that a clear could erase the settings of the light probes.
- **Darner** (GPL-3.0-or-later): **NotGomenesai** first fixed the erased light probe settings, and **TrustNo1** the stains on the wrong object, two crashes and the overflow of the list of visible objects, the last after **grosterr** and **sanleesam**. **Baphomet** found how to keep important data on a full graphics card. **luoshengjin** first found the cause of the white specks in raw reflections. **trustno1-coder** fixed the lamps left out in strips of the picture.
- **vodka-reflection-fixes** (GPL-3.0-or-later), by **LITH**, provided the worn surface fix and a bright sky fix for raw reflections.
- **[fast-bcpack](https://github.com/SergeAx/fast-bcpack)** (MIT or Apache-2.0), by **Sergey Aksenov**, unpacks the game's textures. It is based on **[bcpack-rs](https://github.com/Ahmet-Dedeler/bcpack-rs)** by **[Ahmet Dedeler](https://ahmetdedeler.com)**. Octumbra uses its own faster copy.
- **[VIrage](https://github.com/VIrage-bench/VIrage)** is the benchmark that the launcher downloads.

### VODKA

These projects and people are credited by VODKA, which Octumbra is built on.

**Foundations**

- **VIctory**, by **Marvisak** and contributors: the original Xbox Series compatibility layer.
- **larp (CNF build)**, by **roystonfernz21** and contributors: the direct source base of VODKA.
- **larpcity/larp** (GPL-3.0-or-later) and its contributors: many processor, graphics, ray tracing and shader improvements.
- **Community Enhanced larp**, by **gamingwithhomie** and contributors: save recovery, stability, memory savings and screen effect options.
- **XCL**, by **ivall** and contributors: a reference for how the title behaves.

**Graphics and shaders**

- **[larp-more-better](https://github.com/larp-more-better/larp-more-better)** (GPL-3.0-or-later): faster texture loading by **EmanuelErnesto**, buffer packing, streaming limits, graphics presets and frame timing. Some presets came by way of **recompdev/tequila**.
- **Tequila** (GPL-3.0-or-later), by **recompdev**: scheduling, keeping of pipelines, a report on long frames, direct reads of graphics memory, freeing in the background and lighter sound commands.
- **[LarpCeption](https://github.com/larpalpatin/LarpCeption)** (GPL-3.0-or-later), by **larpalpatin** and **REA**: better scheduling of graphics work, by way of **larp-frontier** by **cuddlyblanket**.
- **Jaxe** (GPL-3.0), by **MrEikka**: XeSS frame generation, with cube map checks by **ByBogdy** and rounding fixes ported by **notgoodatstocks**.
- **[Clancy](https://github.com/ka1qux/clancy-larp)**, by **ka1qux**: the table that verifies translated shaders. **LinkoArts**: recovery for the script guard.
- **OceanDrive** (GPL-3.0), by **SpaYco** and contributors: pipeline preparation in the background, an upscaler fallback and NVIDIA driver profile setup.
- **MiniXS** (GPL-3.0-or-later), by **Androtim**, and **Boxon** (GPL-3.0-or-later), by **CaullenOmdahl**: descriptor fixes, memory change tracking and frame pacing.
- **DropItLikeItsHot** (GPL-3.0-or-later), by **RicerBoy**: texture level handling and waiting for culling pipelines.
- **mythical** (GPL-3.0-or-later): rules for reflection rays and shader memory reads, by way of Frontier, **SousaTrashBin** and **VGLALALA**.
- **megafist-dragon**, **affluentlizard** and **Zedjones**: local shadow rules and filtering.
- **iws322112** and **lucasreis1**: the facial animation shader.
- **geektechniquestudios** and **rinsrevenge**: the fog tile fix.
- **oVolkra**: the layout of 3D textures.
- **VGLALALA**: a workaround for five pixel shaders on Radeon.
- **CreativeNa**: a report of a compiler problem in two shaders.

**Audio, input and display**

- **GIMZZY** (GPL-3.0-or-later): fixes for crackling audio, memory leaks and stutter, and shader improvements.
- **Darner**, by **TrustNo1** and contributors: mouse and keyboard controls, map and menu support, and screen effect options. Some of these came from **VIda** and from **VI-Patch** by **ZiZc3**.
- **[dualsense-ps5-parity](https://github.com/Chris346logo/dualsense-ps5-parity)** (GPL-3.0-or-later), by **Chris346logo**: DualSense haptics, speaker, rumble and triggers.
- **twinsticks**: Bluetooth haptics, touchpad, light bar and button remapping.
- **lobomfz**, **vingt-2/dualsense-companion** (MIT), **egormanga/SAxense** and **Nielk1's TriggerEffectGenerator**: how the light bar, haptics, Bluetooth audio and triggers work.
- **[VI-Ultrawide](https://github.com/outcome/VI-Ultrawide)**, by **outcome**: ultrawide and other resolutions with a scaled HUD.
- **[Universal MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker)**, by **dashdogy**: DLSS Frame Generation on RTX 20, 30 and 40 cards. The launcher downloads it on request.

**Stability and tools**

- **frizzynero**: a fallback for shader cache writes, and sun shadow packing adapted from **Whiskey**.
- **wh0am-i**: keeping prepared pipelines across configurations.
- **PengVIn** (GPL-3.0-or-later), by **joshdude**: Resizable BAR diagnostics, log search and a texture layout cache.
- **borxR**: checks for save files. **YCX81**: launcher messages for missing files.
