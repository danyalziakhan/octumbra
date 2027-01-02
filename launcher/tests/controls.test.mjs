import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, modules, statements } from './launcher-source.mjs'
import {
  upscalingTabFields, titleSwitchOff, decorationResolution,
  launchFields, pathFields, dualsenseFields, advancedEngineFields, friendlyDescriptions, allowsNative, defaultUpscalerMode, renderDimensions, segmentedTitleControls,
  autoStreamBudget, memorySlider, memorySliders, memorySteps,
  runtimeHighlights, keybindGroups, sprintModeOptions, promptStyleOptions, autoCenterOptions, hdrSliderFields, percentageKeys, autoPadLayoutControl, pathsReady,
  gasRampChoices, nearestGasRamp, parentOf,
} from '../src/controls.ts'
import { bindingConflicts } from '../src/pages/settings/bindings.ts'
import { settingCopy } from '../src/pages/settings/copy.ts'
import { ShaderStats } from '../src/shaderStats.ts'

// Resolve the extensionless imports that Vite normally handles.
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier.startsWith('.') && !specifier.endsWith('.ts') ? specifier + '.ts' : specifier, context)
  },
})
const { engineGroups, groups } = await import('../src/pages/settings/sections.ts')
const { esc, renderChoices, renderSwitch } = await import('../src/ui.ts')
const read = file => readFileSync(new URL(file, import.meta.url), 'utf8')

test('a start stopped by old shader files names the folder in use and the way back', () => {
  const refine = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'refineFailureNotice')
  const state = {
    config: { paths: { shaderReplace: 'F:/old/shader-replace' } }, setupChecks: [], isBulkSetupFix: () => false,
    larpRootDir: () => 'F:\\new', shaderFolderIssue: () => state.issue, issue: { fix: 'Use bundled shaders' },
  }
  runInNewContext(launcherScript(refine.getText()), state)
  const message = 'Incompatible lighting-tile shaders: pre-v0.9.0 shaders use an 8-bit tile layout.'
  const show = () => state.refineFailureNotice({ kind: 'play', message, startupError: null })
  assert.ok(show().text.endsWith('Shader folder in use: F:/old/shader-replace'))
  assert.equal(show().actions[0].action, 'setup-shader-folder')
  // Without a verified bundled pack the button would lead to the same error.
  state.issue = undefined
  assert.equal(show().actions[0].action, 'notice-open-setup')
  state.config.paths.shaderReplace = ''
  assert.ok(show().text.endsWith('Shader folder in use: F:\\new\\shader-replace'))
  assert.deepEqual(show().actions.map(a => a.action).join(), 'open-logs')
})

test('Game Default labels only the upscaler and preserves the saved off value', () => {
  const button = key => segmentedTitleControls[key].find(option => option.value === 'off')
  assert.equal(button('upscaler').label, 'Game Default (TAAU)')
  assert.equal(button('reflex').label, 'Off')
  assert.equal(renderDimensions('series-s', 'default', 'native', button('upscaler').value, true), '')
})

test('DLSS sharpener keeps RCAS as default and selects NIS', async () => {
  const key = 'upscaler_sharpener'
  const options = segmentedTitleControls[key]
  assert.deepEqual(options.map(o => [o.value, o.label]), [['rcas', 'RCAS'], ['cas', 'CAS'], ['nis', 'NIS']])
  const hint = friendlyDescriptions[key]
  for (const { label } of options) assert.ok(hint.includes(label))
  for (const current of ['default', 'rcas', 'cas', 'nis']) {
    const html = renderChoices('setting', key, 'Sharpener', current, options)
    const checked = [...html.matchAll(/data-seg-value="([^"]+)"\s+aria-checked="true"/g)]
    assert.deepEqual(checked.map(m => m[1]), [current === 'default' ? 'rcas' : current])
  }
})

test('FSR offers NIS on Radeon and RTX without changing the saved DLSS filter', () => {
  const key = 'upscaler_sharpener'
  const names = ['renderSegmentedHtml', 'getFieldDimState']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const values = { upscaler: 'fsr', upscaler_sharpening: '0.5' }
  const context = {
    config: { launch: {} }, definitions: new Map(),
    settingValue: key => values[key], hdrSliderFields, renderChoices,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), context)
  for (const nvidia of [false, true]) {
    context.isNvidiaGpu = () => nvidia
    for (const up of ['fsr', 'default', 'off', 'xess']) {
      values.upscaler = up
      assert.equal(context.getFieldDimState(key).disabled, ['off', 'xess'].includes(up))
      const render = value => context.renderSegmentedHtml('setting', key, value, segmentedTitleControls[key])
      assert.match(render('nis'), /data-seg-value="nis"\s+aria-checked="true"/)
      if (up === 'fsr' || !nvidia) {
        assert.doesNotMatch(render('cas'), /data-seg-value="cas"/)
        assert.match(render('cas'), /data-seg-value="rcas"\s+aria-checked="true"/)
      }
    }
  }
  values.upscaler = 'dlss'
  assert.match(context.renderSegmentedHtml('setting', key, 'cas', segmentedTitleControls[key]), /data-seg-value="cas"\s+aria-checked="true"/)
  values.upscaler_sharpening = 'off'
  assert.ok(context.getFieldDimState(key).disabled)
})

test('smoother local shadows are dimmed while the ray-traced ones are on Low, and sharpness starts at Off', () => {
  const names = ['getFieldDimState', 'formatSliderReadout']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const values = {}
  const context = {
    config: { launch: {} }, definitions: new Map(), settingValue: key => values[key], hdrSliderFields, percentageKeys, isNvidiaGpu: () => true,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), context)
  for (const [shadows, key] of [
    ['rt_local_shadows', 'rt_local_shadows_smoothing'],
    ['rt_directional_shadows', 'rt_directional_shadows_outlines'],
  ]) {
    for (const [level, disabled] of [['low', true], ['medium', false]]) {
      values[shadows] = level
      const state = context.getFieldDimState(key)
      assert.equal(state.disabled, disabled)
      assert.equal(Boolean(state.offHint), disabled)
    }
  }
  for (const [value, text, isDefault] of [['off', 'Off', true], ['default', 'Off', true], ['0.2', '0.2', false]]) {
    const readout = context.formatSliderReadout('upscaler_sharpening', value)
    assert.deepEqual([readout.text, readout.isDefault], [text, isDefault])
  }
})

test('Series S native mode matches supported DLSS output sizes', () => {
  for (const mode of ['dlss', 'default']) {
    for (const size of ['default', '1280x720', '1280x800', '1664x936', '1680x1050', '1920x1080', '1920x1200', '2560x1440']) assert.ok(allowsNative('series-s', size, mode, true))
    for (const size of ['2560x1600', '3440x1440', '3840x2160', '3840x2400', 'unknown']) assert.ok(!allowsNative('series-s', size, mode, true))
  }
  for (const mode of ['fsr', 'xess', 'off']) assert.ok(!allowsNative('series-s', '1280x720', mode, true))
  assert.ok(!allowsNative('series-s', '1280x720', 'default', false))
  assert.ok(allowsNative('series-x', '3840x2160', 'dlss', true))
})

