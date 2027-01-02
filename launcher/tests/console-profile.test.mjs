import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, modules, statements } from './launcher-source.mjs'
import { launchFields, outputSize, parentOf, segmentedTitleControls } from '../src/controls.ts'

const source = modules.find(m => m.fileName === 'console-profile.ts')
const names = ['olderRtx', 'rrStarts', 'rrInt8Usable', 'rrInt8Active', 'int8Loaded', 'runtimeInstallStatus', 'runtimePercent', 'drawRuntimeProgress', 'frameGenProvider', 'warnNeuralRendering', 'launchHook', 'selectedLaunchHook', 'unlockerRelevant', 'selectedFrameGenProvider', 'neuralRenderingWarning', 'settingValue', 'dlssFgStackState', 'graphicsSummary',
  'frameGenerationOptions', 'frameGeneratorNotes', 'selectedRuntimes', 'runtimePlan', 'vendor', 'isTitleModified',
  'renderConsoleProfileControl', 'renderChoices', 'renderSegmentedHtml', 'renderLaunchFieldRow', 'fields',
  'displayChoice', 'isAutoDefault', 'titleLevel', 'consoleColumn', 'resetValue', 'isSeriesS', 'defaultChoiceLabel', 'renderDlssRuntimeCallouts', 'defaultResolutionLabel', 'formatChoiceLabel', 'cardChoice']
