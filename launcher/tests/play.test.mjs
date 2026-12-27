import assert from 'node:assert/strict'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { hdrSliderFields } from '../src/controls.ts'
import { ShaderStats } from '../src/shaderStats.ts'
import { launcherScript, statements } from './launcher-source.mjs'

// Exercise the actual page logic, mocking only the host, storage and queues.
const names = ['olderRtx', 'rrStarts', 'rrInt8Usable', 'rrInt8Active', 'int8Loaded', 'gameFileWarning', 'runtimeInstallStatus', 'runtimePercent', 'selectedFrameGenProvider', 'frameGenProvider', 'launchHook', 'selectedLaunchHook', 'getFieldDimState', 'runAction',
  'showFirstRun', 'firstRunReady', 'firstRunPlayHint', 'firstRunSubtitle',
  'settingValue', 'titleLevel', 'isSeriesS', 'formatChoiceLabel', 'beginPreparation', 'finishPreparation',
  'setPlayWhenDone', 'playWhenDone', 'preparationInputs', 'preparationPaths', 'shadersReady',
  'statusText', 'activityText', 'updateTopbarLiveChip', 'updateActionbar', 'updateShaderDrawer', 'runtimeNote', 'dlssFgStackState',
  'driver', 'loadPreparation', 'beginGame', 'noteGameStart', 'markPrepared', 'resetValue', 'cardChoice', 'vendor', 'consoleColumn']
const variables = ['CHECK_VARIABLES', 'TITLE_CASE', 'activeInputs', 'prepared', 'launchAfter', 'gameInputs']
const parts = statements.filter(node =>
  (ts.isFunctionDeclaration(node) && names.includes(node.name?.text)) ||
  (ts.isVariableStatement(node) && variables.includes(node.declarationList.declarations[0].name.getText())))
assert.equal(parts.length, names.length + variables.length)
const script = launcherScript(parts.map(node => node.getText().replace(/^export /, '')).join('\n'))

function fixture(nvidia = true) {
  const elements = {}
  const writes = []
  const state = {
    graphicsSummary: () => 'Series S, DLSS Quality, 1920×1080', listSeparator: () => ', ',
    calls: [], updateChrome() {},
    invoke: async (name, args) => { state.calls.push([name, args]); return state.saved ?? [] },
    hdrSliderFields, elements, writes, hardware: { arch: 'ada' },
    ready: true, hardwarePending: false, definitions: new Map(), values: { frame_rate: '40' }, pendingSettingWrites: {},
    config: { launch: { console: 'series-s', resolution: '1920x1080' }, paths: { cacheDir: 'cache' } },
    shaderStats: new ShaderStats(), telemetry: { startedAt: 1000 }, Date: { now: () => 11000 },
    setupChecks: [], selectedRuntimes: () => ({ pending: [], recommended: [] }),
    isNvidiaGpu: () => nvidia, compactGpuName: () => 'GPU', refreshSettingsViewPreservingFocus() {},
    el: id => elements[id], icons: { play: 'play', stop: 'stop', check: 'check', warn: 'warn', clock: 'clock', shaders: 'shaders' }, esc: String,
    pathsReady: () => true, formatDuration: ms => String(ms),
    saveConfig: async () => { writes.push('config') },
    flushSettingWrites() { writes.push({ ...state.pendingSettingWrites }); state.pendingSettingWrites = {} },
  }
  runInNewContext(script, state)
  return state
}

test('Play when done is consumed once and only a successful current run establishes readiness', () => {
  const s = fixture()
  assert.equal(s.shadersReady(), false)
  s.beginPreparation()
  s.setPlayWhenDone(true)
  s.process = { kind: 'shaders', active: false }
  s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
  assert.equal(s.finishPreparation(), true)
  assert.equal(s.shadersReady(), true)
  assert.equal(s.playWhenDone(), false)
  assert.equal(s.finishPreparation(), false)
  s.values.depth_of_field = 'off'
  assert.equal(s.shadersReady(), false)
})

test('extra variables that change the shaders ask for a new preparation, and the old one still counts without them', () => {
  const s = fixture()
  const prepare = () => {
    s.beginPreparation()
    s.process = { kind: 'shaders', active: false }
    s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
    s.finishPreparation()
  }
  prepare()
  s.extraVariables = { error: null, note: null, prepares: '' }
  assert.equal(s.shadersReady(), true)
  s.extraVariables = { error: null, note: 'All again', prepares: 'LARP_SHADER_OPT=1' }
  assert.equal(s.shadersReady(), false)
  prepare()
  assert.equal(s.shadersReady(), true)
  s.extraVariables = { error: null, note: null, prepares: '' }
  assert.equal(s.shadersReady(), true)
})