test('DLSS preview follows the output resolution on both profiles', () => {
  for (const profile of ['series-s', 'series-x']) {
    for (const [mode, size] of Object.entries({
      native: '1920×1080', 'ultra quality': '1472×832', quality: '1280×720',
      balanced: '1120×624', performance: '960×544', 'ultra performance': '640×368',
    })) assert.equal(renderDimensions(profile, '1920x1080', mode, 'dlss', true), size)
  }
  assert.equal(renderDimensions('series-s', '3440x1440', 'balanced', 'dlss', true), '2000×832')
  assert.equal(renderDimensions('series-s', '3440x1440', 'native', 'dlss', true), '2288×960')
  assert.equal(renderDimensions('series-x', '3440x1440', 'native', 'dlss', true), '3440×1440')
  assert.equal(renderDimensions('series-x', '3440x1440', 'performance', 'dlss', true), '1728×720')
  assert.equal(renderDimensions('series-s', '2560x1440', 'balanced', 'dlss', true), '1488×832')
  assert.equal(renderDimensions('series-s', 'default', 'native', 'default', true), '1920×1080')
  assert.equal(renderDimensions('series-s', '2560x1440', 'quality', 'dlss', true), '1712×960')
  assert.equal(renderDimensions('series-s', '3840x2160', 'native', 'dlss', true), '2560×1440')
  assert.equal(renderDimensions('series-x', 'default', 'native', 'dlss', true), '3840×2160')
  assert.equal(renderDimensions('series-s', 'default', 'performance', 'fsr', true), '960×544')
  assert.equal(renderDimensions('series-s', 'default', 'performance', 'off', true), '')
})

test('Auto with Ultrawide previews the native display size and its Series S native limit', () => {
  const wide = { displayWidth: 3840, displayHeight: 1600 }
  const preview = (profile, mode, display, ultrawide) => renderDimensions(profile, 'default', mode, 'dlss', true, display, ultrawide)
  assert.equal(preview('series-x', 'native', wide, true), '3840×1600')
  assert.equal(preview('series-x', 'performance', wide, true), '1920×800')
  assert.equal(preview('series-x', 'native', wide, false), '3440×1440')
  assert.equal(preview('series-x', 'native', { displayWidth: 5120, displayHeight: 2160 }, true), '5120×2160')
  assert.ok(allowsNative('series-s', 'default', 'dlss', true, wide, false))
  assert.ok(!allowsNative('series-s', 'default', 'dlss', true, wide, true))
  assert.ok(allowsNative('series-s', 'default', 'dlss', true, { displayWidth: 1920, displayHeight: 1080 }, true))
  assert.equal(preview('series-s', 'native', wide, true), preview('series-s', 'quality', wide, true))
})

test('Auto is Ultra Quality on both consoles while explicit Performance and TAAU stay separate', () => {
  for (const [backend, nvidia] of [['dlss', true], ['fsr', false], ['xess', false], ['default', true], ['default', false]]) {
    for (const profile of ['series-x', 'series-s', 'series-x']) {
      const seriesS = profile === 'series-s'
      const preview = (resolution, mode) => renderDimensions(profile, resolution, mode, backend, nvidia)
      for (const mode of ['default', 'auto']) {
        assert.equal(preview('default', mode), seriesS ? '1472×832' : '2960×1664')
        assert.equal(preview('1920x1080', mode), '1472×832')
        assert.equal(preview('3840x2160', mode), '2960×1664')
        assert.equal(renderDimensions(profile, '1920x1080', mode, 'off', nvidia), '')
      }
      assert.equal(preview('1920x1080', 'performance'), '960×544')
      assert.equal(preview('1920x1080', 'quality'), '1280×720')
      assert.equal(preview('3440x1440', 'performance'), '1728×720')
    }
  }
})

test('an upscaling mode never chosen is Ultra Quality without overwriting the saved choice', async () => {
  const names = ['renderUpscalerModeSelectHtml', 'displayChoice', 'isAutoDefault', 'choicesFor', 'nativeAvailable',
    'formatChoiceLabel', 'settingValue', 'titleLevel', 'isSeriesS', 'setLaunchOptionValue', 'launchChoiceLabel', 'resetValue', 'cardChoice', 'vendor', 'consoleColumn']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const cases = statements.find(node => ts.isVariableStatement(node) && node.declarationList.declarations[0].name.getText() === 'TITLE_CASE')
  const launch = { console: 'series-x', resolution: '1920x1080' }
  const values = { upscaler: 'dlss' }
  let html
  const state = {
    config: { launch }, values, definitions: new Map(), pendingSettingWrites: {}, launchFields,
    esc, parentOf, icons: {}, isNvidiaGpu: () => true,
    allowsNative, defaultUpscalerMode, renderDimensions, saveConfig: async () => {},
    refreshSettingsViewPreservingFocus() { html = state.renderUpscalerModeSelectHtml('quick-upscaler-mode') },
  }
  runInNewContext(launcherScript([cases, ...functions].map(node => node.getText().replace(/^export /, '')).join('\n')), state)
  const hint = friendlyDescriptions.upscaler_mode
  assert.ok(hint.trim())
  for (const profile of ['series-x', 'series-s', 'series-x']) {
    state.setLaunchOptionValue('console', profile)
    assert.ok(html.includes('value="ultra quality" selected>Ultra Quality · \u20661472×832\u2069</option>'))
    assert.equal(values.upscaler_mode, undefined)
  }
  values.upscaler_mode = 'performance'
  state.setLaunchOptionValue('console', 'series-s')
  assert.ok(html.includes(`value="performance" selected>Performance · \u2066960×544\u2069`))
  assert.equal(values.upscaler_mode, 'performance')
  delete values.upscaler_mode
  values.upscaler = 'off'
  const disabled = state.renderUpscalerModeSelectHtml('setting-upscaler_mode', true)
  assert.ok(disabled.includes('disabled') && !disabled.includes('×'))
  values.upscaler = 'dlss'
})