const nodes = [
  ...source.statements.filter(node => !ts.isImportDeclaration(node)),
  ...statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text) ||
    ts.isVariableStatement(node) && ['TITLE_CASE', 'customHint'].includes(node.declarationList.declarations[0].name.getText())),
]
const script = launcherScript(nodes.map(node => node.getText().replace(/^export /, '')).join('\n'))
const title = readFileSync(new URL('../../crates/larp-game/src/settings.rs', import.meta.url), 'utf8')
const advanced = [...title.matchAll(/engine_field\("([^"]+)".*/g), ...title.matchAll(/key: "([^"]+)",\s*page: Page::Engine/g)]
const levels = Object.fromEntries([...title.split('CONSOLE_LEVELS:')[1].split('];')[0]
  .matchAll(/\("(\w+)", \["([^"]+)", "([^"]+)", "([^"]+)"\]\)/g)].map(([, key, ...row]) => [key, row]))
const column = { 'series-s': 0, 'series-x': 1, 'ps5-pro': 2 }
const t = (text, ...args) => text.replace(/\{(\d+)\}/g, (_, i) => args[i])

function fixture(arch = 'ampere') {
  const app = {
    parentOf,
    config: { launch: { console: 'series-s', resolution: 'default',
      useMfgUnlocker: false, dlssInt8: 'off' }, paths: { dataDir: 'data', larpExe: 'test' } },
    settingsLoaded: true, hardwarePending: false, hardware: { arch, vramBytes: 12 * 2 ** 30, displayWidth: 1920, displayHeight: 1080 },
    definitions: new Map(advanced.map(([, key]) => [key, { key, advanced: true, consoleLevels: levels[key], startChoice: levels[key][2] }])),
    values: { frame_rate: '40', motion_blur_strength: '5', depth_of_field: 'off', hdr: 'on', gamma: '10', panel_scale: '75%' },
    hdrSliderFields: [], writes: [], pendingSettingWrites: {}, packages: [], runtimesChecked: true,
    listSeparator: () => ', ', esc: String, icons: {}, launchFields, consoleField: launchFields.find(f => f.key === 'console'),
    isLaunchModified: () => false, defaultUpscalerMode: 'ultra quality', outputSize, segmentedTitleControls,
    isNvidiaGpu: () => arch !== 'rdna3', isBusyProcess: () => false, getFieldDimState: () => ({ disabled: false }),
    compactGpuName: String, renderResolutionSelectHtml: () => app.defaultResolutionLabel(),
    refreshSettingsViewPreservingFocus() {}, saveConfig: async () => {},
    flushSettingWrites() { app.writes.push(app.pendingSettingWrites); app.pendingSettingWrites = {} },
  }
  runInNewContext(script, app)
  return app
}

test('each console sets every engine tweak to its own level and nothing else, on both vendors', () => {
  assert.equal(advanced.length, 62)
  for (const arch of ['blackwell', 'rdna3']) {
    const app = fixture(arch)
    app.packages = [{ id: 'streamline', status: 'Verified' }]
    const personal = { ...app.values }
    for (const id of ['ps5-pro', 'series-x', 'series-s', 'ps5-pro']) {
      app.applyConsoleProfile(id)
      assert.equal(app.activeConsoleProfile(), id)
      assert.equal(app.config.launch.console, id === 'series-s' ? 'series-s' : 'series-x')
      const written = app.writes.at(-1)
      assert.equal(app.values.upscaler_mode, undefined)
      assert.deepEqual(Object.keys(written).sort(), Object.keys(levels).sort())
      for (const [key, value] of Object.entries(written)) assert.equal(value, levels[key][column[id]], key)
      for (const [key, value] of Object.entries(personal)) assert.equal(app.values[key], value, key)
      assert.equal(app.engineOverrides().length, 0)
    }
    assert.match(app.graphicsSummary(), /^PS5 Pro/)
  }
})

test('a tweak counts as changed when it is not what Octumbra comes with, on each console', () => {
  const app = fixture()
  const changed = { 'ps5-pro': () => false, 'series-x': row => row[1] !== row[2], 'series-s': row => row[0] !== row[2] }
  for (const [id, differs] of Object.entries(changed)) {
    app.applyConsoleProfile(id)
    const expected = Object.keys(levels).filter(key => differs(levels[key]))
    assert.deepEqual(Array.from(app.changedTweaks()).sort(), expected.sort(), id)
    assert.equal(app.engineOverrides().length, 0)
  }
  app.resetEngineOverrides()
  for (const [key, row] of Object.entries(levels)) assert.equal(app.values[key], row[2], key)
})

test('only PS5 Pro traces sun and lamp shadows', () => {
  for (const key of ['rt_directional_shadows', 'rt_local_shadows']) assert.deepEqual(levels[key], ['low', 'low', 'medium'])
  assert.deepEqual(levels.rt_lod_light_shadows, ['off', 'off', 'on'])
})

test('a tweak that is not in the file shows the level of the console and is never written as default', () => {
  const app = fixture()
  assert.equal(app.settingValue('rt_directional_shadows_outlines'), 'on')
  app.values.rt_directional_shadows_outlines = 'off'
  for (const console of ['series-s', 'series-x']) {
    app.config.launch.console = console
    for (const [key, row] of Object.entries(levels)) assert.equal(app.settingValue(key), row[column[console]], key)
    assert.equal(app.activeConsoleProfile(), console)
    assert.equal(app.engineOverrides().length, 0)
  }
  app.values.bvh_quality = 'low'
  app.applyConsoleProfile('ps5-pro')
  app.undoConsole()
  assert.equal(app.values.bvh_quality, 'low')
  for (const write of app.writes) {
    for (const key of Object.keys(levels)) assert.notEqual(write[key], 'default', key)
  }
})

test('undo keeps a tweak that was changed after the console choice', () => {
  const app = fixture()
  app.applyConsoleProfile('ps5-pro')
  app.values.bvh_quality = 'low'
  app.undoConsole()
  assert.equal(app.values.bvh_quality, 'low')
  assert.equal(app.config.launch.console, 'series-s')
  assert.equal(app.settingValue('rt_directional_shadows'), levels.rt_directional_shadows[0])
})

test('a console choice keeps the player settings and the size that Auto gave', () => {
  const player = { ray_reconstruction: 'off', raw_reflections: 'off', reflex: 'off',
    texture_cut_nearest: 'standard', vignette: '20%', yellow_tint: '70%', motion_blur_strength: '0', draw_scale: '92%' }
  const app = fixture()
  Object.assign(app.values, player)
  Object.assign(app.hardware, { displayWidth: 3840, displayHeight: 2160 })
  for (const id of ['series-x', 'ps5-pro', 'series-s', 'ps5-pro', 'series-x']) {
    app.applyConsoleProfile(id)
    assert.equal(app.activeConsoleProfile(), id)
    assert.equal(app.config.launch.resolution, '2560x1440')
    for (const [key, value] of Object.entries(player)) assert.equal(app.values[key], value, key)
  }
  const once = fixture()
  Object.assign(once.hardware, { displayWidth: 3840, displayHeight: 2160 })
  once.applyConsoleProfile('series-x')
  once.undoConsole()
  assert.equal(once.config.launch.resolution, 'default')
  assert.equal(once.settingValue('upscaler_mode'), 'default')
})

test('a changed PS5 Pro is called Custom, resets to PS5 Pro and Undo brings the tweaks back', () => {
  const app = fixture()
  app.applyConsoleProfile('ps5-pro')
  assert.match(app.graphicsSummary(), /^PS5 Pro, /)
  const custom = { directional_shadow_quality: 'high', local_shadow_quality: 'high', lighting_quality: 'low', bvh_quality: 'high' }
  Object.assign(app.values, custom)
  assert.match(app.graphicsSummary(), /^Custom, /)
  assert.equal(app.activeConsoleProfile(), 'ps5-pro')
  assert.deepEqual(Array.from(app.engineOverrides()).sort(), Object.keys(custom).sort())
  app.applyConsoleProfile('series-x')
  assert.equal(app.values.lighting_quality, 'medium')
  app.undoConsole()
  assert.equal(app.activeConsoleProfile(), 'ps5-pro')
  for (const [key, value] of Object.entries(custom)) assert.equal(app.values[key], value, key)
})

test('Radeon runs FSR for imported DLSS generation, limits it to 2× and keeps the saved preference', () => {
  const app = fixture('rdna3')
  app.hardware.vendorId = 0x1002
  app.packages = ['fsr', 'streamline', 'mfg'].map(id => ({ id, status: 'Missing' }))
  Object.assign(app.values, { frame_generator: 'dlss', frame_generation: '4x', upscaler: 'off' })
  assert.equal(app.settingValue('frame_generator'), 'fsr')
  assert.equal(app.isTitleModified('frame_generator'), true)
  const options = app.frameGenerationOptions()
  assert.deepEqual(options.filter(o => o.disabled).map(o => o.value), ['3x', '4x'])
  const render = (key, choices) => app.renderSegmentedHtml('setting', key, app.settingValue(key), choices)
  assert.match(render('frame_generation', options), /data-seg-value="2x"\s+aria-checked="true"/)
  assert.match(render('frame_generator', segmentedTitleControls.frame_generator), /data-seg-value="fsr"\s+aria-checked="true"/)
  assert.deepEqual(Array.from(app.selectedRuntimes().recommended, pkg => pkg.id), ['fsr'])
  assert.match(app.frameGeneratorNotes('frame_generator').info[0], /FSR Frame Generation supports 2× only/)
  assert.equal(app.selectedFrameGenProvider(), 'none')
  app.applyConsoleProfile('ps5-pro')
  app.undoConsole()
  assert.equal(app.values.frame_generator, 'dlss')
  assert.equal(app.values.frame_generation, '4x')
})

test('Play warns about a manual DLSS conflict before launch and clears it at native 2x', () => {
  const app = fixture('ada')
  Object.assign(app.values, { neural_rendering: 'on', frame_generation: '3x' })
  assert.match(app.neuralRenderingWarning(), /role="note".*openNR.*GPU hang/s)
  app.values.frame_generation = '2x'
  app.config.launch.useMfgUnlocker = true
  assert.doesNotMatch(app.neuralRenderingWarning(), /openNR/)
})

test('the console row offers all three choices on every card and one Undo per data folder', () => {
  const app = fixture()
  const html = app.fields(['console'])
  assert.match(html, /Console profile/)
  assert.match(app.defaultResolutionLabel(), /Auto \(1920×1080\)/)
  Object.assign(app.hardware, { displayWidth: 3840, displayHeight: 1600 })
  app.config.launch.ultrawide = true
  assert.match(app.defaultResolutionLabel(), /Auto \(3840×1600\)/)
  app.config.launch.ultrawide = false
  assert.doesNotMatch(app.defaultResolutionLabel(), /3840×1600/)
  Object.assign(app.hardware, { displayWidth: 1920, displayHeight: 1080 })
  const choices = [...html.matchAll(/data-seg-key="console" data-seg-value="([^"]+)"/g)].map(m => m[1])
  assert.deepEqual(choices, ['series-s', 'series-x', 'ps5-pro'])
  assert.deepEqual(segmentedTitleControls.frame_generation.map(o => o.value), ['off', '2x', '3x', '4x'])
  assert.deepEqual(segmentedTitleControls.frame_rate.map(o => o.value), ['20', '30', '40', '60', '120'])
  app.hardware.vramBytes = 8 * 2 ** 30
  app.applyConsoleProfile('ps5-pro')
  assert.match(app.fields(['console']), /data-seg-value="ps5-pro"\s+aria-checked="true".*undo-console/s)
  app.config.paths.dataDir = 'other'
  assert.doesNotMatch(app.fields(['console']), /undo-console/)
  app.undoConsole()
  assert.equal(app.activeConsoleProfile(), 'ps5-pro')
  app.config.paths.dataDir = 'data'
  app.values.frame_rate = '60'
  app.undoConsole()
  app.undoConsole()
  assert.equal(app.writes.length, 2)
  assert.equal(app.activeConsoleProfile(), 'series-s')
  assert.equal(app.values.frame_rate, '60')
})

test('INT8 install is offered once when DLSS uses it for both upscaling and frame generation', () => {
  const app = fixture('ampere')
  app.config.launch.dlssInt8 = 'auto-precision'
  app.packages = [{ id: 'dlss-int8', status: 'Missing' }]
  assert.match(app.renderDlssRuntimeCallouts(), /data-runtime="dlss-int8"/)
  app.values.frame_generation = '2x'
  assert.equal(app.renderDlssRuntimeCallouts(), '')
  assert.ok(app.dlssFgStackState().missingIds.includes('dlss-int8'))
  app.values.frame_generator = 'fsr'
  assert.match(app.renderDlssRuntimeCallouts(), /data-runtime="dlss-int8"/)
})

test('the Frame Warp install offer follows the active generator and upscaler', () => {
  const app = fixture()
  app.hardware.vendorId = 0x10de
  app.packages = [{ id: 'dlss-latewarp', status: 'Missing' }]
  Object.assign(app.values, { frame_warp: 'on', upscaler: 'dlss', frame_generation: '2x', frame_generator: 'fsr' })
  assert.equal(app.renderDlssRuntimeCallouts(), '')
  app.values.frame_generator = 'dlss'
  assert.match(app.renderDlssRuntimeCallouts(), /data-runtime="dlss-latewarp"/)
  app.values.upscaler = 'off'
  assert.equal(app.renderDlssRuntimeCallouts(), '')
})

test('the engine reset keeps curated Pro controls and targeted runtime installs track the GPU', () => {
  for (const arch of ['blackwell', 'ada']) {
    const app = fixture(arch)
    app.hardware.vendorId = 0x10de
    app.applyConsoleProfile('ps5-pro')
    app.values.manual_mip_bias = '-1'
    app.applyConsoleProfile('ps5-pro')
    assert.equal(app.engineOverrides().length, 0)
    app.values.lod_scale = '2'
    assert.equal(app.engineOverrides().length, 1)
    app.resetEngineOverrides()
    assert.equal(app.activeConsoleProfile(), 'ps5-pro')
    app.values.neural_rendering = 'on'
    app.values.frame_warp = 'on'
    app.packages = ['dlss-nr', 'dlss-nr-compat', 'dlss-latewarp'].map(id => ({ id, status: 'Missing' }))
    const html = app.renderDlssRuntimeCallouts()
    assert.match(html, /Install Neural Rendering/)
    assert.doesNotMatch(html, /DLSS 5/)
    assert.ok(html.includes('data-runtime="' + (arch === 'blackwell' ? 'dlss-nr' : 'dlss-nr-compat') + '"'))
    assert.equal(html.match(/data-runtime=/g).length, 2)
    assert.match(html, /data-runtime="dlss-latewarp"/)
    for (const pkg of app.packages) pkg.status = 'Verified'
    assert.equal(app.renderDlssRuntimeCallouts(), '')
  }
})

test('Graphics distinguishes queued, installing and manual DLSS and updates only the progress text', () => {
  const s = fixture()
  s.tab = 'Settings'
  s.packages = [{ id: 'dlss', status: 'Missing' }]
  s.runtimeAuto = { manages: () => true, queuedIds: [] }
  assert.equal(s.renderDlssRuntimeCallouts(), '')
  s.runtimeAuto.queuedIds.push('dlss')
  s.runtimeProgress = { id: 'sdl', bytes: 4, total: 5 }
  assert.match(s.renderDlssRuntimeCallouts(), /Installing DLSS…/)
  assert.doesNotMatch(s.renderDlssRuntimeCallouts(), /button|80%/)
  s.runtimeProgress = { id: 'dlss', bytes: 52, total: 100 }
  assert.match(s.renderDlssRuntimeCallouts(), /data-runtime-percent="dlss">52%/)
  const slot = { dataset: { runtimePercent: 'dlss' } }
  s.document = { querySelectorAll: () => [slot] }
  s.runtimeProgress.bytes = 73
  s.drawRuntimeProgress()
  assert.equal(slot.textContent, '73%')
  s.runtimeProgress = undefined
  s.runtimeAuto = { manages: () => false, queuedIds: [] }
  assert.match(s.renderDlssRuntimeCallouts(), /data-runtime="dlss"/)
})

