import { controllerGroups, keybindGroups, neuralRenderingFields, settingsTabs } from '../../controls'
import type { SettingsTab } from '../../types'

export type Section = { id: SettingsTab; label: string; keys: string[] }

export const parents: Partial<Record<SettingsTab, SettingsTab>> = {
  keybinds: 'controls', buttons: 'controls',
}

export type Group = [string, string[]]
export const groups: Partial<Record<SettingsTab, Group[]>> = {
  graphics: [
    ['Image quality', ['upscaler', 'upscaler_mode', 'upscaler_sharpener', 'upscaler_sharpening', 'dlssPreset', 'ray_reconstruction', 'raw_reflections', 'rrPreset']],
    ['Frame generation', ['frame_generation', 'frame_generator', 'useMfgUnlocker']],
    ['Input delay', ['reflex', 'frame_warp']],
    ['Detail', ['texture_detail', 'texture_cut', 'texture_cut_nearest', 'texture_cut_near', 'texture_cut_middle', 'texture_cut_farther', 'texture_cut_far', 'texture_sharpness', 'anisotropic_filtering', 'draw_scale', 'crowd_density', 'traffic_density']],
    ['Enhancements', ['directional_shadows_smoothing', 'rt_local_shadows_smoothing', 'fog_smoothing']],
    ['Effects', ['motion_blur_strength', 'depth_of_field', 'dark_edges', 'vignette', 'aim_vignette', 'yellow_tint', 'bloom', 'lens_flares', 'heat_haze', 'lens_distortion', 'film_grain']],
    ['Experimental', ['small_geometry_blocks', ...neuralRenderingFields]],
  ],
  display: [
    ['Screen', ['display_mode', 'gameDisplay', 'aspectRatio', 'resolution', 'ultrawide', 'noLetterbox', 'vsync', 'frame_rate', 'frame_pacing']],
    ['Brightness and HDR', ['gamma', 'hdr', 'hdr_peak_brightness', 'hdr_paper_white', 'hdr_black_level', 'hdr_brightness']],
    ['Overlays', ['perf_overlay', 'panel_scale', 'panel_key', 'perf_alerts', 'menu_key', 'first_person_key', 'hidePipelineBanner']],
  ],
  controls: [
    ['General', ['enabled']],
    ['Mouse', ['nativeAim', 'aimSensitivity', 'sensitivity', 'invertY', 'menuMouse', 'wheelWeaponSwitch']],
    ['Keyboard', ['keybinds', 'prompts', 'nativeActions', 'aircraftBumperYaw', 'aircraftTenkeyless', 'autoPadLayout', 'keyboardDriving', 'vehicleAutoCenter', 'gasRiseMs', 'sprintMode']],
    ['DualSense', ['controller_connection', 'controller_vibration_strength', 'controller_haptics_boost', 'controller_trigger_strength', 'controller_trigger_aim', 'controller_trigger_shoot', 'controller_trigger_brake', 'controller_trigger_gas', 'controller_trigger_stiffness']],
    ['Sound and light', ['controller_speaker', 'controller_speaker_volume', 'controller_mute_button', 'controller_speaker_phone', 'controller_cop_scanner', 'controller_light_bar', 'controller_light_bar_color', 'controller_light_bar_first', 'controller_light_bar_second', 'controller_wanted_stars']],
    ['Touchpad', ['controller_touchpad', 'controller_touchpad_sensitivity', 'controller_touchpad_invert', 'controller_swipe_up', 'controller_swipe_up_hold', 'controller_swipe_down', 'controller_swipe_down_hold', 'controller_swipe_left', 'controller_swipe_left_hold', 'controller_swipe_right', 'controller_swipe_right_hold']],
    ['Controller', ['buttons', 'dsInput', 'dsTriggers', 'dsTriggerStrength', 'dsHaptics', 'dsLightbar', 'left_stick_sensitivity', 'left_stick_curve', 'right_stick_sensitivity', 'right_stick_curve']],
  ],
  buttons: controllerGroups.map(({ label, keys }): Group => [label, keys]),
  game: [
    ['General', ['gameLanguage', 'skipIntro', 'faster_startup', 'map_zoom_out', 'map_zoom_in']],
    ['Camera', ['first_person', 'first_person_fov']],
    ['Fixes', ['steadierSound', 'weatherFix', 'rainFix', 'rain_fix']],
    ['Owned content', ['ultimateEdition', 'bonusPack']],
  ],
  launcher: [
    ['Appearance', ['theme']],
    ['Behavior', ['autoMinimize', 'autoRuntimes', 'rememberWindowState']],
    ['Folders', ['gameDir', 'larpExe', 'dataDir', 'cacheDir', 'bindings']],
  ],
  advanced: [
    ['Rendering', ['dlssInt8', 'rrInt8', 'frame_warp_reach', 'scaling_mode', 'taa']],
    ['Performance', ['asyncCompute', 'subrenderWorkers', 'prepareMode', 'lazyPipelines', 'gpuCrashDiagnostics', 'gpuCrashAuto']],
    ['Memory', ['cardBudget', 'streamBudget', 'keptMipsMb', 'dstorageCacheGb']],
    ['Presentation', ['allowTearing', 'sync_interval']],
    ['Overrides', ['mfgUnlocker', 'shaderReplace', 'driverProfile', 'extraVariables']],
  ],
}