test('memory sliders start at Auto and end at the most that has an effect', () => {
  assert.deepEqual([...memorySliders], ['streamBudget', 'cardBudget', 'keptMipsMb'])
  for (const [key, seriesS, vram, first, last] of [
    ['streamBudget', false, 8017, 512, 6236], ['streamBudget', true, 8017, 512, 3977],
    ['cardBudget', false, 8017, 2048, 8017], ['cardBudget', false, 0, 2048, 16384], ['keptMipsMb', false, 8017, 128, 512],
  ]) {
    const amounts = memorySteps(key, seriesS, vram)
    assert.equal(amounts[0], first)
    assert.equal(amounts.at(-1), last)
    assert.ok(amounts.every((amount, i) => !i || amount > amounts[i - 1]), key)
    assert.equal(memorySlider(amounts, null, 'Auto').index, 0)
    amounts.forEach((amount, i) => assert.equal(memorySlider(amounts, amount, 'Auto').index, i + 1))
  }
  const amounts = memorySteps('streamBudget', false, 8017)
  assert.deepEqual(memorySlider(amounts, 9000, 'Auto'), { index: amounts.length, min: 0, max: amounts.length, isDefault: false, text: '9000 MB', pct: 100 })
  assert.equal(memorySlider(amounts, 5000, 'Auto').text, '5000 MB')
})

test('the streaming budget shows what Auto works out to', () => {
  assert.equal(autoStreamBudget(false, 8017, null), 3600)
  assert.equal(autoStreamBudget(false, 8017, 6000), 3000)
  assert.equal(autoStreamBudget(false, 12288, null), 6236)
  assert.equal(autoStreamBudget(true, 12288, null), 3977)
  assert.equal(autoStreamBudget(false, 6144, null), undefined)
})

