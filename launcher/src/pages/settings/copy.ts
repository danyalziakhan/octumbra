// English copy and relative costs are presentation metadata. Values, ranges,
// hardware gates and defaults always come from the native definitions.
export interface SettingCopy {
  label: string
  description?: string
  impact?: Partial<Record<'GPU' | 'VRAM' | 'CPU' | 'Latency', number>>
  tag?: string
}

export const settingCopy: Record<string, SettingCopy> = {
  console: {
    label: 'Console quality',
    description: 'Sets the engine tweaks below to the levels the game uses on that console. PS5 and Series X use the same ones. Your other settings stay as they are.',
    impact: { GPU: 2, VRAM: 3 },
  },
  upscaler: {
    label: 'Upscaling',
    description:
      'Renders below your display resolution and rebuilds a sharp image from it. DLSS needs an RTX card. FSR runs on most cards. TAAU is the game’s own upscaler.',
    impact: { GPU: 2 },
  },
  upscaler_mode: {
    label: 'Upscaling mode',
    description:
      'Lower modes render fewer pixels for higher frame rates. DLAA renders at full resolution for the sharpest image.',
    impact: { GPU: 3, VRAM: 1 },
  },
  upscaler_sharpening: {
    label: 'Sharpness',
    description: 'Raise for crisper detail. Too high adds bright halos around edges.',
  },
  ray_reconstruction: {
    label: 'Ray Reconstruction',
    description:
      'Replaces the game’s denoisers with an AI model, giving cleaner and more stable ray-traced reflections and shadows.',
    impact: { GPU: 2, VRAM: 2 },
  },
  raw_reflections: {
    label: 'Raw reflections',
    description:
      'Sharper, fuller reflections, especially on water. Costs some FPS. Needs DLSS with Ray Reconstruction, and both stay on while raw reflections run. If a fault ends them early, most of the FPS cost stays until you restart the game. Restart required.',
    impact: { GPU: 2, VRAM: 1 },
  },
  frame_generation: {
    label: 'Frame generation',
    description:
      'Inserts generated frames between rendered ones for smoother motion. It adds some input latency, so turn it on only when the game already runs at 40 FPS or more.',
    impact: { GPU: 1, VRAM: 2, Latency: 2 },
  },
  frame_generator: {
    label: 'Frame generation type',
    description:
      'Which technology generates the frames. DLSS needs an RTX GPU. FSR and XeSS run on most GPUs.',
  },
  useMfgUnlocker: {
    label: 'Unlock frame generation',
    description:
      'Enables DLSS Frame Generation on RTX 20/30 when DLSS INT8 is off and unlocks 3×/4× Multi Frame Generation on RTX 40. RTX 40 at 2× and all RTX 50 modes work without it.',
  },
  reflex: {
    label: 'NVIDIA Reflex',
    description:
      'Reduces input latency by keeping the CPU from queuing frames ahead of the GPU. Boost also holds GPU clocks high, at the cost of more power.',
    impact: { Latency: 3 },
  },
  frame_warp: {
    label: 'Reflex Frame Warp',
    description:
      'Shifts each frame to your latest mouse movement just before it reaches the screen, so the camera responds faster. The edges of the screen may stretch.',
    impact: { Latency: 3 },
    tag: 'Beta',
  },
  texture_detail: {
    label: 'Texture quality',
    description: 'Lower this if you run out of VRAM. Each step halves texture resolution.',
    impact: { VRAM: 3 },
  },
  texture_cut: {
    label: 'When VRAM runs short',
    description: 'Protect near keeps close textures sharp. Cut all lowers textures at every distance and uses less VRAM. Custom lets you choose for each distance.',
    impact: { VRAM: 2 },
  },
  texture_cut_nearest: {
    label: 'Nearest textures',
    description: 'Up to about 5 to 15 m away. It differs by object and can be much farther.',
  },
  texture_cut_near: {
    label: 'Near textures',
    description: 'Up to about 8 to 24 m away. It differs by object and can be much farther.',
  },
  texture_cut_middle: {
    label: 'Middle textures',
    description: 'Up to about 10 to 30 m away. It differs by object and can be much farther.',
  },
  texture_cut_farther: {
    label: 'Farther textures',
    description: 'Up to about 15 to 40 m away. It differs by object and can be much farther.',
  },
  texture_cut_far: {
    label: 'Far textures',
    description: 'Up to about 20 to 55 m away. It differs by object and can be much farther.',
  },
  texture_sharpness: {
    label: 'Texture sharpness',
    description: 'Sharp keeps fine detail when upscaling. Choose Soft if metal grating or fabric shimmers. Off looks blurrier.',
  },
  anisotropic_filtering: {
    label: '16x anisotropic filtering',
    description: 'Keeps roads, floors and walls sharp when seen at a low angle. Off uses the game’s own, lower levels. After a change, the next start prepares some shaders again.',
  },
  draw_scale: {
    label: 'Draw distance',
    description:
      'How far away the game draws detailed objects. Lowering it raises the frame rate, most in the city.',
    impact: { CPU: 3, GPU: 2 },
  },
  crowd_density: {
    label: 'Pedestrian density',
    description: 'Fewer pedestrians reduce CPU load in busy areas.',
    impact: { CPU: 2 },
  },
  traffic_density: {
    label: 'Traffic density',
    description: 'Fewer vehicles reduce CPU load in busy areas.',
    impact: { CPU: 2 },
  },
  motion_blur_strength: {
    label: 'Motion blur strength',
    description: 'Blurs fast movement. 0 turns it off. The same slider as in the game\'s own settings: a change on either side shows on the other.',
    impact: { GPU: 1 },
  },
  motion_blur_scale: { label: 'Motion blur scale' },
  faster_startup: { label: 'Faster startup', description: 'Skips the camera flight between loading a save and playing.' },
  map_zoom_out: { label: 'Max map zoom out', description: 'How much farther out the pause menu map can zoom than in the original game.' },
  map_zoom_in: { label: 'Max map zoom in', description: 'How much closer in the pause menu map can zoom than in the original game.' },
  small_geometry_blocks: { label: 'Smaller 3D model blocks', description: 'Can save video memory. May add stutter while driving.' },
  depth_of_field: {
    label: 'Depth of field',
    description: 'Blurs whatever is outside the camera’s focus, mostly in cutscenes.',
    impact: { GPU: 1 },
  },
  bloom: { label: 'Bloom', description: 'Glow around bright lights and surfaces.' },
  lens_flares: { label: 'Lens flares', description: 'Flares, stars and streaks around bright lights, such as lamps and the sun.' },
  vignette: { label: 'Vignette', description: 'Darkens the corners in some scenes. Usually off in normal play.' },
  aim_vignette: {
    label: 'Aim and speed vignette',
    description: 'Darkens the corners while you aim or drive fast.',
  },
  dark_edges: {
    label: 'Dark screen edges',
    description: 'Shades the picture toward its edges, mostly at the top. Visible in most scenes.',
  },
  heat_haze: { label: 'Heat haze', description: 'Shimmer above hot roads and engines.' },
  film_grain: { label: 'Film grain', description: 'Fine noise over the picture, like on film. Only some scenes and effects use it. Usually off in normal play.' },
  rt_directional_shadows_outlines: { label: 'Detailed leaf and fence shadows', description: 'Leaves and fences cast their real shape in ray-traced sun shadows. Has no effect while Ray-traced sun shadows is set to Low.' },
  directional_shadows_smoothing: { label: 'Smoother sun shadows', description: 'Reduces the noise at the edges of sun shadows.' },
  rt_local_shadows_smoothing: { label: 'Smoother ray-traced local shadows', description: 'Reduces the grain in ray-traced local shadows. Has no effect while Ray-traced local shadows is set to Low.' },
  fog_smoothing: { label: 'Smoother fog and clouds', description: 'Removes the grain from fog, clouds and light shafts.' },
  lens_distortion: { label: 'Lens distortion', description: 'Color fringes and bent edges, like from a camera lens. Only some scenes and effects use them. Usually off in normal play.' },
  neural_rendering: {
    label: 'Neural Rendering',
    description: 'AI-enhanced lighting for RTX GPUs. Uses a lot of performance and VRAM.',
    impact: { GPU: 3, VRAM: 3 },
    tag: 'DLSS 5',
  },
  neural_rendering_scale: {
    label: 'Neural Rendering resolution',
    description: 'Lower values raise the frame rate, with softer lighting detail.',
  },
  neural_rendering_passes: { label: 'Neural Rendering passes', impact: { GPU: 3, VRAM: 3 } },
  neural_rendering_style: { label: 'Neural Rendering style' },
  neural_rendering_strength: { label: 'Neural Rendering strength' },
  neural_rendering_detail: { label: 'Neural Rendering detail' },
  neural_rendering_local_tone: { label: 'Neural Rendering local tone' },
  neural_rendering_skin_detail: { label: 'Neural Rendering skin detail' },
  neural_rendering_auto_mask: { label: 'Neural Rendering auto mask' },
  neural_rendering_preset: { label: 'Neural Rendering preset' },
  display_mode: { label: 'Display mode', description: 'Alt+Enter switches between them in game.' },
  gameDisplay: {
    label: 'Game display',
    description: 'If the chosen display is disconnected, the game opens on the primary display.',
  },
  aspectRatio: { label: 'Aspect ratio' },
  resolution: { label: 'Resolution', impact: { GPU: 3, VRAM: 2 } },
  ultrawide: {
    label: 'Ultrawide options (uw-options.ini)',
    description: 'Native display size with FOV/HUD options from uw-options.ini. Applies with Resolution set to Auto.',
  },
  noLetterbox: {
    label: 'Remove letterboxing',
    description: 'Removes the black bars at the top and bottom of cutscenes and the idle camera.',
  },
  vsync: {
    label: 'VSync',
    description: 'Matches frames to the display’s refresh rate to prevent tearing. Adds input latency.',
    impact: { Latency: 2 },
  },
  frame_rate: {
    label: 'Frame rate limit',
    description: 'A steady lower limit feels smoother than an unstable higher frame rate. 120 adds CPU load.',
    impact: { CPU: 2 },
  },
  frame_pacing: {
    label: 'Smooth frame pacing',
    description: 'Keeps frames evenly spaced when the game runs below the frame rate limit. May add a little input delay.',
    impact: { Latency: 1 },
  },
  gamma: { label: 'Gamma', description: 'Adjusts mid-tone brightness in SDR, from 0 to 30. Higher values look darker.' },
  hdr: { label: 'HDR', description: 'Turn on HDR in Windows display settings first.' },
  hdr_peak_brightness: {
    label: 'Peak brightness',
    description: 'Set to your display’s maximum brightness. Too high clips highlights to white.',
  },
  hdr_paper_white: { label: 'HUD brightness', description: 'Brightness of the HUD, menus and subtitles.' },
  hdr_black_level: {
    label: 'Black level',
    description: 'Lower for deeper blacks. Raise if dark areas lose detail.',
  },
  hdr_brightness: { label: 'Picture brightness', description: 'Overall picture brightness in HDR.' },
  perf_overlay: { label: 'Performance overlay' },
  panel_scale: { label: 'Performance overlay size' },
  menu_key: { label: 'Settings menu key' },
  first_person_key: { label: 'First-person key' },
  panel_key: { label: 'Performance overlay key' },
  perf_alerts: { label: 'Performance alerts' },
  hidePipelineBanner: {
    label: 'Shader progress bar',
    description: 'Shows progress while the game compiles shaders in the background.',
  },
  enabled: {
    label: 'Keyboard and mouse',
    description: 'Turn this off for controller-only play. After you restart the game, it ignores keyboard and mouse input and leaves the cursor free for other apps.',
  },
  nativeAim: {
    label: 'Raw mouse aim',
    description: 'Aims with direct mouse input, without controller-style acceleration.',
  },
  aimSensitivity: { label: 'Aim sensitivity' },
  sensitivity: {
    label: 'Weapon wheel sensitivity',
    description: 'Camera speed in menus and the weapon wheel, and when raw mouse aim is off.',
  },
  invertY: { label: 'Invert Y axis' },
  menuMouse: { label: 'Mouse cursor in menus', description: 'Click menus and drag the map with the mouse.' },
  wheelWeaponSwitch: { label: 'Scroll wheel switches weapons' },
  keybinds: { label: 'Key bindings' },
  buttons: { label: 'Controller buttons' },
  prompts: { label: 'Button icons', description: 'Which button icons the game shows.' },
  nativeActions: { label: 'Extra PC keys' },
  autoPadLayout: {
    label: 'Match controller layout',
    description: 'Keeps keyboard keys in step with the controller layout chosen in game.',
  },
  keyboardDriving: {
    label: 'Keyboard vehicle controls',
    description: 'PC-style controls for driving and flying.',
  },
  vehicleAutoCenter: {
    label: 'Vehicle camera auto-center',
    description:
      'Recenters the vehicle camera after you stop moving the mouse. Original uses the timing of the game. F8 toggles it in game.',
  },
  sprintMode: {
    label: 'Sprint input',
    description:
      'How the Sprint key is sent to the game. Match your in-game controller layout.',
  },
  dsInput: {
    label: 'PlayStation controller input',
    description: 'Auto works for most controllers. Choose SDL if yours isn’t detected.',
  },
  dsTriggers: {
    label: 'Adaptive triggers',
    description: 'DualSense trigger resistance. Strong matches the PS5 version.',
  },
  dsHaptics: {
    label: 'Haptic feedback',
    description: 'Detailed DualSense vibration. Requires a USB connection.',
  },
  dsLightbar: { label: 'Light bar', description: 'Game changes the color with what happens on screen.' },
  left_stick_sensitivity: {
    label: 'Left stick sensitivity',
    description: 'Below 100% also lowers the top movement speed.',
  },
  left_stick_curve: {
    label: 'Left stick response',
    description: 'Quadratic gives finer control near the center of the stick.',
  },
  right_stick_sensitivity: {
    label: 'Right stick sensitivity',
    description: 'Below 100% also lowers the top turn speed.',
  },
  right_stick_curve: {
    label: 'Right stick response',
    description: 'Quadratic gives finer control near the center of the stick.',
  },
  gameLanguage: { label: 'Game language' },
  skipIntro: { label: 'Skip intro videos' },
  first_person: {
    label: 'First-person view',
    description: 'Shows the character’s view everywhere, or only while you are in a vehicle. F7 turns it off and on.',
  },
  first_person_fov: { label: 'First-person field of view' },
  steadierSound: {
    label: 'Steadier sound',
    description: 'Decodes sound up to 150 ms ahead and uses Windows audio scheduling to reduce crackling. Custom settings take priority.',
  },
  weatherFix: {
    label: 'Dynamic weather fix',
    description: 'Try this if the weather stops changing. Turn it off for the hurricane mission or the mission may stop progressing.',
    tag: 'Beta',
  },
  rain_fix: {
    label: 'Rain fix override (F10)',
    description: 'The in-game F10 override is active. Reset it to use Rain fix above.',
  },
  rainFix: {
    label: 'Rain fix',
    description:
      'Restores missing rain in free roam. Mission weather is not changed. The F10 menu can change this in game.',
    tag: 'Beta',
  },
  ultimateEdition: { label: 'Ultimate Edition', description: 'Turn on if you own it.' },
  bonusPack: { label: 'Bonus content pack', description: 'Turn on if you own it.' },
  theme: { label: 'Theme' },
  autoMinimize: { label: 'While playing', description: 'The launcher comes back when you quit the game.' },
  rememberWindowState: { label: 'Remember window size' },
  gameDir: { label: 'Game', description: 'The folder with game_scarlett_master.exe.' },
  larpExe: { label: 'Octumbra core' },
  dataDir: { label: 'Saves and settings' },
  cacheDir: { label: 'Shader cache', description: 'Compiled shaders. Keep it on a fast SSD.' },
  bindings: {
    label: 'Key bindings file',
    description: 'Optional. Leave empty to use the bindings set in Controls.',
  },
  dlssPreset: {
    label: 'DLSS SR preset',
    description: 'Selects the DLSS AI model. Each preset trades sharpness against stability differently.',
  },
  dlssInt8: {
    label: 'DLSS SR INT8',
    description:
      'Runs DLSS upscaling faster on RTX 20 and 30 series, and enables DLSS Frame Generation there without the unlocker. Performance gains more speed, with a small loss in image quality.',
    impact: { GPU: 2 },
  },
  rrInt8: {
    label: 'DLSS RR INT8',
    description:
      'Runs Ray Reconstruction faster on RTX 20 and 30 series, always with preset F. Performance gains more speed, with a small loss in image quality.',
    impact: { GPU: 2 },
  },
  upscaler_sharpener: {
    label: 'Sharpening filter',
    description: 'RCAS looks most natural. CAS brings out fine detail. NIS sharpens edges hardest.',
  },
  frame_warp_reach: {
    label: 'Frame Warp reach',
    description: 'The most the camera can shift in one frame. Above 1.9° the screen edges can blur.',
  },
  scaling_mode: { label: 'Render scale', description: 'Render resolution when upscaling is TAAU.' },
  taa: { label: 'Temporal anti-aliasing', description: 'Smooths jagged edges by blending several frames.' },
  asyncCompute: {
    label: 'Async compute',
    description:
      'Runs some GPU work in parallel for a higher frame rate. Turn off if the graphics driver crashes.',
    impact: { GPU: 2 },
  },
  subrenderWorkers: {
    label: 'Rendering threads',
    description: 'How many CPU threads prepare frames for the GPU.',
    impact: { CPU: 3 },
  },
  prepareMode: {
    label: 'Shader preparation',
    description:
      'How many shaders Octumbra compiles before the game starts. Full prevents the most stutter. Fast starts sooner but stutters more.',
  },
  lazyPipelines: {
    label: 'Compile shaders on demand',
    description: 'Starts faster, but each new area stutters the first time you see it.',
  },
  gpuCrashDiagnostics: {
    label: 'GPU crash diagnostics',
    description: 'Records extra detail for crash reports. Slightly lowers the frame rate.',
  },
  gpuCrashAuto: {
    label: 'Crash details after a graphics failure',
    description: 'After a graphics failure, the next runs record light crash details. This stops after three clean runs.',
  },
  cardBudget: { label: 'VRAM limit', description: 'The most video memory the game may plan with. Windows can grant less.' },
  streamBudget: {
    label: 'Texture streaming budget',
    description: 'Above this, less important textures lose detail. The highest value sets no extra limit. Auto lowers it on cards under 10 GB.',
  },
  keptMipsMb: { label: 'Texture cache', description: 'Keeps textures that left the screen, so they return sooner. Auto follows the free video memory.' },
  dstorageCacheGb: {
    label: 'DirectStorage cache size',
    description: 'Disk space for decompressed game data, which speeds up loading.',
  },
  allowTearing: {
    label: 'Allow tearing',
    description:
      'With VSync off, shows frames as soon as they’re ready for the lowest latency. Needed for G-SYNC and FreeSync.',
  },
  sync_interval: {
    label: 'Sync interval',
    description: 'With VSync on, 2 shows a new frame every second refresh. This only sets the frame rate when the limit is off.',
  },
  directional_shadow_quality: { label: 'Sun shadows' },
  bvh_quality: { label: 'Ray-tracing detail' },
  lighting_quality: { label: 'Lighting' },
  subsurface_scatter_quality: { label: 'Light under the skin' },
  timecycle_quality: { label: 'Time of day' },
  lens_flares_screen_res_div_exponent: { label: 'Lens flare resolution' },
  directional_screen_space_shadow_quality: { label: 'On-screen sun shadows' },
  world_height_shadow_quality: { label: 'Terrain shadows' },
  shadow_alpha_shadow_quality: { label: 'See-through shadows' },
  shadow_alpha_tinted_shadows: { label: 'Tinted shadows' },
  water_simulation_quality: { label: 'Water movement' },
  water_surface_wave_sim_quality: { label: 'Surface waves' },
  water_tessellation_quality: { label: 'Water surface detail' },
  volumetrics_lighting_quality: { label: 'Fog lighting' },
  volumetrics_raymarch_resolution_unclamped: { label: 'Volumetrics raymarch resolution unclamped' },
  texture_streaming_quality: { label: 'Texture streaming' },
  max_tex_upgrades_per_frame: { label: 'Texture upgrades per frame' },
  manual_mip_bias: { label: 'Texture detail bias' },
  decal_quality: { label: 'Decals' },
  decoration_resolution_shift: { label: 'Decoration texture resolution' },
  ped_prop_max_texture_quality: { label: 'Accessory texture limit' },
  tessellation: { label: 'Surface detail' },
  deepsurface_quality: { label: 'Snow, mud and sand' },
  tree_tessellation_enabled: { label: 'Extra tree geometry' },
  imposter_quality: { label: 'Distant stand-ins' },
  small_cull_threshold: { label: 'Small cull threshold' },
  hair_simulation_quality: { label: 'Hair movement' },
  global_illumination_quality: { label: 'Global illumination' },
  reflection_quality: { label: 'Reflections' },
  mirror_quality: { label: 'Mirrors' },
  particle_quality: { label: 'Particles' },
  tree_quality: { label: 'Trees' },
  lod_scale: { label: 'Object distance' },
  local_shadow_quality: { label: 'Local light shadows' },
  mfgUnlocker: { label: 'Frame generation unlocker DLL' },
  shaderReplace: { label: 'Shader replacements folder' },
  extraVariables: {
    label: 'Extra variables',
    description:
      'For testing. Passes LARP_ variables to the game, separated by semicolons. They win over the same ones in Windows. What the launcher sets itself cannot be set here.',
  },
  driverProfile: {
    label: 'NVIDIA driver profile',
    description:
      'Writes Octumbra’s recommended shader settings to the NVIDIA driver. Windows asks for administrator approval.',
  },
}