// Every engine override that changes something, in the order PC players know. The rest stay out of the menus.
export const engineGroups: Group[] = [
  ['Motion blur', ['motion_blur_scale', 'motion_blur_limit']],
  ['Ray tracing', ['rt_directional_shadows', 'rt_directional_shadows_outlines', 'rt_local_shadows', 'rt_lod_light_shadows', 'rt_dynamic_shadows', 'bvh_quality']],
  ['Lighting', ['lighting_quality', 'global_illumination_quality', 'alpha_transmission', 'subsurface_scatter_quality', 'timecycle_quality', 'lens_flares_screen_res_div_exponent']],
  ['Shadows', ['directional_shadow_quality', 'local_shadow_quality', 'shadow_soft_shadows', 'directional_screen_space_shadow_quality', 'world_height_shadow_quality', 'shadow_grass_shadows', 'shadow_particle_shadows', 'shadow_alpha_shadow_quality', 'shadow_alpha_tinted_shadows']],
  ['Reflections and water', ['reflection_quality', 'mirror_quality', 'water_simulation_quality', 'water_surface_wave_sim_quality', 'water_tessellation_quality']],
  ['Volumetrics and particles', ['volumetrics_lighting_quality', 'volumetrics_raymarch_resolution_unclamped', 'particle_quality']],
  ['Textures', ['texture_streaming_quality', 'max_tex_upgrades_per_frame', 'manual_mip_bias', 'decal_quality', 'decoration_resolution_shift', 'ped_prop_max_texture_quality', 'tex_lod_scale_global', 'tex_lod_scale_mat_high', 'tex_lod_scale_mat_med', 'tex_lod_scale_mat_low', 'tex_lod_scale_buildings', 'tex_lod_scale_objects', 'tex_lod_scale_hd', 'tex_lod_scale_orphan_hd', 'tex_lod_scale_lod', 'tex_lod_scale_slod1', 'tex_lod_scale_slod2', 'tex_lod_scale_slod3', 'tex_lod_scale_slod4']],
  ['Geometry and distance', ['tessellation', 'deepsurface_quality', 'tree_quality', 'tree_tessellation_enabled', 'imposter_quality', 'lod_scale', 'small_cull_threshold']],
  ['Characters and vehicles', ['hair_simulation_quality', 'hair_gpu_memory_budget', 'vehicle_hd_count', 'vehicle_lod_bias', 'damage_models_enabled']],
]

export function settingsSections(): Section[] {
  const sections = settingsTabs.map(tab => {
    const keys = groups[tab.id]!.flatMap(([, keys]) => keys)
    if (tab.id === 'advanced') keys.push('console', ...engineGroups.flatMap(([, keys]) => keys))
    return { ...tab, keys }
  })
  return [...sections,
    { id: 'keybinds', label: 'Key bindings', keys: keybindGroups.flatMap(group => group.actions.map(action => action.key)) },
    { id: 'buttons', label: 'Controller buttons', keys: controllerGroups.flatMap(group => group.keys) },
  ]
}

// Only When::Start settings must wait for another launch. When::Reset
// settings can also take effect when the game recreates its renderer.
export const startOnly = new Set([
  'resolution', 'hdr', 'depth_of_field', 'reflection_quality', 'rt_local_shadows', 'rt_directional_shadows', 'manual_mip_bias', 'hair_gpu_memory_budget', 'shadow_alpha_shadow_quality', 'volumetrics_raymarch_resolution_unclamped', 'enabled', 'prompts', 'texture_sharpness',
  'anisotropic_filtering', 'raw_reflections', 'small_geometry_blocks',
  'faster_startup', 'map_zoom_out', 'map_zoom_in',
])