test('texture controls explain defaults and retain numeric values', async () => {
  const names = ['renderLaunchFieldRow', 'renderTitleSettingRow', 'handleLaunchInput', 'formatChoiceLabel', 'isAutoDefault', 'defaultChoiceLabel']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const launch = { dstorageCacheGb: null }
  const store = launchFields.find(field => field.key === 'dstorageCacheGb')
  const def = {
    key: 'decoration_resolution_shift', label: 'Decoration texture shift', advanced: true,
    choices: ['0', '1', '2', '3'],
  }
  const state = {
    config: { launch }, launchFields, HTMLInputElement: class {}, icons: {}, TITLE_CASE: {},
    setLaunchOptionValue(key, value) { launch[key] = value },
    getFieldDimState: () => ({ disabled: false }), isLaunchModified: () => false,
    isTitleModified: () => false, isBinarySwitchDef: () => false, percentageKeys: new Set(),
    titleSwitchOff, segmentedTitleControls, friendlyDescriptions, decorationResolution, hdrSliderFields,
    esc, parentOf,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  const enter = (field, value) => state.handleLaunchInput(Object.assign(new state.HTMLInputElement(), {
    type: 'number', value, valueAsNumber: value === '' ? NaN : Number(value), reportValidity: () => true,
  }), field.key)
  assert.deepEqual(Object.values(decorationResolution.choices), [
    '0 (Full resolution)', '1 (Half)', '2 (Quarter)', '3 (One eighth)',
  ])
  assert.match(friendlyDescriptions[def.key], /3 = 1\/8.*Restart/)
  assert.ok(state.renderLaunchFieldRow(store).includes('value="16"'), 'the size in use shows without a choice')
  enter(store, '40')
  assert.equal(launch.dstorageCacheGb, 40)
  assert.ok(state.renderLaunchFieldRow(store).includes('value="40"'))
  for (const value of ['', '16']) {
    enter(store, value)
    assert.equal(launch.dstorageCacheGb, null)
  }
  for (const choice of ['default', ...def.choices]) {
    state.displayChoice = () => choice
    const row = state.renderTitleSettingRow(def)
    assert.ok(row.includes(esc(decorationResolution.label)))
    assert.ok(row.includes(esc(friendlyDescriptions[def.key])))
    const label = decorationResolution.choices[choice] ?? 'Auto'
    assert.ok(row.includes(`<option value="${choice}" selected>${esc(label)}</option>`))
  }
})

test('rendering thread choices save numeric overrides and return to Auto', async () => {
  const key = 'subrenderWorkers'
  const field = launchFields.find(f => f.key === key)
  assert.deepEqual(field.choices.map(([id]) => id), ['0', '5', '6', '7', '8'])
  const names = ['renderLaunchFieldRow', 'getFieldDimState', 'launchChoiceLabel', 'isLaunchModified',
    'handleLaunchInput', 'setLaunchOptionValue']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const config = { launch: { [key]: 0 } }
  const state = {
    config, boot: { defaultLaunch: { ...config.launch } }, launchFields, dualsenseFields, hdrSliderFields,
    esc, parentOf, icons: {}, HTMLInputElement: class {},
    isNvidiaGpu: () => false, settingValue: () => 'default', refreshSettingsViewPreservingFocus() {},
    saveConfig: async () => {},
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  for (const value of ['5', '6', '7', '8', '0']) {
    state.handleLaunchInput({ value, reportValidity: () => true }, key)
    assert.equal(config.launch[key], Number(value))
    assert.equal(state.isLaunchModified(key), value !== '0')
    const label = value === '0' ? 'Auto' : value
    assert.ok(state.renderLaunchFieldRow(field).includes(`<option value="${value}" selected>${esc(label)}</option>`))
  }
})

test('PlayStation input uses one select and preserves effects while SDL is selected', async () => {
  const [input, ...effects] = dualsenseFields
  assert.equal(input, 'dsInput')
  assert.deepEqual(effects, ['dsTriggers', 'dsTriggerStrength', 'dsLightbar', 'dsHaptics'])
  const field = key => launchFields.find(f => f.key === key)
  assert.equal(field(input).control, 'select')
  assert.deepEqual(field(input).choices.map(([id]) => id), ['auto', 'native', 'sdl'])
  const names = ['renderLaunchFieldRow', 'getFieldDimState', 'launchChoiceLabel', 'isLaunchModified',
    'handleLaunchInput', 'setLaunchOptionValue']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const prefs = { dsTriggers: true, dsTriggerStrength: 'weak', dsLightbar: 'amber', dsHaptics: false }
  const config = { launch: { dsInput: 'auto', ...prefs } }
  const sdl = { id: 'sdl', missing: [], mismatched: [] }
  let notice
  const state = {
    config, boot: { defaultLaunch: { ...config.launch } }, launchFields, dualsenseFields, hdrSliderFields,
    esc, parentOf, icons: {}, renderSwitch,
    HTMLInputElement: class {}, isNvidiaGpu: () => false, settingValue: () => 'default',
    packages: [sdl], runtimesChecked: true, refreshSettingsViewPreservingFocus() {},
    saveConfig: async text => { notice = text },
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  const render = key => state.renderLaunchFieldRow(field(key))
  const labels = ['Auto', 'Native', 'SDL']
  assert.equal(new Set(labels).size, 3)
  for (const [value, label] of [['sdl', labels[2]], ['native', labels[1]], ['auto', labels[0]]]) {
    state.handleLaunchInput({ value, reportValidity: () => true }, input)
    assert.equal(notice, 'PlayStation input' + ': ' + label)
    assert.deepEqual(config.launch, { dsInput: value, ...prefs })
    const html = render(input)
    assert.match(html, /<select [^>]*data-option="dsInput">/)
    assert.ok(html.includes('<option value="' + value + '" selected>' + esc(label) + '</option>'))
    for (const key of effects) {
      const row = render(key)
      assert.equal(/<(?:select|input)\b[^>]* disabled>/.test(row), value === 'sdl' && key !== 'dsHaptics', key)
      assert.equal(/<button\b[^>]* disabled>/.test(row), value === 'sdl' && key !== 'dsHaptics', key)
    }
    if (value !== 'sdl') continue
    assert.ok(html.includes('SDL') && html.includes('USB'))
    for (const checked of [true, false]) {
      const target = Object.assign(new state.HTMLInputElement(), { type: 'checkbox', checked, reportValidity: () => true })
      state.handleLaunchInput(target, 'dsHaptics')
      assert.deepEqual(config.launch, { dsInput: 'sdl', ...prefs, dsHaptics: checked })
    }
    const warning = 'Check SDL3.dll in Runtimes or in your custom SDL folder.'
    assert.ok(!html.includes(warning))
    sdl.missing = ['sdl3-license.txt']
    assert.ok(!render(input).includes(warning))
    for (const property of ['missing', 'mismatched']) {
      sdl[property] = ['SDL3.dll']
      assert.ok(render(input).includes(warning))
      sdl[property] = []
    }
  }
})

test('Raw reflections name their needs and what they hold', async () => {
  const { label, description } = settingCopy.raw_reflections
  assert.equal(friendlyDescriptions.raw_reflections, description)
  assert.match(description, /both stay on while raw reflections run\. If a fault ends them early, most of the FPS cost stays .*Restart required/)
  assert.match(description, /DLSS/)
})

test('frame pacing is described the same way in F10 and the launcher', async () => {
  const { label, description } = settingCopy.frame_pacing
  assert.equal(friendlyDescriptions.frame_pacing, description)
  const f10 = read('../../crates/larp-hle/src/settings/menu/catalog.rs')
  const [, name, about] = f10.match(/"frame_pacing" => row\("([^"]+)",\s*"([^"]+)"\)/)
  assert.deepEqual([name, about], [label, description])
})

test('All three performance alert modes and the F11 hint', async () => {
  const key = 'perf_alerts'
  const about = friendlyDescriptions[key]
  const label = settingCopy[key].label
  const options = segmentedTitleControls[key]
  assert.deepEqual(options.map(o => o.value), ['problems', 'always', 'off'])
  assert.ok(about.includes('F11'))
  for (const current of ['default', 'problems', 'always', 'off']) {
    const html = renderChoices('setting', key, label, current, options)
    const checked = [...html.matchAll(/data-seg-value="([^"]+)"\s+aria-checked="true"/g)]
    assert.deepEqual(checked.map(m => m[1]), [current === 'default' ? 'problems' : current])
  }
})

test('Frame Warp and reach show requirements and preserve degree choices', async () => {
  const warp = { key: 'frame_warp', label: 'Reflex 2 Frame Warp' }
  const reach = { key: 'frame_warp_reach', label: 'Frame Warp reach', defaultDetail: '1.9', choices: ['1.0', '1.5', '1.9', '2.5', '3.0', '4.0'] }
  assert.equal(upscalingTabFields[upscalingTabFields.indexOf(warp.key) + 1], reach.key)
  const names = ['renderTitleSettingRow', 'getFieldDimState', 'formatChoiceLabel', 'isAutoDefault', 'defaultChoiceLabel']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const values = { upscaler: 'fsr', frame_generation: '2x' }
  const value = key => values[key] ?? 'default'
  const state = {
    config: { launch: {} }, isNvidiaGpu: () => true, settingValue: value, displayChoice: value,
    isTitleModified: () => false, isBinarySwitchDef: () => false, percentageKeys: new Set(),
    titleSwitchOff, segmentedTitleControls, friendlyDescriptions, hdrSliderFields, TITLE_CASE: {}, icons: {},
    esc, parentOf, renderSwitch,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  const hint = 'Frame Warp with Frame Generation requires DLSS Frame Generation.'
  values.frame_generator = 'xess'
  const blocked = state.renderTitleSettingRow(warp)
  assert.match(blocked, /data-title-switch="frame_warp"[^>]* disabled>/)
  assert.ok(blocked.includes(esc(hint)) && hint.includes('DLSS'))

  values.frame_generator = 'dlss'
  const enabled = state.renderTitleSettingRow(warp)
  assert.doesNotMatch(enabled, /data-title-switch="frame_warp"[^>]* disabled>/)
  const description = friendlyDescriptions.frame_warp
  assert.ok(enabled.includes(esc(description)))
  assert.ok(description.includes('RTX') && !description.includes('.dll'))

  values.frame_warp = 'on'
  const row = state.renderTitleSettingRow(reach)
  assert.ok(row.includes(esc(reach.label)))
  const help = friendlyDescriptions.frame_warp_reach
  assert.ok(row.includes(esc(help)) && /1[.,]9/.test(help))
  assert.ok(row.includes(esc(`Auto (1.9)`)))
  for (const choice of reach.choices) assert.ok(row.includes('<option value="' + choice + '">'))

  // A saved preference stays on and switchable and says when upscaling pauses it.
  // The generator conflict is warned on the Frame Generation row, so this row keeps its description.
  const paused = 'Frame Warp is paused with TAAU. Choose DLSS, FSR or XeSS.'
  for (const [generator, upscaler, reason] of [['xess', 'off', paused], ['dlss', 'off', paused], ['xess', 'fsr']]) {
    Object.assign(values, { frame_generator: generator, upscaler })
    const kept = state.renderTitleSettingRow(warp)
    assert.match(kept, /data-title-switch="frame_warp"[^>]* checked>/)
    assert.doesNotMatch(kept, /data-title-switch="frame_warp"[^>]* disabled/)
    assert.ok(!kept.includes(esc(hint)))
    assert.equal(kept.includes(esc(description)), !reason)
    if (reason) assert.equal(kept.split('<p class="setting-desc">' + esc(reason) + '</p>').length, 2)
  }
  Object.assign(values, { frame_generator: 'dlss', upscaler: 'fsr' })
  delete values.frame_warp
})

test('the shared shell keeps preparation results and cancellation available during setup', () => {
  const render = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'launchNotices')
  const state = { icons: {} }
  const bar = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'actionbar')
  runInNewContext(launcherScript(render.getText().replace(/^export /, '') + '\n' + bar.getText()), state)
  const ok = { state: 'ok' }
  for (const dataDir of [{ state: 'missing' }, ok]) {
    const paths = { gameDir: ok, larpExe: ok, cacheDir: ok, dataDir }
    assert.equal(pathsReady('shaders', paths), true)
    state.ready = pathsReady('play', paths)
    const html = state.launchNotices()
    assert.match(html, /id="crash-card"/)
    assert.doesNotMatch(html, /quick-graphics|play-profile/)
    const footer = state.actionbar()
    assert.equal(footer.split('data-action="topbar-launch"').length, 2)
    for (const id of ['shader-progress', 'shader-pct', 'shader-track', 'shader-eta', 'play-after']) {
      assert.equal(footer.split(`id="${id}"`).length, 2, id)
    }
    for (const id of ['shader-result', 'shader-drawer', 'shader-compile-limit']) {
      assert.equal(html.split(`id="${id}"`).length, 2, id)
    }
  }
  assert.match(read('../src/shell.ts'), /launchNotices\(\)/)
})

test('the Prepare drawer shows memory limits apart from progress and clears them between runs', async () => {
  const names = ['resetLiveMetrics', 'ingestLogMetrics', 'updateShaderDrawer']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const notice = {}, progress = {}, percent = {}
  const elements = { 'shader-drawer': {}, 'shader-compile-limit': notice, 'shader-msg': progress, 'shader-pct': percent, 'shader-c-translated': {} }
  const state = { process: { active: true, kind: 'shaders' }, ShaderStats, el: id => elements[id] }
  runInNewContext(launcherScript(functions.map(fn => fn.getText()).join('\n')), state)
  state.resetLiveMetrics('shaders')
  const log = text => state.ingestLogMetrics({ source: 'stdout', text })
  log('PROGRESS 2/5')
  log('COMPILE_LIMIT commit 2')
  assert.equal(notice.hidden, false)
  assert.equal(notice.textContent, `Windows is near its commit limit. Worker limit reduced to ${2}.`)
  log('COMPILE_LIMIT ram 1')
  assert.equal(notice.textContent, `Available RAM is low. Worker limit reduced to ${1}.`)
  assert.equal(progress.textContent, 'Preparing shaders')
  assert.equal(elements['shader-c-translated'].textContent, `${2} / ${5}`)
  assert.equal(percent.textContent, '40%')
  log('COMPILE_LIMIT none 0')
  assert.equal(notice.hidden, true)
  assert.equal(notice.textContent, '')
  log('COMPILE_LIMIT ram 2')
  state.process.active = false
  state.updateShaderDrawer()
  assert.equal(notice.textContent, '')
  state.resetLiveMetrics('shaders')
  state.process.active = true
  state.updateShaderDrawer()
  assert.equal(notice.hidden, true)
})

test('shader preparation modes are available in Advanced with distinct labels', async () => {
  const field = launchFields.find(field => field.key === 'prepareMode')
  assert.equal(field.control, 'select')
  assert.deepEqual(field.choices.map(([value]) => value), ['full', 'balanced', 'fast'])
  assert.equal(advancedEngineFields.filter(key => key === field.key).length, 1)
  const labels = field.choices.map(([, label]) => label)
  assert.ok(labels.every(label => label?.trim()))
  assert.equal(new Set(labels).size, 3)
})

test('startup recovery renders notices and opens only the relevant destination', async () => {
  const names = [
    'refineFailureNotice', 'setNotice', 'renderNotice', 'renderNoticeActions', 'runAction', 'normalizeTab', 'selectTab', 'refreshRuntimes', 'selectSettingsSection',
    'pickPath', 'wireEvents', 'handleBindingClick', 'handleBindingChange', 'handleBindingRange', 'createLogRowElement', 'formatPlainLog',
  ]
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const calls = []
  const canvas = { scrollTop: 800 }
  let reveals = 0
  const host = {
    classList: { toggle() {} },
    scrollIntoView({ block }) { assert.equal(block, 'nearest'); reveals++; canvas.scrollTop = 0 },
  }
  const handlers = {}, capture = {}
  class Element {
    closest(selector) {
      if (selector === 'button' || selector.includes('#notice button')) return this.button
      return null
    }
  }
  const state = {
    primaryTab: () => state.tab, navigate: () => false,
    Element, capturedButton: null, drawSettingsTabContent() {}, settingsTab: "keybinds", async refreshPcChecks() {}, updateSystemBadge() {},
    app: { addEventListener(type, handler) { handlers[type] = handler } },
    document: {
      querySelector() {}, addEventListener(type, handler) { capture[type] = handler },
      createElement() { return { dataset: {}, append(...children) { this.children = children } } },
    },
    window: { addEventListener() {}, setInterval() {} },
    mouseButtonToToken: () => 'Mouse1', domKeyToToken: event => event.key,
    commitCapturedKey: token => calls.push(['binding', token]),
    esc, parentOf, icons: {}, notice: undefined,
    setupChecks: [{ fix: true }], isBulkSetupFix: () => true,
    config: { paths: { gameDir: 'F:/old', larpExe: 'F:/octumbra.exe' } },
    pathFields: [{ key: 'gameDir', label: 'Game Folder' }],
    tab: 'Play', capturingBind: {}, runtimeBusy: false, runtimeRequest: 0, renderPane() {},
    el(id) {
      if (id === 'notice') return host
      if (id === 'canvas') return canvas
      if (id === 'package-agility') return { scrollIntoView: () => calls.push(id) }
      if (id.startsWith('tab-')) return { focus: () => calls.push(id) }
    },
    async invoke(command) { calls.push(command); return { packages: [], mismatch: null } },
    async open(options) {
      assert.equal(options.directory, true)
      assert.equal(options.defaultPath, 'F:/old')
      calls.push('picker')
      return state.selection
    },
    async changePath(key, path) { calls.push([key, path]) },
  }
  runInNewContext(launcherScript(functions.map(node => node.getText().replace(/^export /, '')).join('\n')), state)
  const show = startupError => {
    const { text, actions } = state.refineFailureNotice({ startupError, message: 'original diagnostic' })
    state.setNotice(text, true, actions)
    assert.equal(actions.length, 2)
    assert.equal(actions[0].primary, true)
    assert.equal(actions[1].action, 'open-logs')
    assert.ok(host.innerHTML.includes(esc(text)))
    for (const { label } of actions) assert.ok(host.innerHTML.includes(esc(label)))
    return host.innerHTML.match(/class="btn sm primary" data-action="([^"]+)"/)[1]
  }
  assert.equal(show('agility'), 'notice-open-runtimes')
  assert.match(host.innerHTML, /0x887E0003/)
  assert.equal(show('gameBuild'), 'notice-pick-game')
  assert.match(host.innerHTML, /game_scarlett_master\.exe/)
  const incomplete = { kind: 'shaders', message: 'Shader preparation incomplete', startupError: null }
  const empty = state.refineFailureNotice({ ...incomplete, total: 0 })
  state.setNotice(empty.text, true, empty.actions)
  assert.ok(host.innerHTML.includes(esc(incomplete.message)))
  assert.equal(empty.actions[0].action, 'notice-pick-game')
  assert.equal(empty.actions[1].action, 'open-logs')
  const skipped = state.refineFailureNotice({ ...incomplete, total: 2 })
  assert.equal(skipped.actions.length, 1)
  assert.equal(skipped.actions[0].action, 'open-logs')
  assert.deepEqual(calls, [])
  const init = 'Octumbra could not initialize Direct3D 12 ({0}). See launcher.log for details.'
  for (const [startupError, expected, hex] of [
    [{ d3d12: 0x8007000E }, init, '0x8007000E'],
    [{ d3d12: 0x887A0004 }, init, '0x887A0004'],
    ['enhancedBarriers', 'Octumbra requires Direct3D 12 enhanced barriers, which are unavailable on the selected GPU (0x887A0004).', '0x887A0004'],
  ]) {
    const { text, actions } = state.refineFailureNotice({ kind: 'play', startupError, message: 'Play ended with exit code 1' })
    const shown = expected.replace('{0}', hex)
    assert.equal(actions.length, 1)
    assert.equal(actions[0].action, 'open-logs')
    assert.equal(actions[0].primary, true)
    canvas.scrollTop = 800
    state.setNotice(text, true, actions)
    assert.equal(canvas.scrollTop, 0)
    assert.ok(host.innerHTML.includes(esc(shown)))
    assert.ok(host.innerHTML.includes('Open Logs Folder'))
    await state.runAction(actions[0].action)
    assert.deepEqual(calls.splice(0), ['open_logs'])
  }
  const line = { source: 'stderr', timestamp: '12:00', text: 'Error: Octumbra could not initialize Direct3D 12 (0x8007000E).' }
  assert.equal(state.createLogRowElement(line).children[2].textContent, line.text)
  assert.equal(state.formatPlainLog(line), '[12:00] [stderr] ' + line.text + '\n')
  state.wireEvents()
  for (const key of [null, 'Enter', ' ']) {
    for (const failure of ['agility', 'gameBuild']) {
      state.tab = 'Settings'
      state.capturingBind = { action: 'jump', index: 0 }
      canvas.scrollTop = 800
      const previous = reveals
      const action = show(failure)
      assert.equal(canvas.scrollTop, 0)
      const before = state.notice
      canvas.scrollTop = 120
      show(failure)
      state.renderNotice()
      assert.equal(reveals, previous + 1)
      assert.equal(canvas.scrollTop, 120)
      assert.deepEqual(calls, [])
      const button = Object.assign(new Element(), { dataset: { action } })
      button.button = button
      const target = key ? button : Object.assign(new Element(), { button }) // nested label
      const event = {
        target, button: 0, detail: key ? 0 : 1, key,
        preventDefault: () => assert.fail('blocked notice action'),
        stopPropagation: () => assert.fail('swallowed notice action'),
      }
      capture[key ? 'keydown' : 'mousedown'](event)
      capture.click(event)
      await handlers.click(event)
      assert.equal(state.capturingBind, null)
      assert.equal(state.notice, before)
      if (failure === 'agility') {
        assert.equal(state.tab, 'System')
        assert.deepEqual(calls.splice(0), ['runtime_status', 'tab-System', 'package-agility'])
      } else {
        assert.deepEqual(calls.splice(0), ['picker'])
      }
    }
  }
  for (const action of ['notice-open-setup', 'notice-open-graphics']) {
    state.tab = 'Settings'
    state.settingsTab = 'keybinds'
    state.capturingBind = { action: 'jump', index: 0 }
    const button = Object.assign(new Element(), { dataset: { action } })
    button.button = button
    const event = { target: button, button: 0, detail: 1 }
    capture.mousedown(event)
    capture.click(event)
    await handlers.click(event)
    capture.mousedown({ target: new Element(), button: 0, preventDefault: () => assert.fail('hidden capture') })
    assert.equal(state.capturingBind, null)
    assert.deepEqual(calls.splice(0), action === 'notice-open-setup' ? ['runtime_status', 'tab-System'] : [])
  }
  state.selection = 'F:/supported'
  await state.runAction(show('gameBuild'))
  await state.runAction(state.notice.actions[1].action)
  assert.deepEqual(calls, ['picker', ['gameDir', 'F:/supported'], 'open_logs'])
  for (const message of [
    'Play ended with exit code 1', 'internal Octumbra error: 0x887E0003', 'D3D12 XDXR Error:',
    'title said: ' + line.text, 'Error: Octumbra requires Direct3D 12 enhanced barriers (0x887A0004).',
  ]) {
    const result = state.refineFailureNotice({ message, startupError: null })
    assert.equal(result.text, message)
    assert.ok(result.actions.every(a => !['notice-open-runtimes', 'notice-pick-game'].includes(a.action)))
  }
})

test('GPU removal preserves the verified reason and reserves memory advice for VRAM', async () => {
  const refine = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'refineFailureNotice')
  const state = {
    launchFields, defaultUpscalerMode, config: { launch: { gpuCrashDiagnostics: false, console: 'series-x' } },
    setupChecks: [{ title: 'Pagefile', fix: true }], isBulkSetupFix: () => true, settingValue: key => key === 'upscaler_mode' ? 'performance' : 'default',
  }
  runInNewContext(launcherScript(refine.getText()), state)
  const notice = (message, kind = 'play') => state.refineFailureNotice({ kind, message, startupError: null })
  const prefix = 'GPU failure (0x887A0005). '
  const hung = 'DXGI_ERROR_DEVICE_HUNG (0x887A0006)'
  const reset = 'DXGI_ERROR_DEVICE_RESET (0x887A0007)'
  const denied = 'DXGI_ERROR_ACCESS_DENIED (0x887A002B)'
  const render = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'renderCrashCard')
  const { renderCrashCard } = runInNewContext(launcherScript(render.getText().replace(/^export /, '') + '\n;({ renderCrashCard })'), {
    esc, parentOf, icons: {},
  })
  const likelyCause = 'The graphics device stopped responding or became unavailable.'
  const details = launchFields.find(field => field.key === 'gpuCrashDiagnostics')
  for (const reason of [hung, reset, denied, 'DXGI_ERROR_INVALID_CALL (0x887A0001)',
    'DXGI_ERROR_DRIVER_INTERNAL_ERROR (0x887A0020)', 'HRESULT (0x887A0042)']) {
    const card = renderCrashCard({
      id: 'gpu', exitCode: 0x887A0005, removalReason: reason, likelyCause, confidence: 'likely', nextSteps: [],
    })
    assert.ok(card.includes(esc(likelyCause)) && card.includes('0x887A0005 · ' + reason))
    assert.doesNotMatch(card, /\uFFFD|\?{2,}/)
    const { text, actions } = notice(prefix + reason + '.')
    assert.ok(text.includes(`GPU failure (0x887A0005)`) && text.includes(reason))
    assert.ok(text.includes(details.label) && text.includes(details.description))
    assert.equal(actions.length, 1)
    assert.equal(actions[0].action, 'open-logs')
    assert.equal(actions[0].primary, true)
  }
  state.config.launch.gpuCrashDiagnostics = true
  for (const suffix of ['Check the driver and see launcher.log for details.', 'debug layer: ' + hung + '.',
    denied.replace('002B', '0007') + '.', 'HRESULT (0x887A0005).', 'HRESULT (0x887A002B).',
    hung.replace('0006', '0007') + '.', reset + '. ' + hung + '.']) {
    assert.equal(notice(prefix + suffix).text, 'GPU failure (0x887A0005)')
  }
  assert.equal(notice(prefix + hung + '.', 'shaders').text, 'GPU failure (0x887A0005)')
  assert.equal(notice('Out of VRAM').actions[0].action, 'setup-apply-all')
  assert.match(notice('Out of VRAM').text, /PC recommendations in System/)
  assert.equal(notice('Out of VRAM').actions[1].label, 'Open System')
  assert.equal(notice('Windows ran out of virtual memory / pagefile').actions[0].label, 'Open System')
  state.setupChecks = []
  assert.equal(notice(prefix + hung + '.').text, 'GPU failure (0x887A0005) · ' + hung)
  assert.match(notice('Out of VRAM').text, /To reduce GPU memory pressure: .*Texture Detail/)
  assert.equal(notice('Out of VRAM').actions[0].action, 'notice-open-graphics')
  assert.doesNotMatch(notice('Out of VRAM').text, /lower Upscaler Mode/)
  state.settingValue = () => 'default'
  assert.match(notice('Out of VRAM').text, /lower Upscaler Mode/)
  state.settingValue = key => key === 'upscaler' ? 'off' : 'quality'
  assert.doesNotMatch(notice('Out of VRAM').text, /lower Upscaler Mode/)
})

