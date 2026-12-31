# Changelog

Changes in Octumbra compared with VODKA 0.9.2. Brackets name the pull request or commit and the author of work we took over.
Code from other projects keeps its GPL-3.0-or-later license.

## Raw reflections

- **Reflections no longer use ray data from an older frame.** Our logs showed 114 to 334 such frames in a session. The rays of one view could be replaced by those of another before they were used. Each view now keeps its own copy, and the fault did not come back in the logs of the next sessions.
- **Fewer white specks on floors, seats and other worn surfaces.** A bright ray of one frame could stay in the stored reflections as a speck for several frames. Such a ray is now averaged with the same surface around it, with the game's own weighting for bright light. In recordings of one room, such specks no longer stay from one frame to the next. Faint ones can remain. (cause first found in Darner `1a963c1`, @luoshengjin)
- **Very bright light no longer turns black.** In water and glass, the limit for bright light now follows the exposure. In our tests the old fixed limit could remove most of the light of strong lamps. (larp-more-better [#554](https://github.com/larp-more-better/larp-more-better/pull/554), @Bionov and @nakedirony; vodka-reflection-fixes `820e31c`, @LITH)
- **Ray Reconstruction no longer starts over when a frame has no reflection distances.** VODKA 0.9.2 decides this in another way, so we wrote a rule of our own for it. (larp-more-better [#826](https://github.com/larp-more-better/larp-more-better/pull/826), @isitrunningonounce)
- Fixed flicker in trees and fine detail with DLSS or FSR frame generation. (larp-more-better [#452](https://github.com/larp-more-better/larp-more-better/pull/452), @spartaque12)
- Reflections of objects drawn in groups no longer flash in another color. (Vodka Continued `cd11447`, @Sanjxz; found by @gamingwithhomie and @ZakME)
- Reflections on worn paint and leather no longer switch fully on or off at a hard limit with raw reflections. (vodka-reflection-fixes `820e31c`, @LITH)

## Shadows and light

- **Smoother ray-traced lamp shadows.** There is less grain at their soft edges. We measured how wide the game blurs and never go wider, so contact shadows stay sharp. Very soft shadows end up a little sharper than the game's. New parts of the picture get more samples until they settle. (based on Vodka Continued `83340ca`, @ClemEsBot1)
- **Calmer light in rooms with a mirror.** The game draws the room in the mirror at the size of the picture. Ray Reconstruction then got the surfaces of the mirror in place of those you see. It now gets the ones that belong to the picture. In our recording of one shop, the light on a vase varied by 1.5% in place of 5.6%.
- **Things that stand still no longer count as moving.** The game gives some loose objects, such as shoes in a shop, a speed while they lie still. Their light was then averaged over fewer frames, so it changed in patches. The speed now comes from where the object is drawn.
- **Less grain in contact shading,** the soft darkening in corners and gaps. The game samples it once for each pixel, so it shimmers. Now it takes four samples. In our test that left 28% of the grain at the same brightness, for about 0.1 ms a frame. Nothing is kept from earlier frames. (based on Tequila, @recompdev; after larp-more-better [#1126](https://github.com/larp-more-better/larp-more-better/pull/1126), @brunofgmag)
- **Fixed a rule in six shaders for ray-traced sun shadows.** In some screen tiles it reached only one pixel in 32. Now all of them follow the game's rule. Such tiles seem to be rare.
- Fixed the test that sorts water tiles by whether lamps reach them. It was the wrong way round.
- **Fixed lamps that were left out in narrow strips of the picture** at sizes that 32 does not divide, such as 1280x720 and 1920x1080 before upscaling. In our tests with made-up lamps this fixed 76 of 77 affected cells at 1280x720. We have not compared it in the game. (Darner `7ff8c26`, @trustno1-coder)
- **Calmer bounced light far away.** Every 32 frames, distant surfaces dropped the light they had stored and flickered. They now keep half of it, so shadows still fade quickly. In our calculation the flicker falls from 41 to 10%. (based on Tequila `87203799`, @recompdev)
- Seven shaders for light, clouds and reflections no longer store an invalid value where the console stores 0. We found this in the code and have not seen it in the game.
- **The settings of the light probes can no longer be erased by accident.** The game clears a list and relies on its end being respected. Here the clearing could run on into data behind it. This may fix pitch-black rooms with glaring lights. Our version changes only the lists that have such data behind them. (Darner #1196, @NotGomenesai; Tequila [#57](https://github.com/recompdev/tequila/pull/57), @ssobii2)
- Fixed half shadows that were too bright for lamps with screen-space shadows. Our shaders store the right value at once, so no extra pass is needed. (Jaxe [#364](https://github.com/JaxeMaster/Jaxe/pull/364), @Dexterzoo)
- Fixed a fault in the shader that prepares lamp shadows, with our own code. It left out the lower half of each 8x8 pixel tile. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed dark squares in ray-traced lamp shadows. The lighting read a wrong value from the shadow texture. (Jaxe [#364](https://github.com/JaxeMaster/Jaxe/pull/364), @Dexterzoo)
- Fixed glowing hair in sunlight. (larp-more-better 0.8.1)
- Fixed dots in ray-traced sun shadows of things that stand still, such as fences. (larp-more-better [#578](https://github.com/larp-more-better/larp-more-better/pull/578), @manupa14)
- Fixed ray-traced light on people that could be wrong in part of a tile. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed uneven hair shadows where the two halves of an 8x8 pixel tile were computed apart. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed four shaders that could read the surface or decal of a neighboring pixel. (Tequila `d3dfe1d3`, @recompdev)

## Video memory

- Added **When VRAM runs short**. **Protect near** is the default. It keeps close textures sharp and takes detail from distant ones first, but uses more VRAM. Before, a full card also blurred things right in front of you. **Cut all** works as before. **Custom** sets each of five distances.
- **Ray tracing keeps fewer copies of triangle positions on NVIDIA cards.** The shaders now read them from the ray tracing data itself. Where the graphics driver would round a position differently from the game, the copy stays. In our tests every result was identical to the bit. In one session these copies took about 80 MB. In earlier sessions, in other places, it was about 300 MB. (based on Vodka Continued #737, @Sinkleberg; original by @sh4rron)
- 3D models and ray tracing take memory in smaller pieces on 8 GB cards, so empty pieces can be given back.
- Added **Smaller 3D model blocks**, experimental and off by default. It can save memory but may stutter.
- Data that every frame reads now asks Windows to stay on the card when it is full. (Darner #1180, @Baphomet; Vodka Continued `d4c75ba`, @ClemEsBot1)
- Tidying of texture memory no longer starts over when memory pressure changes. (Vodka Continued `66c0ef2`, @Ibn_batutta)
- Unused frame generation textures are released after 10 seconds. (Vodka Continued `8238ea1`, @Habib)

## Settings

- **The console presets now use the real levels of the consoles.** We read all 66 engine tweaks for **Series S**, **PS5 / Series X** and **PS5 Pro** from the game's own list and checked the Series X levels in the running game. The earlier PS5 Pro preset was higher than the console in 12 of them.
- **Removed quality levels that change nothing, and 20 settings the game never reads.** We followed each setting to the code that uses it.
- **Sun shadows** and **See-through shadows** now show where a higher level has the lower quality. The game's Medium sun shadows are below Low, and its Ultra see-through shadows are below High.
- Added **Faster startup**. It skips the camera flight between loading a save and playing.
- Added **Max map zoom out** and **Max map zoom in**. They let the pause menu map zoom up to 100% farther out and closer in. The original limits are the default.
- **DLSS INT8** for RTX 20 and 30 cards is now two settings. **DLSS RR INT8** speeds up Ray Reconstruction and is on by default. **DLSS SR INT8** is for upscaling.
- Fixed **DLSS RR INT8**, which was never loaded while **DLSS SR INT8** was off, as it is by default.
- **Draw distance, traffic and pedestrian density** move in steps of 5%.
- **Vignette**, **Aim and speed vignette**, **Dark screen edges** and **Heat haze** take any value from 0% to 100% and change without a restart.
- Added sliders for **Bloom**, **Lens flares**, **Lens distortion** and **Film grain**, from 0% to 100%. They change without a restart. At 0%, lens flares and the two largest bloom passes are skipped.
- **Motion blur** that was turned off with its old switch stays off after an update. The strength slider is then at 0.
- **Vignette** no longer changes the darkening while you aim or drive fast. **Aim and speed vignette** sets that alone.
- **Motion blur scale** and **Motion blur limit** are now engine tweaks and part of the console presets. **PS5 Pro** uses its real scale of 1.5.
- The setting for the yellow cast is now called **Yellow tint**. 100% is the original look and 0% removes the most, like the other effect sliders.
- The advanced F9 overlay shows for each of five distances whether low VRAM is lowering textures right now, and by how much.
- F9 and F10 now only say what limits the frame rate, without advice on what to change. The F9 overlay is also shorter.
- **Series S, Series X and PS5 Pro** now change the engine tweaks only. Resolution, upscaling, reflections and Reflex stay as you set them.
- The engine tweaks are now listed directly in **Advanced**, in the same groups in the launcher and F10. The search finds them too.
- Added **In vehicles** to **First-person view**. You see through the character's eyes while in a vehicle, also as a passenger, and from outside on foot. F7 turns the chosen view off and on. It does not need mouse and keyboard support, and a pause does not change the view. (Vodka Continued `abb7701`, @ClemEsBot1)

## Trees and ground

- **The area drawn in full detail stays in place while the camera stands still.** The game calculates its far corners too roughly. In our test with the game's own code they jumped by hundreds of units from frame to frame. We now solve them exactly. In the game, the area's edges moved by at most 0.03 degrees in place of 0.48. We saw no difference in the picture.
- **Decals now match the game in two rare cases** where color or surface direction was slightly off. In our tests the largest error in color fell from 17 steps of 255 to less than one. Metal decals with a very bright color can no longer store an invalid value either.
- The widths of hair strands are now copied together with their colors, before the game can write the next frame over them.
- Fixed textures that could keep a black block when a part of them arrived during the copy.
- Fixed a texture that could stay half updated when the graphics card had written its memory and it was read before all of it was back.
- **Fixed stains and markings of one object that could appear on the object below it,** in tiles of 8 by 8 pixels. Our version compares the whole tile at once. In our test on the graphics card it sorted 852,421 made-up tiles without an error and took no longer than before. (Tequila `54a1893c`, @recompdev; original in Darner `637c992`, @TrustNo1)
- **Trees** on High or Ultra now keep their branches farther out. Before, trees could vanish between their last model and the flat stand-in. (larp-more-better [`8e44352`](https://github.com/larp-more-better/larp-more-better/commit/8e4435261e))
- Fixed far trees and plants that vanished for a single frame. (larp-more-better [#571](https://github.com/larp-more-better/larp-more-better/pull/571), @manupa14)
- Fixed dark specks on 41 more road materials under headlights. (Vodka Continued `34d9910`, @ClemEsBot1; original by @rison1337)
- Fixed black tiles at the edges of ground decals. (Jaxe [#527](https://github.com/JaxeMaster/Jaxe/pull/527), @Dexterzoo, @Pooldead)

## Stability and speed

- **Seven places where the game closed itself no longer do so.** It stopped when a list of objects was full, when memory was asked for too early during startup, when a mission script lacked a list, and after a few very slow frames in a row. Many teleports in a row or too many jobs at once could end it too. An object that finds no place is now left out, and the lists for teleports and jobs are larger. We made all seven happen with the game's own code, and it goes on with each fix.
- **Eleven shaders do the same work in fewer steps,** for sun shadows, bounced light, reflections, clouds, ray tracing, roads and water. They read data together in place of one after another, or stop once the result is certain. We compared their output with the old one on the graphics card. The gain in the game is not measured.
- **Two shaders for bounced light take 2 to 6% less time.** They start reading the surface earlier, while other work is still running. Every bit of the output was the same on an RTX 5070. We measured this with a made-up scene, not in the game.
- **Two threads can no longer wait on the same signal.** The game keeps 40 signals and 16 locks for its threads. With more than 31 signals in use it could hand one out twice. It now marks the right one, and waits when none is free.
- **Unpacked textures are saved on more PCs.** They are kept on the drive, so that the processor does not unpack them again. This stopped below 12 to 16 GB of free space, and saved textures were deleted. Now 4 to 8 GB are enough.
- **Many new textures at once hold up a frame less.** After a fast turn, hundreds can arrive together. They now go to the graphics card while the program waits for other work anyway. In one session, long frames spent less time on that wait than in two earlier ones. A higher frame rate is not proven.
- **The most detailed textures unpack faster.** In our test, textures in the BC7 format took 16 to 30% less time, with the same result. The gain in the game is not measured.
- **Textures and sounds unpack faster again.** Our own changes to the decoders save another 30% for BC7 textures, 8 to 15% for the other formats and about 7% for the zlib compression around them. Sounds in the console's XMA format take about 40% less time. The results are identical to the bit. We measured this with made-up textures and sounds, not in the game. (texture decoder: fast-bcpack, Sergey Aksenov)
- **Textures take 9 to 17% less time to unpack once more,** in all formats of the console's texture compression. The result is identical to the bit. We measured this with made-up textures, not in the game. (texture decoder: fast-bcpack, Sergey Aksenov)
- **Threads wait less for each other.** Threads that set shader tables at the same time no longer queue. Data that the graphics card changed is stored without asking Windows for each piece. A texture that is needed now is prepared before the others, and one slow texture no longer holds up the rest. We measured these steps alone, not in the game, so a higher frame rate is not proven.
- **Asking for a texture or other data costs the game less.** Only the loading threads that are needed wake up, not all of them. On a processor with 8 threads this halves the time of the wake, and with more loading threads it saves more.
- **Less processor work in several small places.** The game's graphics memory is read directly instead of through Windows, which took 1.4 microseconds less for a typical block in our test. Buffers and textures that are no longer used are freed in the background, not while a frame is being prepared. Sound commands need fewer checks and wake fewer threads. The gain in the game is not measured. (Tequila `23606295`, `3e5bdaf0`, `35d066e2`, `cde8452e` and `c2785d1c`, @recompdev)
- **Slightly faster start on processors with more than 8 threads.** A search through the game's code takes a third less time, about 0.1 seconds in our test.
- **Shorter freeze when water first appears.** Two shaders for Ray Reconstruction were prepared at that moment, for 40 to 80 ms in our logs. They are now made in the background at the start.
- **Less processor work in two busy functions of the game.** One hands out memory for each frame, the other clears a table that is nearly always empty. Both gave the same results in our tests. The gain in the game is not measured.
- A changed setting no longer closes the game after the launcher has ended.
- DLSS frame generation pauses while the window is minimized, and no longer turns off and on with each change of focus. This is tested in a simulation only, as our card does not support it officially.
- The warning about low memory now names what runs out: the Windows limit for RAM and page file together.
- **Five more crashes no longer happen,** in the loading of data, vehicles, people and models. We made each one happen with the game's own code first. (Darner `7e3f237` and `aa6a3bd`, @trustno1-coder; Tequila `d85c28a`, @BadmanMassive, and `b8632e4`, @dd-drs, after PengVIn and Kelvaroq)
- **The list of visible objects can no longer overflow.** With more than 47,500 objects or 5,500 groups in view, the game wrote past its end or searched forever. What finds no room is now left out. (based on Darner, @trustno1-coder; after @grosterr and @sanleesam, reported by @0-afk620)
- **A save is tried again for up to a second** when another program, such as a virus scanner, holds its files. Before, that save was lost. (Tequila `a6f7b60`, @recompdev)
- **XeSS frame generation gets the real timing of each frame.** Its latency limiter was told that a frame takes the processor no time. It now hears when a frame begins and how long it takes. The change in input latency is not measured. (Tequila `5652dfb`, @recompdev)
- The optional report on long frames now splits the time spent on streamed textures. (partly from Vodka Continued `f3358bf`, @hombx)
- XeSS frame generation can be turned off and on in F10 without a restart. (vodka-rdna `56b14f0`, @hombx; Vodka Continued `ed0915b`, @Sinkleberg)
- One processor instruction that Intel processors do not have is now replaced once at the start, in 19 places. Before, each use stopped the thread for a moment. (list by Lewis Wood; Vodka Continued #679, @Sanjxz)
- Fixed a crash on the title screen. (Vodka Continued `38f85f8`, @hombx)
- **Ultrawide and other sizes the game does not list** are now set up in one step while the game loads. Before, this ran beside the loading and could crash it or be left out. We tested it on the game's program in memory, for six screen sizes, without starting the game.
- The game keeps running when Windows refuses a new thread. (Vodka Continued `80d95ec`, @rodziggy)
- A save in progress is finished before a graphics failure closes the game. (Vodka Continued #208, @Selene0623; original by @iTwiixZ)
- A particle effect in explosions can no longer ask for more work than a card can do at once. (Vodka Continued `2ceec4f`, @samblian)
- Large damaged records are read again. (Vodka Continued `d2ef1df`, @hombx)
- The report written after a freeze can no longer crash the game. (Vodka Continued #377, @druideirabr)
- Less graphics card work for meshes on bones, with the same output. (Tequila `341218a1`, @recompdev)
- Less processor work for each frame and while textures stream in. (Vodka Continued `6334aec`, `7d1de71`, `ac2521e`, `3437750`, `f8e9d46`, `28fc09b`, `59dd1cb`, `bd8518e`, `5c0a93b`, @Ibn_razzi)
- Ready textures no longer wait for ones still being unpacked. (Vodka Continued `4e882ee`, @Ibn_batutta)
- Finished graphics memory is used again before new memory is taken. (Vodka Continued `7ed7f93`, @Sinkleberg)
- **Prepare shaders** reads only the files that hold shaders. (Vodka Continued `fc63987`, @ClemEsBot1)

## Controllers, keyboard and mouse

The controller changes are not tested locally with a controller, but they are verified by automated tests.

- **The mouse wheel switches weapons on foot.** The game ignores the controls that were pressed for it before. Each notch now draws the next weapon through the game's own function, and bare hands are part of the round. It does nothing while you aim.
- **The number keys 1 to 6 choose weapons on foot:** bare hands, melee weapons, pistols, gadgets, long guns, everything else. The same number again draws the next one of its kind. Each kind remembers the weapon you used last.
- **Nitro and the horn have separate keys.** The game uses one button for both and decides by the gas pedal. The Nitro key, N by default, now never honks, and the Horn key, B by default, never starts nitro. A controller works as before. (Vodka Continued `52887e0` and `dc9110e`, @ClemEsBot1)
- **Left click strikes with bare hands or a melee weapon.** With a gun it only shoots. Melee also has a key of its own, R by default, beside reload.
- **No splash or underwater sound when you leave first person.** For two frames the game used a camera that stood in the sea. It now gets the right camera at once.
- **Keys for the next and the previous radio station,** period and comma by default. They change the station in a vehicle without opening the radio menu, and turn the radio on when it is off. The game has controls for this but does nothing with them, so each key asks the radio directly. In the open radio menu the mouse wheel changes the station too.
- **Hints show the key you set** for nitro, the horn, melee, leaning and the radio stations, also after a change in F10. A hint that is already on the screen changes the next time the game draws it. Without a key, the game's own button stays.
- **You can choose the keys to lean forward and back on motorcycles.** They stay on Shift and Ctrl by default. A key of your own presses no controller button while you drive and leaves gas and brake alone.
- F5 no longer turns the driving keys off without a message. The key is free for other uses.
- **Short presses on a controller are no longer lost when a frame takes long.** The game reads a controller once a frame, so a quick press could fall in between. A button that is still held when F10 closes does not count as a new press. (Tequila `191058d`, @recompdev)
- **PlayStation controllers are read while vibration and lights are sent.** Before, input waited for each of these reports. A report that fails is sent again. (Tequila `dbc058a`, @recompdev)
- **Vibration in the triggers of Xbox controllers** that have it. A stop that the controller refuses is tried again, so it does not go on vibrating. (Vodka Continued `cc2caf1` and `cfd3298`, @Ibn_batutta)
- **Button choices for cars, boats, aircraft and drones** work on a controller with mouse and keyboard support turned off. (Vodka Continued `8b8e0e6`, @ClemEsBot1)
- The right stick turns the camera again after the mouse was moved. (Vodka Continued `d136bc7`, @Ibn_batutta)
- The mouse steers the weapon and radio wheel with `NativeAim = 0` too. (Vodka Continued `5cc8df9`, @Nikita-Pugach)
- Keys on the map act where the mouse points. (Vodka Continued `eddcb41`, @zDiazG)
- Vehicle camera centering stays off with mouse and keyboard support turned off. (Vodka Continued `f620639`, @hombx)
- A click in a game menu confirms the row it was made on, also when the mouse moves on. (Vodka Continued `f651f05`, @Sinkleberg)
- One unreadable line in `bindings.ini` no longer blocks every change made in the game. If you break a line while playing, F10 names it. (Vodka Continued `1059d8d`, @rodziggy)
- Text input for Chinese, Japanese or Korean no longer opens over the game. (Vodka Continued `9c23353`, @rodziggy)

## Launcher

- The bottom bar has two buttons: **Play** and **Prepare shaders**. The second one is off once the shaders are ready, also after a restart.
- **Play** no longer fails while the launcher checks the PC.
- **System** is one page with PC recommendations, runtimes and logs. The benchmark opens from there.
- **Undo** after a console choice keeps the engine tweaks you changed since.
- Closing the launcher during a download no longer leaves its temporary file.
- There are two themes, **Dark** and **Light**.
- The launcher is in English only. **Game language** still sets the language of the game.
- Removed the quality presets, settings and mod profiles, VRAM estimates, interface size, desktop shortcut, playtime and duplicate texture bias.
- Added **Extra variables** under **Advanced**, for testing. It passes `LARP_` variables to the game and to **Prepare shaders**. A wrong entry keeps **Play** off until you correct it. The launcher also shows when an entry makes the game prepare its shaders again. (idea from Vodka Continued `abb7701`, @ClemEsBot1)

## Platform

- Added `build.cmd`, which downloads the build tools and builds everything. It shows the progress of each step and saves the full output to a log. `build.cmd -Help` lists its options, such as `-Clean`.
- Removed Linux, Wine and Proton support.

## Objects

- Fixed missing data for some objects, where a shader read zeros. We do not know yet which objects it affects. (Vodka Continued `e9ee79e`, @grosterr)
- Ray tracing no longer builds a scene from the old addresses of objects built in the same step. (Vodka Continued `0ef6ff1`, @Sanjxz)
