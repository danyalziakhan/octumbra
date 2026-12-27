import assert from 'node:assert/strict'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'
import { segmentedTitleControls } from '../src/controls.ts'
import { runtimePlan } from '../src/runtimePlan.ts'

const names = [
  'esc', 'larpRootDir', 'openRuntimeFolder', 'changedSettings', 'settingValue', 'titleLevel', 'isSeriesS', 'isFieldModified',
  'isTitleModified', 'isLaunchModified', 'isAutoDefault',
  'resetValue', 'cardChoice', 'vendor', 'consoleColumn',
]
const functions = statements.filter(n => ts.isFunctionDeclaration(n) && names.includes(n.name.text))
assert.equal(functions.length, names.length)
const script = launcherScript(functions.map(n => n.getText().replace(/^export /, '')).join('\n'))

function fixture() {
  const calls = []
  const config = {
    launch: {}, paths: { larpExe: '/install/octumbra.exe', gameDir: '/game' },
  }
  const platform = { requiredChecks: [], actions: [], runtimeDir: '/install', core: config.paths.larpExe }
  const s = {
    segmentedTitleControls,
    syncDropdowns() {}, dropdownTarget: field => field,
    calls, config, boot: { config, platform }, structuredClone, icons: {},
    values: { frame_generation: '2x' }, pendingSettingWrites: {}, savingCount: 0, configQueue: Promise.resolve(),
    updateSyncPill() {}, flashSaved() {}, updateChrome() {}, redraw() {}, flushPendingWrites() {},
    reportSaveFailure(error) { calls.push(['failure', error]) },
    bindingDefaults: {}, definitions: new Map(), search: '', settingsTab: 'launcher', launchAfter: false, focusAfterStart: false,
    playWhenDone: () => false, updateTopbarLiveChip() {}, updateShaderDrawer() {}, renderPane() {},
    setupChecks: [], setupRevision: 0, ready: true, tab: 'Settings',
    document: { getElementById() {}, querySelectorAll() { return [] }, querySelector() {}, body: {}, activeElement: null },
    drawSettingsTabContent() {}, syncSettingsCounts() {}, updateSetupBadge() {}, settingValue: () => '', setNotice() {},
    pathsReady: () => true,
    backendText: String, isBusyProcess: () => false,
    invoke: async (key, args) => { calls.push([key, args]) },
  }
  runInNewContext(script, s)
  return s
}

test('System opens the selected component or root by ID and never asks for a directory', async () => {
  const s = fixture()
  await s.openRuntimeFolder('dlss')
  await s.openRuntimeFolder('')
  assert.deepEqual(structuredClone(s.calls), [
    ['open_runtime_folder', { larpExe: '/install/octumbra.exe', id: 'dlss' }],
    ['open_runtime_folder', { larpExe: '/install/octumbra.exe', id: null }],
  ])
})

test('Agility is recommended', () => {
  const catalog = [{ id: 'agility' }, { id: 'sdl' }]
  assert.deepEqual(runtimePlan(catalog, undefined, {}).recommended, catalog)
})

test('a default saved under its own name does not count as changed', () => {
  const s = fixture()
  for (const [key, same, other] of [['texture_sharpness', 'sharp', 'soft'], ['anisotropic_filtering', 'on', 'off']]) {
    s.definitions.set(key, { key, startChoice: same })
    for (const [value, modified] of [['default', false], [same, false], [other, true]]) {
      s.values[key] = value
      assert.equal(s.isTitleModified(key), modified, key + ' ' + value)
    }
  }
})

test('First-person view counts as changed only when enabled', () => {
  const s = fixture()
  s.config.launch.console = 'series-s'
  s.boot.defaultLaunch = {}
  s.definitions.set('first_person', { key: 'first_person' })
  const sections = [{ id: 'picture', keys: ['first_person'] }]
  s.definitions.get('first_person').startChoice = 'off'
  for (const [value, modified] of [['default', false], ['on', true], ['vehicles', true], ['off', false]]) {
    s.values.first_person = value
    assert.equal(s.isTitleModified('first_person'), modified, value)
    assert.equal(s.changedSettings(sections).has('first_person'), modified, value)
  }
  s.pendingSettingWrites.first_person = 'on'
  assert.equal(s.changedSettings(sections).has('first_person'), true)
  s.pendingSettingWrites.first_person = 'off'
  assert.equal(s.changedSettings(sections).has('first_person'), false)
})