test('save import results and option changes render escaped labels', async () => {
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) &&
    ['renderSaves', 'otherProfiles', 'saveDate', 'slotCount', 'isBusyProcess', 'saveChangesBlocked', 'setLaunchOptionValue', 'launchChoiceLabel'].includes(node.name?.text))
  const source = functions.map(node => node.getText().replace(/^export /, '')).join('\n') + '\n;({ renderSaves, setLaunchOptionValue })'
  const path = 'F:/Old & new'
  const setupResults = {}
  const config = { paths: { dataDir: 'F:/Current' }, launch: {} }
  let notice
  const { renderSaves, setLaunchOptionValue } = runInNewContext(launcherScript(source), {
    config, launchFields, esc, parentOf, selectedFrameGenProvider: () => 'none',
    icons: {}, saveSources: [{ label: 'Backup', dataDir: path, slots: 1 }], setupResults, setupBusy: false,
    saveConfig: async text => { notice = text }, refreshSettingsViewPreservingFocus() {},
  })
  const field = launchFields.find(f => f.key === 'dlssInt8')
  const preset = field.choices.find(([id]) => id === 'm-perf')[1]
  setLaunchOptionValue('dlssInt8', 'm-perf')
  assert.equal(config.launch.dlssInt8, 'm-perf')
  assert.equal(notice, field.label + ': ' + preset)
  const imported = `Imported 3 save files.`
  for (const [raw, expected] of [
    ['Imported 3 save files.', imported],
    ['Imported 3 save files. Your previous Octumbra saves were kept in ' + path + '.',
      imported + ` Your previous Octumbra saves were kept in ${path}.`],
    ['No story saves in ' + path, `No story saves in ${path}`],
    ['Unusable save containers: Player, SARC0000. Choose another backup.',
      `Unusable save containers: Player, SARC0000. Choose another backup.`],
  ]) {
    setupResults['saves:' + JSON.stringify([config.paths.dataDir, path])] = raw
    assert.ok(renderSaves().includes('<p class="runtime-files-note">' + esc(expected) + '</p>'), raw)
  }
})