test('a game start counts as a preparation when nearly everything came from the cache', () => {
  // The counts of real starts. The second one translated its shaders again.
  const starts = [
    [79335, 3, 32333, 154, true], [5039, 19348, 32249, 64, false], [9404, 0, 32267, 0, true],
    [82197, 333, 32324, 3, true], [0, 25000, 0, 32000, false], [300, 0, 900, 0, false],
  ]
  for (const [hits, misses, loaded, made, ready] of starts) {
    const s = fixture()
    const line = `INFO pipelines: startup cache reuse checkpoint="startup" shader_hits=${hits} shader_misses=${misses} ` +
      `shader_store_failures=0 loaded_with_blob=${loaded} made_without=${made} no_entry=0 write_failed=0 no_blob_from_host=0`
    s.noteGameStart(line)
    assert.equal(s.shadersReady(), false, 'no game was started here')
    s.beginGame()
    s.noteGameStart('INFO pipelines: startup queue drained')
    assert.equal(s.shadersReady(), false)
    s.noteGameStart(line)
    assert.equal(s.shadersReady(), ready, line)
    assert.equal(s.calls.filter(([name]) => name === 'save_preparation').length, Number(ready))
  }
  const s = fixture()
  s.beginGame()
  s.values.depth_of_field = 'off'
  s.noteGameStart(' shader_hits=9 shader_misses=0 shader_store_failures=0 loaded_with_blob=32000 made_without=0 write_failed=0 pipelines: startup cache reuse')
  assert.equal(s.shadersReady(), false, 'the settings changed after the start')
})

test('Benchmark remembers successful preparation for each profile and matching inputs', () => {
  const s = fixture()
  s.process = { kind: 'shaders', active: false }
  s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
  s.beginPreparation()
  s.finishPreparation()
  assert.equal(s.shadersReady('series-s'), true)
  assert.equal(s.shadersReady('series-x'), false)
  s.config.launch.console = 'series-x'
  s.beginPreparation()
  s.finishPreparation()
  assert.equal(s.shadersReady('series-x'), true)
  assert.equal(s.shadersReady('series-s'), true)
  s.config.paths.cacheDir = 'changed'
  assert.equal(s.shadersReady('series-s'), false)
})

test('readiness belongs to the console that Balanced and Full prepared pipelines for', () => {
  const prepare = (s, change = () => {}) => {
    s.beginPreparation()
    change(s)
    s.process = { kind: 'shaders', active: false }
    s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
    s.finishPreparation()
    return s
  }
  for (const mode of ['full', 'balanced']) {
    const s = fixture()
    s.config.launch.prepareMode = mode
    prepare(s)
    assert.equal(s.shadersReady(), true, mode)
    s.config.launch.console = 'series-x'
    assert.equal(s.shadersReady(), false, mode)
    assert.equal(s.shadersReady('series-s'), true, mode)
    assert.equal(s.shadersReady('series-x'), false, mode)
    s.config.launch.console = 'series-s'
    assert.equal(s.shadersReady(), true, mode)

    // A change while preparing leaves the result with the console it was started for.
    const changed = fixture()
    changed.config.launch.prepareMode = mode
    prepare(changed, s => { s.config.launch.console = 'series-x' })
    assert.equal(changed.shadersReady(), false, mode)
    changed.config.launch.console = 'series-s'
    assert.equal(changed.shadersReady(), true, mode)
  }
  // Fast translates shaders without pipelines, the same for every console.
  const fast = fixture()
  fast.config.launch.prepareMode = 'fast'
  prepare(fast)
  fast.config.launch.console = 'series-x'
  assert.equal(fast.shadersReady(), true)
})

test('cancelling, failure, compatibility, incomplete output and changed paths never auto-launch', () => {
  for (const change of [
    s => { s.process.cancelled = true }, s => { s.process.failed = true }, s => { s.stopping = true },
    s => { s.shaderStats.compatibility = true }, s => { s.shaderStats.ingest('PROGRESS 3/10') },
    s => { s.config.paths.cacheDir = 'changed' }, s => { s.config.paths.gameDir = 'changed' },
  ]) {
    const s = fixture()
    s.beginPreparation()
    s.setPlayWhenDone(true)
    s.process = { kind: 'shaders', active: false }
    change(s)
    assert.equal(s.finishPreparation(), false)
    assert.equal(s.playWhenDone(), false)
    assert.equal(s.shadersReady(), false)
  }
})

