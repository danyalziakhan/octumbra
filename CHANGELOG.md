# Changelog

Changes in Octumbra compared with VODKA 0.9.2. Brackets name the pull request or commit and the author of work from other projects.
Code from other projects keeps its GPL-3.0-or-later license.

## Shadows and light

- **Bounced light no longer slowly gets brighter and darker in patches,** as seen on chairs, shoes and bottles indoors. The game measures this light from points that move through 32 places, one a frame, and averages only about half of them. Octumbra also measures from a second set of points half a cycle away and mixes both. No older light is kept, so moving things leave no trail.
- **Smoother ray-traced local shadows.** There is less grain at their soft edges. The filter never blurs wider than the game does, so contact shadows stay sharp. Very soft shadows end up a little sharper than the game's. New parts of the picture get more samples until they settle. **Smoother ray-traced local shadows** turns it off during play. (based on Vodka Continued `83340ca`, @ClemEsBot1)
- **Ray-traced local shadows show fewer blocky dots at their edges.** The game traces them with a pattern of dots. Where a shadow seems to move, it repeats the same pattern in every frame, and Ray Reconstruction takes the dots for detail. With Ray Reconstruction on, the pattern now changes in every frame. In a test the error at a still edge fell from 5.5 to 1.7 steps of 255 without the filter above. Wide shadows that move fast can shimmer slightly more. This has not been compared in the game.
- **Leaves and fences cast their real shape in ray-traced sun shadows,** as in the game's programs for PS5 Pro. Here the game took a flat card of leaves for solid, so trees threw angular blocks, and fences had no ray-traced shadow at all. Each ray now looks at the texture of the leaf or the fence. A leaf with a second texture uses both. Octumbra traces more rays in leaf shade than the PS5 Pro, as fewer rays flickered in tests. In tests it took 0.02 to 0.06 ms more a frame in a park and up to 0.4 ms in a dense forest, and nothing without leaves. The cost in the game has not been measured. **Detailed leaf and fence shadows** under **Ray tracing** is part of the console presets: on for **PS5 Pro**, which is the default, and off for the others. It changes without a restart. (based on Tequila `c10c493d`, 3DpCode, after VODKA PRO by 808squigg and AyyLMAO by nightstorm1000)
- **Smoother fog, clouds and light shafts.** The game draws them at a lower resolution and enlarges them from four random points a pixel, which leaves grain. It also traces only one point in four anew in each frame, so moving fog shows a fine pattern. Octumbra calculates the average of these points, over a width that evens out the pattern. Nothing is kept from earlier frames. In tests it took between 0.02 ms less and 0.16 ms more a frame. It is on by default, and **Smoother fog and clouds** turns it off without a restart. The gain has not been compared in the game. (shader based on Tequila, @recompdev and nerofrizzy)
- **Calmer light in rooms with a mirror.** The game draws the room in the mirror at the size of the picture. Ray Reconstruction then got the surfaces of the mirror in place of those you see. It now gets the ones that belong to the picture. In a recording of one shop, the light on a vase varied by 1.5% in place of 5.6%.
- **Things that stand still no longer count as moving.** The game gives some loose objects, such as shoes in a shop, a speed while they lie still. Their light was then averaged over fewer frames, so it changed in patches. The speed now comes from where the object is drawn.
- **Less grain in contact shading,** the soft darkening in corners and gaps. The game samples it once for each pixel, so it shimmers. Now it takes four samples. In a test that left 28% of the grain at the same brightness, for about 0.1 ms a frame. Nothing is kept from earlier frames. (based on Tequila, @recompdev; after larp-more-better [#1126](https://github.com/larp-more-better/larp-more-better/pull/1126), @brunofgmag)
- **Fixed a rule in six shaders for ray-traced sun shadows.** In some screen tiles it reached only one pixel in 32. Now all of them follow the game's rule. Such tiles seem to be rare.
- Fixed the test that sorts water tiles by whether lamps reach them. It was the wrong way round.
- Eight shaders for light, clouds and reflections no longer store an invalid value where the console stores 0. This was found in the code and has not been seen in the game.
- **Fixed lamps that were left out in narrow strips of the picture** at sizes that 32 does not divide, such as 1280x720 and 1920x1080 before upscaling. In tests with made-up lamps this fixed 76 of 77 affected cells at 1280x720. This has not been compared in the game. (Darner `7ff8c26`, @trustno1-coder)
- **Calmer bounced light far away.** Every 32 frames, distant surfaces dropped the light they had stored and flickered. They now keep half of it, so shadows still fade quickly. By calculation the flicker falls from 41 to 10%. (based on Tequila `87203799`, @recompdev)
- **The settings of the light probes can no longer be erased by accident.** The game clears a list and relies on its end being respected. Here the clearing could run on into data behind it. This may fix pitch-black rooms with glaring lights. Octumbra changes only the lists that have such data behind them. (Darner #1196, @NotGomenesai; Tequila [#57](https://github.com/recompdev/tequila/pull/57), @ssobii2)
- Fixed half shadows that were too bright for lamps with screen-space shadows. The shaders now store the right value at once, so no extra pass is needed. (Jaxe [#364](https://github.com/JaxeMaster/Jaxe/pull/364), @Dexterzoo)
- Fixed a fault in the shader that prepares lamp shadows, with new code. It left out the lower half of each 8x8 pixel tile. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed dark squares in ray-traced lamp shadows. The lighting read a wrong value from the shadow texture. (Jaxe [#364](https://github.com/JaxeMaster/Jaxe/pull/364), @Dexterzoo)
- Fixed glowing hair in sunlight. (larp-more-better 0.8.1)
- Fixed dots in ray-traced sun shadows of things that stand still, such as fences. (larp-more-better [#578](https://github.com/larp-more-better/larp-more-better/pull/578), @manupa14)
- Fixed ray-traced light on people that could be wrong in part of a tile. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed uneven hair shadows where the two halves of an 8x8 pixel tile were computed apart. (larp-more-better [#830](https://github.com/larp-more-better/larp-more-better/pull/830), @MaximiliumM)
- Fixed four shaders that could read the surface or decal of a neighboring pixel. (Tequila `d3dfe1d3`, @recompdev)

## Raw reflections

- **Reflections no longer use ray data from an older frame.** The logs showed 114 to 334 such frames in a session. The rays of one view could be replaced by those of another before they were used. Each view now keeps its own copy, and the fault did not come back in the logs of the next sessions.
- **Fewer white specks on floors, seats and other worn surfaces.** A bright ray of one frame could stay in the stored reflections as a speck for several frames. Such a ray is now averaged with the same surface around it, with the game's own weighting for bright light. In recordings of one room, such specks no longer stay from one frame to the next. Faint ones can remain. (cause first found in Darner `1a963c1`, @luoshengjin)
- **Very bright light no longer turns black.** In water and glass, the limit for bright light now follows the exposure. In tests the old fixed limit could remove most of the light of strong lamps. (larp-more-better [#554](https://github.com/larp-more-better/larp-more-better/pull/554), @Bionov and @nakedirony; vodka-reflection-fixes `820e31c`, @LITH)
- **Ray Reconstruction no longer starts over when a frame has no reflection distances.** VODKA 0.9.2 decides this in another way, so Octumbra has its own rule for it. (larp-more-better [#826](https://github.com/larp-more-better/larp-more-better/pull/826), @isitrunningonounce)
- Fixed flicker in trees and fine detail with DLSS or FSR frame generation. (larp-more-better [#452](https://github.com/larp-more-better/larp-more-better/pull/452), @spartaque12)
- Reflections of objects drawn in groups no longer flash in another color. (Vodka Continued `cd11447`, @Sanjxz; found by @gamingwithhomie and @ZakME)
- Reflections on worn paint and leather no longer switch fully on or off at a hard limit with raw reflections. (vodka-reflection-fixes `820e31c`, @LITH)

## Video memory

- Added **When VRAM runs short**. **Protect near** is the default. It keeps close textures sharp and takes detail from distant ones first, but uses more VRAM. Before, a full card also blurred things right in front of you. **Cut all** works as before. **Custom** sets each of five distances.
- **Ray tracing keeps fewer copies of triangle positions on NVIDIA cards.** The shaders now read them from the ray tracing data itself. Where the graphics driver would round a position differently from the game, the copy stays. In tests every result was identical to the bit. In one session these copies took about 80 MB. In earlier sessions, in other places, it was about 300 MB. (based on Vodka Continued #737, @Sinkleberg; original by @sh4rron)
- 3D models and ray tracing take memory in smaller pieces on 8 GB cards, so empty pieces can be given back.
- Added **Smaller 3D model blocks**, experimental and off by default. It can save memory but may stutter.
- Data that every frame reads now asks Windows to stay on the card when it is full. (Darner #1180, @Baphomet; Vodka Continued `d4c75ba`, @ClemEsBot1)
- Tidying of texture memory no longer starts over when memory pressure changes. (Vodka Continued `66c0ef2`, @Ibn_batutta)
- Unused frame generation textures are released after 10 seconds. (Vodka Continued `8238ea1`, @Habib)

## Settings

- **The console presets now use the real levels of the consoles.** The engine tweaks for **Series S**, **PS5 / Series X** and **PS5 Pro** come from the game's own list, and the Series X levels were checked in the running game. The earlier PS5 Pro preset was higher than the console in 12 of them.
- **Removed quality levels that change nothing, and 22 settings without any effect.** Only the options in the launcher and F10 are gone, and the picture stays the same. Among them are the options for fur quality, as the game draws the same fur at every level, and for variable-rate shading, which changed nothing in Octumbra. Each setting was followed to the code that uses it.
- **Sun shadows** now show where a higher level has the lower quality. The game's Medium sun shadows are below Low.
- Added **Faster startup**. It skips the camera flight between loading a save and playing.
- Added **Max map zoom out** and **Max map zoom in**. They let the pause menu map zoom up to 100% farther out and closer in. The original limits are the default.
- **DLSS INT8** for RTX 20 and 30 cards is now two settings. **DLSS RR INT8** speeds up Ray Reconstruction and is on by default. **DLSS SR INT8** is for upscaling.
- **Sharpness** is off by default, so no sharpening filter runs unless you choose one.
- **Performance overlay size** and **Settings menu size** go from 75% to 125% in steps of 5%. 100% is now as large as 75% was before.
- **Draw distance, traffic and pedestrian density** move in steps of 5%.
- **Vignette**, **Aim and speed vignette**, **Dark screen edges** and **Heat haze** take any value from 0% to 100% and change without a restart.
- Added sliders for **Bloom**, **Lens flares**, **Lens distortion** and **Film grain**, from 0% to 100%. They change without a restart. At 0%, lens flares and the two largest bloom passes are skipped.
- Added **Motion blur strength**, the game's own slider from 0 to 10, to the launcher and F10. 0 turns motion blur off.
- **Vignette** no longer changes the darkening while you aim or drive fast. **Aim and speed vignette** sets that alone.
- **Motion blur scale** and **Motion blur limit** are now engine tweaks and part of the console presets. **PS5 Pro** uses its real scale of 1.5.
- The setting for the yellow cast is now called **Yellow tint**. 100% is the original look and 0% removes the most, like the other effect sliders.
- The advanced F9 overlay shows for each of five distances whether low VRAM is lowering textures right now, and by how much.
- F9 and F10 now only say what limits the frame rate, without advice on what to change. The F9 overlay is also shorter.
- **Series S, Series X and PS5 Pro** now change the engine tweaks only. Resolution, upscaling, reflections and Reflex stay as you set them.
- The engine tweaks are now listed directly in **Advanced**, in the same groups in the launcher and F10. The search finds them too.
- Added **In vehicles** to **First-person view**. You see through the character's eyes while in a vehicle, also as a passenger, and from outside on foot. F7 turns the chosen view off and on. It does not need mouse and keyboard support, and a pause does not change the view. (Vodka Continued `abb7701`, @ClemEsBot1)

## Trees, ground and objects

- **The area drawn in full detail stays in place while the camera stands still.** The game calculates its far corners too roughly. In a test with the game's own code they jumped by hundreds of units from frame to frame. They are now calculated exactly. In the game, the area's edges moved by at most 0.03 degrees in place of 0.48. No difference was seen in the picture.
- **Decals now match the game in two rare cases** where color or surface direction was slightly off. In tests the largest error in color fell from 17 steps of 255 to less than one. Metal decals with a very bright color can no longer store an invalid value either.
- **Some distant objects keep the right texture detail at the edges of their triangles** on NVIDIA cards. The shaders for two kinds of simple far models, one of them for burning objects, could pick a wrong texture level for a few pixels there. In tests with very small triangles up to 0.25% of the output was wrong. They also take 4 to 18% less time in these tests. This has not been compared in the game.
- The widths of hair strands are now copied together with their colors, before the game can write the next frame over them.
- Fixed textures that could keep a black block when a part of them arrived during the copy.
- Fixed textures that could stay half updated when the game read them before all data from the graphics card was back.
- **Fixed stains and markings of one object that could appear on the object below it,** in tiles of 8 by 8 pixels. The new version compares the whole tile at once. In a test on the graphics card it sorted 852,421 made-up tiles without an error and took no longer than before. (Tequila `54a1893c`, @recompdev; original in Darner `637c992`, @TrustNo1)
- **Trees** on High or Ultra now keep their branches farther out. Before, trees could vanish between their last model and the flat stand-in. (larp-more-better [`8e44352`](https://github.com/larp-more-better/larp-more-better/commit/8e4435261e))
- Fixed far trees and plants that vanished for a single frame. (larp-more-better [#571](https://github.com/larp-more-better/larp-more-better/pull/571), @manupa14)
- Fixed dark specks on 41 more road materials under headlights. (Vodka Continued `34d9910`, @ClemEsBot1; original by @rison1337)
- Fixed black tiles at the edges of ground decals. (Jaxe [#527](https://github.com/JaxeMaster/Jaxe/pull/527), @Dexterzoo, @Pooldead)
- Fixed missing data for some objects, where a shader read zeros. Which objects it affects is not known yet. (Vodka Continued `e9ee79e`, @grosterr)
- Ray tracing no longer builds a scene from the old addresses of objects built in the same step. (Vodka Continued `0ef6ff1`, @Sanjxz)

## Stability and speed

- **Seven places where the game closed itself no longer do so.** It stopped when a list of objects was full, when memory was asked for too early during startup, when a mission script lacked a list, and after a few very slow frames in a row. Many teleports in a row or too many jobs at once could end it too. An object that finds no place is now left out, and the lists for teleports and jobs are larger. All seven were made to happen with the game's own code, and it goes on with each fix.
- **Five more crashes no longer happen,** in the loading of data, vehicles, people and models. Each one was first made to happen with the game's own code. (Darner `7e3f237` and `aa6a3bd`, @trustno1-coder; Tequila `d85c28a`, @BadmanMassive, and `b8632e4`, @dd-drs, after PengVIn and Kelvaroq)
- **Four crashes with vehicles and objects no longer happen.** The game could use a junction, a part or a piece of ground that was not loaded, or give back a wheel's contacts twice. Each one was first made to happen with the game's own code. (Tequila `eee046ad` and `173a6399`, @napfkuchen1; `2bbae26c`, @Elinchi; `9e7d92bf`, @recompdev)
- **The list of visible objects can no longer overflow.** With more than 47,500 objects or 5,500 groups in view, the game wrote past its end or searched forever. What finds no room is now left out. (based on Darner, @trustno1-coder; after @grosterr and @sanleesam, reported by @0-afk620)
- **Twenty-two shaders do the same work in fewer steps,** for sun and lamp shadows, lamps, bounced light, reflections, clouds, ray tracing, roads, vehicles, water and animal fur. They read data together in place of one after another, or stop once the result is certain. Their output was compared with the old one on the graphics card. The gain in the game is not measured.
- **Updates of moving objects for ray tracing take about 75% less time** in a test on the graphics card: 0.15 ms in place of 0.64 ms for 320 objects, with results that are identical to the byte. Each update converted the object's triangle list again, although only its points move, and every group of 16 objects waited for the one before. The list is now converted once and kept, and the groups run together. The gain in the game is not measured.
- **Two shaders for plants near the ground take about 21% less time.** In flights along one route by day and night this saved about 0.37 ms of 33 ms a frame. Where the plants were in the frame before is now also closer to an exact calculation, which DLSS and Ray Reconstruction use to follow motion. In a test the old shader got it slightly wrong at up to 1 point in 60. AMD cards have not been tested. (based on Tequila, @recompdev)
- **Ground cover, leaves and a part of the sun's shadow take less time to draw.** In tests on the graphics card, the two shaders that color plants near the ground took 5 to 53% less time, with output that is identical to the bit. The two for trees and bushes took 9 to 54% less, apart from one scene with 1% more. The shader for cloud shadows and short contact shadows in sunlight took 26 to 55% less and is closer to an exact calculation than before. The gain in the game is not measured. AMD cards have not been tested. (based on Tequila, @recompdev and nerofrizzy)
- **A common material takes 1 to 19% less time** in tests on NVIDIA cards, and its output now equals an exact calculation. The graphics driver may no longer reorder the math in its shader. The gain in the game is not measured.
- **Two shaders that prepare ray tracing take about 97% less time** in a test on the graphics card, with output that is identical to the bit. They waited over 400 times in a row where two waits are enough. They took about 0.5 of 35 ms a frame by day. The gain in the game is not measured, and AMD cards keep the old form.
- **Two threads can no longer wait on the same signal.** The game keeps 40 signals and 16 locks for its threads. With more than 31 signals in use it could hand one out twice. It now marks the right one, and waits when none is free.
- **Unpacked textures are saved on more PCs.** They are kept on the drive, so that the processor does not unpack them again. This stopped below 12 to 16 GB of free space, and saved textures were deleted. Now 4 to 8 GB are enough.
- **Many new textures at once hold up a frame less.** After a fast turn, hundreds can arrive together. They now go to the graphics card while the program waits for other work anyway. In one session, long frames spent less time on that wait than in two earlier ones. A higher frame rate is not proven.
- **Textures and sounds unpack faster,** with results that are identical to the bit. The texture decoder is a newer version with further changes for speed. With the game's own textures, BC7 took 41% less time than that version and the other formats 29 to 38% less. Sounds took about 20% less. The gain in the game is not measured. (texture decoder based on fast-bcpack, @SergeAx)
- **Shorter freeze when water first appears.** Two shaders for Ray Reconstruction were prepared at that moment, for 40 to 80 ms in the logs. They are now made in the background at the start.
- **Less processor work in two busy functions of the game.** One hands out memory for each frame, the other clears a table that is nearly always empty. Both gave the same results in tests. The gain in the game is not measured.
- **Threads wait less for each other.** Threads that use shader tables at the same time no longer share a lock for each use. A texture that is needed now is prepared before the others. When the game asks for data, only the loading threads that are needed wake up. These steps were measured alone, so a higher frame rate is not proven.
- **Ultrawide and other sizes the game does not list** are now set up in one step while the game loads. Before, this ran beside the loading and could crash it or be left out. It was tested on the game's program in memory, without starting the game.
- A changed setting no longer closes the game after the launcher has ended.
- A search through the game's code at the start takes about 0.1 seconds less.
- DLSS frame generation pauses while the window is minimized, and no longer turns off and on with each change of focus. This is tested in a simulation only, as the card used for testing does not support it officially.
- The warning about low memory now names what runs out: the Windows limit for RAM and page file together.
- **A save is tried again for up to a second** when another program, such as a virus scanner, holds its files. Before, that save was lost. (Tequila `a6f7b60`, @recompdev)
- **XeSS frame generation gets the real timing of each frame.** Its latency limiter was told that a frame takes the processor no time. It now hears when a frame begins and how long it takes. The change in input latency is not measured. (Tequila `5652dfb`, @recompdev)
- Unused buffers and textures are freed in the background, graphics memory is read directly, and sound commands need fewer checks. The gain in the game is not measured. (Tequila `23606295`, `3e5bdaf0`, `35d066e2`, `cde8452e` and `c2785d1c`, @recompdev)
- The optional report on long frames now splits the time spent on streamed textures. (partly from Vodka Continued `f3358bf`, @hombx)
- XeSS frame generation can be turned off and on in F10 without a restart. (vodka-rdna `56b14f0`, @hombx; Vodka Continued `ed0915b`, @Sinkleberg)
- One processor instruction that Intel processors do not have is now replaced once at the start, in 19 places. Before, each use stopped the thread for a moment. (list by Lewis Wood; Vodka Continued #679, @Sanjxz)
- Fixed a crash on the title screen. (Vodka Continued `38f85f8`, @hombx)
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
- **Keys for the next and the previous radio station,** period and comma by default. They change the station in a vehicle without opening the radio menu, and turn the radio on when it is off. The game has controls for this but does nothing with them, so each key asks the radio directly.
- Moving the mouse no longer changes the radio station on foot. The keys shown in the radio menu do that.
- **Hints show the key you set** for nitro, the horn, melee, leaning and the radio stations, also after a change in F10. A hint that is already on the screen changes the next time the game draws it. Without a key, the game's own button stays.
- **You can choose the keys to lean forward and back on motorcycles.** They stay on Shift and Ctrl by default. A key of your own presses no controller button while you drive and leaves gas and brake alone.
- F5 no longer turns the driving keys off without a message. The key is free for other uses.
- **Short presses on a controller are no longer lost when a frame takes long.** The game reads a controller once a frame, so a quick press could fall in between. A button that is still held when F10 closes does not count as a new press. (Tequila `191058d`, @recompdev)
- **PlayStation controllers are read while vibration and lights are sent.** Before, input waited for each of these reports. A report that fails is sent again. (Tequila `dbc058a`, @recompdev)
- **Vibration in the triggers of Xbox controllers** that have it. A stop that the controller refuses is tried again, so it does not go on vibrating. (Vodka Continued `cc2caf1` and `cfd3298`, @Ibn_batutta)
- **Button choices for cars, boats, aircraft and drones** work on a controller with mouse and keyboard support turned off. (Vodka Continued `8b8e0e6`, @ClemEsBot1)
- The right stick turns the camera again after the mouse was moved. (Vodka Continued `d136bc7`, @Ibn_batutta)
- The mouse steers the weapon wheel with `NativeAim = 0` too. (Vodka Continued `5cc8df9`, @Nikita-Pugach)
- Keys on the map act where the mouse points. (Vodka Continued `eddcb41`, @zDiazG)
- Vehicle camera centering stays off with mouse and keyboard support turned off. (Vodka Continued `f620639`, @hombx)
- A click in a game menu confirms the row it was made on, also when the mouse moves on. (Vodka Continued `f651f05`, @Sinkleberg)
- One unreadable line in `bindings.ini` no longer blocks every change made in the game. If you break a line while playing, F10 names it. (Vodka Continued `1059d8d`, @rodziggy)
- Text input for Chinese, Japanese or Korean no longer opens over the game. (Vodka Continued `9c23353`, @rodziggy)

## Launcher

- The bottom bar has two buttons: **Play** and **Prepare shaders**. The second one is off once the shaders are ready, also after a restart.
- **Play** no longer fails while the launcher checks the PC.
- **System** is one page with PC recommendations, runtimes and logs. The benchmark opens from there.
- Added **Extra variables** under **Advanced**, for testing. It passes `LARP_` variables to the game and to **Prepare shaders**. A wrong entry keeps **Play** off until you correct it. The launcher also shows when an entry makes the game prepare its shaders again. (idea from Vodka Continued `abb7701`, @ClemEsBot1)
- **Undo** after a console choice keeps the engine tweaks you changed since.
- Closing the launcher during a download no longer leaves its temporary file.
- There are two themes, **Dark** and **Light**.
- The launcher is in English only. **Game language** still sets the language of the game.
- Removed the quality presets, settings and mod profiles, VRAM estimates, interface size, desktop shortcut, playtime and duplicate texture bias.

## Platform

- Added `build.cmd`, which downloads the build tools and builds everything. It shows the progress of each step and saves the full output to a log. `build.cmd -Help` lists its options, such as `-Clean`.
- Removed Linux, Wine and Proton support.