test('trigger hints keep the correct pressure shortcuts', async () => {
  const actions = keybindGroups.flatMap(group => group.actions)
  for (const [key, hold, digits] of [['LT', 'U', '7/8'], ['RT', 'O', '9/0']]) {
    const { description } = actions.find(action => action.key === key)
    const hint = description
    const shortcuts = hint.match(/\b[UO]\b|\d\/\d/g)
    assert.deepEqual(new Set(shortcuts), new Set([hold, digits]), key)
  }
})

function keyboardFixture() {
  const functions = statements.filter(node =>
    ts.isFunctionDeclaration(node) && ['renderBindingSwitch', 'renderKeybindsTab'].includes(node.name?.text))
  const state = {
    bindingsLoading: false, bindingsSource: undefined, bindingsState: { keys: {}, aimSensitivity: 0.0015, sensitivity: 0.135 },
    settingCopy, bindingConflicts, autoPadLayoutControl, keybindGroups, boot: { singleKeyActions: [] }, capturingBind: null, lookKeysOpen: false,
    promptStyleOptions, autoCenterOptions, sprintModeOptions, gasRampChoices, nearestGasRamp, icons: {}, dualsenseFields: [], renderFieldByKey: () => '',
    esc, parentOf, renderSwitch, renderChoices,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  return state
}

test('Map / View stays rebindable and explains the camera shortcuts', async () => {
  const actions = keybindGroups.flatMap(group => group.actions)
  const view = actions.find(action => action.key === 'View')
  const down = actions.find(action => action.key === 'DpadDown')
  assert.equal(view.label, 'Map / View')
  assert.equal(view.pad, 'View')
  assert.match(view.description, /Opens the map.*D-Pad Down.*Space.*cycle cameras/)
  const runtime = read('../../crates/larp-hle/src/modules/gameinput/mnk.rs').replaceAll('\r\n', '\n')
  for (const [row, binding] of [[view, 'V'], [down, 'Down']]) {
    const meta = runtime.split('\n').find(line => line.includes('ControlMeta { key: "' + row.key + '"'))
    assert.ok(meta.includes(row.label) && meta.includes('default_text: "' + binding + '"'))
    assert.ok(runtime.includes('\n' + row.key + ' = ' + binding + '\n'))
  }
  const state = keyboardFixture()
  state.formatKeyLabel = String
  state.bindingsState.keys = { View: ['V'] }
  const html = state.renderKeybindsTab()
  assert.match(html, /data-kb-capture="View"[^>]*>V<\/button>/)
  for (const text of [view.label, view.description, down.description]) {
    assert.ok(html.includes(esc(text)))
  }
  assert.match(view.description, /Space/)
  assert.match(down.description, /Space/)
})

test('Keyboard and mouse is the first Controls switch and reflects both states', async () => {
  const state = keyboardFixture()
  state.renderSubviewLink = () => ''
  const { label, description } = settingCopy.enabled
  for (const enabled of [true, false, true]) {
    state.bindingsState.enabled = enabled
    const html = state.renderKeybindsTab(false)
    assert.equal(html.match(/data-row-key="([^"]+)"/)[1], 'enabled')
    const inputs = html.match(/<input [^>]*data-kb-bool="enabled"[^>]*>/g)
    assert.equal(inputs?.length, 1)
    assert.equal(inputs[0].includes(' checked'), enabled)
    assert.doesNotMatch(inputs[0], / disabled/)
    assert.ok(inputs[0].includes(esc(label)))
    assert.ok(html.includes(esc(description)))
    assert.equal(html.includes('Enabled = 0'), !enabled)
  }
})

test('on-foot layout is a single switch reflecting the saved preference', async () => {
  const state = keyboardFixture()
  for (const enabled of [false, true]) {
    state.bindingsState.autoPadLayout = enabled
    state.renderSubviewLink = () => ''
    const html = state.renderKeybindsTab(false)
    const controls = html.match(/<input [^>]*data-kb-bool="autoPadLayout"[^>]*>/g)
    assert.equal(controls?.length, 1)
    assert.equal(controls[0].includes(' checked'), enabled)
    assert.doesNotMatch(html, /data-kb-capture="autopadlayout"/i)
    assert.ok(controls[0].includes(esc(autoPadLayoutControl.label)))
    assert.ok(html.includes(esc(autoPadLayoutControl.description)))
  }
})

test('conflict buttons name the binding they remove and distinguish multiple keys', async () => {
  const state = keyboardFixture()
  state.bindingsState.keys = { Headlights: ['H'], Horn: ['H'], B: ['Space', 'Backspace'], X: ['Space'] }
  state.formatKeyLabel = String
  const html = state.renderKeybindsTab()
  assert.match(html, /data-kb-remove="B" data-kb-index="0"\s*aria-label="(Clear [^"]+) · Space">\1<\/button>/)
  assert.match(html, /Also bound to Horn ·\s*<button [^>]*data-kb-remove="Headlights" data-kb-index="0"\s*>Clear Headlights<\/button>/)
  assert.match(html, /Also bound to Headlights ·\s*<button [^>]*data-kb-remove="Horn" data-kb-index="0"\s*>Clear Horn<\/button>/)
})