test('shader drawer distinguishes preparation, compatibility translation and finishing', () => {
  const s = fixture()
  s.firstRunPending = false
  const drawer = {}, message = {}, cached = {}, result = {}, summary = {}
  Object.assign(s.elements, {
    'shader-drawer': drawer, 'shader-msg': message, 'shader-c-cached': cached,
    'shader-result': result, 'shader-result-text': summary,
  })
  s.process = { kind: 'shaders', active: true }
  const log = text => {
    assert.ok(s.shaderStats.ingest(text))
    s.updateShaderDrawer()
  }
  log('PROGRESS 2/5')
  assert.equal(drawer.hidden, false)
  assert.equal(message.textContent, 'Preparing shaders')
  assert.doesNotMatch(cached.textContent, /[0-9%]/)
  log('PROGRESS 5/5')
  assert.equal(message.textContent, 'Finishing…')
  log('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
  assert.equal(cached.textContent, '3')
  s.process.active = false
  s.shaderResult = { interrupted: false }
  s.updateShaderDrawer()
  assert.equal(drawer.hidden, true)
  assert.equal(result.hidden, false)
  assert.match(summary.textContent, /Cached 3 · Newly translated 2/)

  s.process = { kind: 'shaders', active: true }
  s.shaderResult = undefined
  s.shaderStats = new ShaderStats()
  log('programs 2 translated of 5')
  assert.equal(message.textContent, 'Translating shaders in compatibility mode')
  s.process = { kind: 'play', active: true }
  s.updateShaderDrawer()
  assert.equal(drawer.hidden, true)
})

test('footer shows the current setup, can cancel with missing data, and estimates remaining time off Play', () => {
  const s = fixture()
  const ready = ['Ready to play', 'Series S, DLSS Quality, 1920×1080']
  assert.deepEqual([...s.statusText()], ready)
  s.firstRunPending = true
  assert.deepEqual([...s.statusText()], ready)
  s.firstRunPending = false
  s.extraVariables = { error: 'Use LARP_NAME=value', note: null, prepares: '' }
  assert.deepEqual([...s.statusText()], ['Check Extra variables', ''])
  const marks = {}
  s.elements['foot-status'] = { classList: { toggle: (name, on) => { marks[name] = on } } }
  s.elements['rail-status-text'] = {}
  s.elements['rail-status-detail'] = {}
  s.updateTopbarLiveChip()
  assert.equal(marks['is-error'], true)
  s.extraVariables = undefined
  s.updateTopbarLiveChip()
  assert.equal(marks['is-error'], false)
  delete s.elements['foot-status']
  s.ready = false
  assert.deepEqual([...s.statusText()], ['Finish setup to play', ''])
  s.process = { kind: 'shaders', active: true }
  for (const id of ['topbar-launch', 'prepare-shaders', 'shader-progress', 'play-after-label', 'play-after', 'shader-pct', 'shader-eta']) {
    s.elements[id] = { classList: { toggle() {} }, dataset: {} }
  }
  s.updateActionbar()
  assert.match(s.elements['topbar-launch'].innerHTML, /Cancel/)
  assert.equal(s.elements['topbar-launch'].disabled, false)
  assert.equal(s.elements['play-after'].disabled, true)
  assert.equal(s.elements['shader-eta'].textContent, 'Estimating…')
  s.shaderStats.ingest('PROGRESS 2/5')
  s.updateActionbar()
  assert.equal(s.elements['shader-pct'].textContent, '40%')
  assert.equal(s.elements['shader-eta'].textContent, 'About 15000 left')
  s.ready = true
  s.process = { kind: 'play', active: true }
  assert.deepEqual([...s.statusText()], ['Running · 10000', ''])
  s.process = { kind: 'play', active: false, failed: true, crash: {} }
  s.process.crash = null
})

test('the shader button says when shaders are ready and hides while anything runs', () => {
  const s = fixture()
  for (const id of ['topbar-launch', 'prepare-shaders', 'shader-progress', 'play-after-label', 'play-after']) {
    s.elements[id] = { classList: { toggle() {} }, dataset: {} }
  }
  const button = s.elements['prepare-shaders']
  s.updateActionbar()
  assert.equal(button.innerHTML, 'shaders<span>Prepare shaders</span>')
  assert.equal(button.dataset.done, 'false')
  s.beginPreparation()
  s.process = { kind: 'shaders', active: true }
  s.updateActionbar()
  assert.equal(button.hidden, true)
  s.process.active = false
  s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
  s.finishPreparation()
  s.updateActionbar()
  assert.equal(button.hidden, false)
  assert.equal(button.innerHTML, 'check<span>Shaders ready</span>')
  assert.equal(button.dataset.done, 'true')
  s.values.depth_of_field = 'off'
  s.updateActionbar()
  assert.equal(button.dataset.done, 'false')
})

test('a finished preparation is saved and counts again after a restart', async () => {
  const s = fixture()
  s.hardware = { gpu: 'RTX', driverVersion: '1.2' }
  s.beginPreparation()
  s.process = { kind: 'shaders', active: false }
  s.shaderStats.ingest('prepared 5/5 shaders (3 cached, 2 newly translated, 3 pipelines, 0 skipped)')
  s.finishPreparation()
  const [name, saved] = s.calls.at(-1)
  assert.deepEqual([name, saved.driver], ['save_preparation', 'RTX 1.2'])
  const next = fixture()
  next.saved = [saved.inputs]
  assert.equal(next.shadersReady(), false)
  await next.loadPreparation()
  assert.equal(next.shadersReady(), true)
  next.config.paths.cacheDir = 'changed'
  assert.equal(next.shadersReady(), false)
})

test('busy footer identifies the package and percentage regardless of prior failures', () => {
  const s = fixture()
  s.process = { active: false, failed: true }
  s.runtimeBusy = true
  s.starting = true
  s.packages = [{ id: 'fsr', title: 'AMD FidelityFX FSR' }]
  s.runtimeProgress = { id: 'fsr', message: 'Downloading', bytes: 6, total: 10 }
  assert.equal(s.statusText()[0], 'Installing AMD FidelityFX FSR… · 60%')
})

test('inline downloads require a known missing runtime and never offer DLSS on another GPU', () => {
  const s = fixture()
  assert.equal(s.runtimeNote('dlss'), '')
  s.runtimesChecked = true
  s.packages = [{ id: 'xess', status: 'Missing' }]
  s.values.frame_generator = 'dlss'
  assert.equal(s.runtimeNote('dlss'), '')
  s.values.frame_generation = '3x'
  assert.match(s.runtimeNote('dlss'), /data-action="install-dlss-fg"/)
  assert.match(s.runtimeNote('xess'), /data-runtime="xess"/)
  s.packages = ['streamline', 'mfg', 'dlss', 'xess'].map(id => ({ id, status: 'Verified' }))
  assert.equal(s.runtimeNote('dlss'), '')
  assert.equal(s.runtimeNote('xess'), '')
  s.isNvidiaGpu = () => false
  s.packages = [{ id: 'mfg', status: 'Missing' }]
  assert.equal(s.runtimeNote('dlss'), '')
})

test('inline install targets only the active provider, including Auto and a custom unlocker', () => {
  for (const [arch, multiplier, mode, custom, expected] of [
    ['ada', '2x', 'off', '', []], ['blackwell', '4x', 'off', '', []],
    ['ada', '3x', 'off', '', ['mfg']], ['turing', '2x', 'off', 'custom.dll', []],
    ['ampere', '2x', 'm-perf', '', ['dlss-int8']], ['ampere', '2x', 'off', '', ['mfg']],
  ]) {
    const s = fixture()
    s.runtimesChecked = true
    s.hardware.arch = arch
    s.values.frame_generation = multiplier
    Object.assign(s.config.launch, { useMfgUnlocker: true, mfgUnlocker: custom, dlssInt8: mode })
    s.packages = ['streamline', 'dlss', 'mfg', 'dlss-int8'].map(id =>
      ({ id, status: ['dlss', 'streamline'].includes(id) ? 'Verified' : 'Missing' }))
    assert.deepEqual([...s.dlssFgStackState().missingIds], expected)
    assert.equal(s.runtimeNote('dlss').includes('MFG Unlocker'), expected.includes('mfg'))
    assert.equal(s.runtimeNote('dlss').includes('DLSS INT8'), expected.includes('dlss-int8'))
    s.packages[0].status = 'Missing'
    assert.deepEqual([...s.dlssFgStackState().missingIds], ['streamline', ...expected])
    // Only the INT8 proxy needs these packages with frame generation off or FSR active.
    const standby = ['turing', 'ampere'].includes(arch) && mode !== 'off'
    for (const values of [{ frame_generator: 'fsr' }, { frame_generator: 'dlss', frame_generation: 'off' }]) {
      Object.assign(s.values, values)
      assert.deepEqual([...s.dlssFgStackState().missingIds], standby ? ['streamline', ...expected] : [], arch)
      assert.equal(s.runtimeNote('dlss').includes('data-action="install-dlss-fg"'), standby, arch)
    }
    // openNR keeps the unlocker out. INT8 stays.
    s.values.neural_rendering = 'on'
    assert.deepEqual([...s.dlssFgStackState().missingIds], standby ? ['streamline', ...expected] : [], arch)
    s.values.neural_rendering = 'off'
    Object.assign(s.values, { frame_generator: 'xess', frame_generation: multiplier })
    assert.deepEqual([...s.dlssFgStackState().missingIds], [], arch)
  }
})

test('Play and Settings install only missing components and preserve a custom graphics mix', async () => {
  for (const tab of ['Play', 'Settings']) {
    const s = fixture()
    s.tab = tab
    s.runtimesChecked = true
    s.packages = [{ id: 'dlss', status: 'Verified' }, { id: 'mfg', status: 'Installed' }, { id: 'streamline', status: 'Missing' }]
    s.config.launch.useMfgUnlocker = true
    Object.assign(s.values, {
      frame_generation: '3x', frame_generator: 'dlss', upscaler: 'fsr', upscaler_mode: 'performance', reflex: 'off',
    })
    const before = structuredClone([s.config, s.values])
    const installs = []
    s.installRuntimeIds = async ids => {
      installs.push(...ids)
      for (const pkg of s.packages) if (ids.includes(pkg.id)) pkg.status = 'Verified'
    }
    const note = s.runtimeNote('dlss')
    assert.match(note, /Install Streamline \+ MFG Unlocker/)
    assert.equal(note.match(/data-action="install-dlss-fg"/g)?.length, 1)
    await s.runAction('install-dlss-fg', { dataset: {} })
    assert.deepEqual(installs, ['streamline', 'mfg'])
    assert.deepEqual([s.config, s.values], before)
    assert.deepEqual(s.writes, [])
    assert.equal(s.runtimeNote('dlss'), '')
  }
})

test('Play can join an automatic runtime download while manual installation and preparation stay exclusive', () => {
  const s = fixture()
  for (const id of ['topbar-launch', 'prepare-shaders', 'shader-progress', 'play-after-label', 'play-after']) {
    s.elements[id] = { classList: { toggle() {} }, dataset: {} }
  }
  s.runtimeBusy = true
  s.updateActionbar()
  assert.equal(s.elements['topbar-launch'].disabled, true)
  s.runtimeBusy = false
  s.runtimeAuto = { active: Promise.resolve([]) }
  s.packages = [{ id: 'dlss', title: 'DLSS' }]
  s.runtimeProgress = { id: 'dlss', bytes: 44, total: 100 }
  for (s.starting of [false, true]) {
    s.updateActionbar()
    assert.equal(s.elements['topbar-launch'].disabled, false)
    assert.match(s.elements['topbar-launch'].innerHTML, s.starting ? /Play now/ : /Play</)
    assert.equal(s.statusText()[0], s.starting ? 'Installing… then starting · 44%' : 'Installing DLSS… · 44%')
  }
  s.runtimeAuto.canceling = true
  s.updateActionbar()
  assert.equal(s.elements['topbar-launch'].disabled, true)
})

test('DLSS frame generation needs Streamline only with FSR or TAAU upscaling on Ada at 2×', () => {
  for (const upscaler of ['fsr', 'off']) {
    const s = fixture()
    s.runtimesChecked = true
    Object.assign(s.values, { upscaler, frame_generation: '2x', frame_generator: 'dlss' })
    s.packages = [{ id: 'dlss', status: 'Missing' }, { id: 'streamline', status: 'Verified' }]
    assert.deepEqual([...s.dlssFgStackState().missingIds], [])
    assert.equal(s.runtimeNote('dlss'), '')
    s.packages[1].status = 'Missing'
    assert.deepEqual([...s.dlssFgStackState().missingIds], ['streamline'])
  }
})

test('a failed game file check replaces idle readiness until the next successful check', () => {
  const s = fixture()
  s.setupChecks = [{ id: 'gamefiles', status: 'bad' }]
  assert.deepEqual([...s.statusText()], ['Game files · Fix needed', 'See System'])
  assert.equal(s.firstRunReady(), true)
  s.process = { active: true, kind: 'play' }
  assert.match(s.statusText()[0], /^Running/)
  s.process = undefined
  s.setupChecks = [{ id: 'gamefiles', status: 'ok' }, { id: 'driver', status: 'bad' }]
  assert.equal(s.statusText()[0], 'Ready to play')
})
