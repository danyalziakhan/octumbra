import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'
import { outputSize } from '../src/controls.ts'
import { statements } from './launcher-source.mjs'

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.endsWith('.css')) return { url: 'data:text/javascript,', shortCircuit: true }
    return next(/^\.(?!.*\.(ts|js|json)$)/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
let answer = () => assert.fail('no call expected')
const calls = []
globalThis.window = { __TAURI_INTERNALS__: { invoke: async (command, args) => {
  calls.push([command, args])
  return answer(command, args)
} } }
const { state } = await import('../src/state.ts')
const { connectViews } = await import('../src/views.ts')
const { gameDisplayOptions, refreshDisplays } = await import('../src/displays.ts')
const { renderFieldByKey } = await import('../src/render.ts')
const { changedSettings } = await import('../src/pages/settings/defaults.ts')
const { saveConfig } = await import('../src/persistence.ts')
const { setLaunchOptionValue } = await import('../src/pages/settings.ts')
const { settingsSections } = await import('../src/pages/settings/sections.ts')

const LEFT = String.raw`\\?\DISPLAY#DEL41A8#uid1`, RIGHT = String.raw`\\?\DISPLAY#DEL41A8#uid2`
const display = (number, id, name, width = 2560, height = 1440) =>
  ({ id, device: String.raw`\\.\DISPLAY` + number, name, width, height, primary: number === 1, number })
const twins = [display(1, LEFT, 'DELL U2720Q'), display(2, RIGHT, 'DELL U2720Q')]
let redraws = 0
connectViews({ refreshSettingsViewPreservingFocus() { redraws++ }, refreshProfileControls() {}, updateChrome() {} })

function setup(gameDisplay, displays, gameDisplayName = '') {
  const launch = { console: 'series-x', resolution: 'default', ultrawide: false }
  state.boot = { defaultLaunch: { ...launch, gameDisplay: 'last', gameDisplayName: '' } }
  state.config = { activeProfile: 'Default', profiles: {}, language: 'en', theme: { preset: 'ember', colors: {} },
    paths: { dataDir: 'D:\\data' }, launch: { ...launch, gameDisplay, gameDisplayName } }
  state.displays = displays
  state.hardware = { displayWidth: 3840, displayHeight: 2160 }
  state.hardwarePending = false
  redraws = 0
  calls.length = 0
}
const selected = html => [...html.matchAll(/<option value="([^"]*)" selected>([^<]*)</g)].map(m => m.slice(1))

test('the list names each display once and tells identical monitors apart', () => {
  setup('last', [...twins, display(3, String.raw`\\.\DISPLAY3`, '', 1920, 1080)])
  assert.deepEqual(gameDisplayOptions().map(([, label]) => label), [
    'Last used', 'Primary display', '1: DELL U2720Q (2560×1440)', '2: DELL U2720Q (2560×1440)', 'Display 3 (1920×1080)',
  ])
  assert.equal(new Set(gameDisplayOptions().map(([value]) => value)).size, 5)
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')), [['last', 'Last used']])
  assert.deepEqual(settingsSections([]).find(s => s.id === 'display').keys.slice(0, 2), ['display_mode', 'gameDisplay'])
})

test('a disconnected choice stays selected and is marked only once the displays are known', () => {
  setup(RIGHT, undefined, 'DELL U2720Q')
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')), [[RIGHT, 'DELL U2720Q']])
  state.displays = twins.slice(0, 1)
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')), [[RIGHT, 'DELL U2720Q (disconnected)']])
  state.config.launch.gameDisplayName = ''
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')), [[RIGHT, 'Unknown display (disconnected)']])
  state.displays = twins
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')), [[RIGHT, '2: DELL U2720Q (2560×1440)']])
  // Saved while Windows told only the GDI name.
  state.config.launch.gameDisplay = String.raw`\\.\display2`
  assert.deepEqual(selected(renderFieldByKey('gameDisplay')).map(([, label]) => label), ['2: DELL U2720Q (2560×1440)'])
  assert.equal(gameDisplayOptions().length, 4)
})

test('monitor names and ids are escaped', () => {
  const evil = '"><img src=x onerror=alert(1)>'
  setup(evil, [display(1, LEFT + evil, evil)], evil)
  const html = renderFieldByKey('gameDisplay')
  assert.ok(!html.includes('<img') && html.includes('&lt;img'))
})

test('Auto resolution follows the display the game opens on', async () => {
  setup(RIGHT, undefined)
  const size = () => outputSize('series-x', 'default', state.hardware, false)
  assert.equal(size(), '3840x2160')
  answer = () => ({ displays: twins, width: 2560, height: 1440 })
  await refreshDisplays()
  assert.deepEqual(calls, [['game_displays', { choice: RIGHT, dataDir: 'D:\\data' }]])
  assert.equal(size(), '2560x1440')
  assert.equal(redraws, 1)
  await refreshDisplays()
  assert.equal(redraws, 1, 'nothing changed')
  // An answer for an earlier choice cannot replace a later one.
  const first = Promise.withResolvers()
  answer = () => first.promise
  const slow = refreshDisplays()
  answer = () => ({ displays: twins, width: 1920, height: 1080 })
  await refreshDisplays()
  first.resolve({ displays: [], width: 3840, height: 2160 })
  await slow
  assert.equal(size(), '1920x1080')
  assert.equal(state.displays.length, 2)
  answer = () => { throw new Error('unavailable') }
  await refreshDisplays()
  assert.equal(size(), '1920x1080')
})

test('choosing a display keeps its name for when it is disconnected', async () => {
  setup('last', twins)
  // The save indicators have no page here.
  globalThis.document = { getElementById: () => null, querySelector: () => null, querySelectorAll: () => [] }
  answer = command => command === 'game_displays' ? { displays: twins, width: 2560, height: 1440 } : undefined
  setLaunchOptionValue('gameDisplay', RIGHT)
  await state.configQueue
  const saved = calls.find(([command]) => command === 'save_config')[1].config.launch
  assert.deepEqual([saved.gameDisplay, saved.gameDisplayName], [RIGHT, 'DELL U2720Q'])
  assert.equal(calls.find(([command]) => command === 'game_displays')[1].choice, RIGHT)
  setLaunchOptionValue('gameDisplay', 'primary')
  await state.configQueue
  assert.equal(state.config.launch.gameDisplayName, '')
})