test('aircraft bindings match F10 defaults and are drawn once', async () => {
  const runtime = read('../../crates/larp-hle/src/modules/gameinput/mnk.rs').replaceAll('\r\n', '\n')
  const aircraft = keybindGroups.find(group => group.title === 'Vehicles and aircraft').actions
  const html = keyboardFixture().renderKeybindsTab()
  for (const key of ['aircraftBumperYaw', 'aircraftTenkeyless']) {
    assert.equal(html.match(new RegExp(`data-row-key="${key}"`, 'g'))?.length, 1, key)
  }
  for (const [key, pad, binding] of [
    ['AircraftPitchForward', 'LS Up', 'Shift'],
    ['AircraftPitchBack', 'LS Down', 'Ctrl'],
    ['AircraftGear', 'LS', 'G'],
    ['AircraftRollLeft', 'LS Left', 'none'],
    ['AircraftRollRight', 'LS Right', 'none'],
    ['AircraftFire', 'Air RB', 'none'],
  ]) {
    const rows = aircraft.filter(action => action.key === key)
    assert.equal(rows.length, 1, key)
    const [row] = rows
    assert.equal(row.pad, pad)
    const control = runtime.split('\n').find(line => line.includes('ControlMeta { key: "' + key + '"'))
    assert.ok(control?.includes('default_text: "' + binding + '"'), key)
    assert.ok(control.includes(row.description), key)
    if (binding !== 'none') assert.ok(runtime.includes('\n' + key + ' = ' + binding + '\n'), key)
  }
})

test('key capture distinguishes numpad digits and respects layout letters', () => {
  const capture = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'domKeyToToken')
  const token = runInNewContext(launcherScript(capture.getText() + '\ndomKeyToToken'))
  for (const [code, key, expected] of [
    ['Numpad8', '8', 'Num8'], ['Numpad2', '2', 'Num2'], ['Numpad8', 'ArrowUp', 'Num8'],
    ['Digit8', '8', '8'], ['Digit2', 'é', '2'], ['KeyQ', 'a', 'A'], ['KeyA', 'Q', 'Q'],
    ['KeyW', 'ц', 'W'], ['NumpadEnter', 'Enter', 'Enter'],
  ]) assert.equal(token({ code, key }), expected)
})

test('key capture records the virtual key of punctuation on any layout', () => {
  const capture = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'domKeyToToken')
  const token = runInNewContext(launcherScript(capture.getText() + '\ndomKeyToToken'))
  for (const [layout, code, key, keyCode, expected] of [
    ['US', 'Semicolon', ';', 0xba, '0xBA'], ['US', 'Slash', '/', 0xbf, '0xBF'],
    ['German', 'Semicolon', 'ö', 0xc0, '0xC0'], ['German', 'Slash', '-', 0xbd, '0xBD'],
    ['German', 'IntlBackslash', '<', 0xe2, '0xE2'], ['German', 'Backquote', 'Dead', 0xdc, '0xDC'],
    ['French', 'KeyM', ',', 0xbc, '0xBC'], ['French', 'Semicolon', 'm', 0x4d, 'M'],
    ['French', 'Slash', '!', 0xdf, '0xDF'], ['Brazilian', 'IntlRo', '/', 0xc1, '0xC1'],
    ['Russian', 'KeyW', 'ц', 0x57, 'W'],
    // No usable virtual key (an input method, or none reported): the US position.
    ['input method', 'Semicolon', 'Process', 0xe5, '0xBA'], ['none', 'Comma', ',', 0, '0xBC'],
  ]) assert.equal(token({ code, key, keyCode }), expected, layout + ' ' + code)
})

test('the rendered Allow tearing row is disabled and explained while VSync is on', async () => {
  const names = ['getFieldDimState', 'renderLaunchFieldRow']
  const functions = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  const launch = { vsync: true, allowTearing: true }
  const field = launchFields.find(f => f.key === 'allowTearing')
  const state = {
    config: { launch }, launchFields, icons: {}, isLaunchModified: () => false,
    renderSwitch, esc, parentOf, settingValue: () => undefined, isNvidiaGpu: () => false, hdrSliderFields,
  }
  runInNewContext(launcherScript(functions.map(node => node.getText()).join('\n')), state)
  const hint = 'No effect while VSync is on. Turn off VSync to use it.'
  launch.vsync = true
  const on = state.renderLaunchFieldRow(field)
  assert.ok(on.includes('is-dimmed') && /<input[^>]*\sdisabled/.test(on) && on.includes(esc(hint)))
  launch.vsync = false
  const off = state.renderLaunchFieldRow(field)
  assert.ok(!off.includes('is-dimmed') && !/<input[^>]*\sdisabled/.test(off) && !off.includes(esc(hint)))
})
