import { outputSize } from './controls'
import { flushSettingWrites, saveConfig } from './persistence'
import { consoleColumn, isTitleModified, resetValue, settingValue } from './render'
import { state } from './state'
import type { LaunchOptions, Values } from './types'
import { views } from './views'

type Edit = { launch: Partial<LaunchOptions>; settings: Values }

const consoles = ['series-s', 'series-x', 'ps5-pro']
export const defaultConsole = 'ps5-pro'

export function activeConsoleProfile(): string {
  return consoles[consoleColumn()]
}

// Engine tweaks only. The player's other settings are never part of a console choice.
export function consoleProfileEdit(id: string): Edit {
  const settings: Values = {}
  for (const { key, consoleLevels } of state.definitions.values()) {
    if (consoleLevels) settings[key] = consoleLevels[consoles.indexOf(id)]
  }
  return { launch: { console: id === 'ps5-pro' ? 'series-x' : id }, settings }
}

// Auto resolution follows the console. Write down what it gives now, so that a console choice does not change it.
function keepAutoResolution({ launch }: Edit): void {
  const { console: from, resolution, ultrawide } = state.config.launch
  const to = launch.console ?? from
  if (to === from) return
  const size = outputSize(from, resolution, state.hardware, ultrawide)
  if (outputSize(to, resolution, state.hardware, ultrawide) !== size) launch.resolution = size
}

function applyEdit({ launch, settings }: Edit, label: string): void {
  if (Object.keys(launch).length) {
    Object.assign(state.config.launch, launch)
    void saveConfig(Object.keys(settings).length ? undefined : label).catch(() => undefined) // saveConfig reports the error.
  }
  if (!Object.keys(settings).length) return
  for (const [key, value] of Object.entries(settings)) {
    state.pendingSettingWrites[key] = value
    if (value === 'default') delete state.values[key]
    else state.values[key] = value
  }
  void flushSettingWrites(label)
}

// Capture only keys owned by that edit, including missing INI overrides.
function savedValues(edit: Edit): Edit {
  const launch = state.config.launch
  return {
    launch: Object.fromEntries(Object.keys(edit.launch).map(key => [key, launch[key as keyof LaunchOptions]])),
    settings: Object.fromEntries(Object.keys(edit.settings).map(key => [key, settingValue(key, 'saved')])),
  }
}

let lastChoice: { dataDir: string; undo: Edit; chosen: Edit } | undefined

export function canUndoConsole(): boolean {
  return lastChoice?.dataDir === state.config.paths.dataDir
}

export function clearConsoleUndo(): void {
  lastChoice = undefined
}

export function applyConsoleProfile(id: string): void {
  if (!consoles.includes(id) || state.hardwarePending || !state.settingsLoaded) return
  const edit = consoleProfileEdit(id)
  keepAutoResolution(edit)
  const undo = savedValues(edit)
  applyEdit(edit, 'Console quality')
  lastChoice = { dataDir: state.config.paths.dataDir, undo, chosen: savedValues(edit) }
  views.refreshSettingsViewPreservingFocus()
}

export function undoConsole(): void {
  if (!canUndoConsole()) return
  const { undo, chosen } = lastChoice!
  // What was changed since the choice stays.
  const now = savedValues(chosen)
  const unchanged = (part: keyof Edit) => Object.fromEntries(Object.entries(undo[part])
    .filter(([key]) => (now[part] as Record<string, unknown>)[key] === (chosen[part] as Record<string, unknown>)[key]))
  applyEdit({ launch: unchanged('launch'), settings: unchanged('settings') } as Edit, 'Undo')
  lastChoice = undefined
  views.refreshSettingsViewPreservingFocus()
}

/** Tweaks that differ from the chosen console. */
export function engineOverrides(): string[] {
  const column = consoleColumn()
  return [...state.definitions.values()]
    .filter(def => def.consoleLevels && settingValue(def.key, 'saved') !== def.consoleLevels[column]).map(def => def.key)
}

/** Tweaks that differ from what Octumbra comes with. */
export function changedTweaks(): string[] {
  return [...state.definitions.values()].filter(def => def.consoleLevels && isTitleModified(def.key)).map(def => def.key)
}

export function resetEngineOverrides(): void {
  const settings = Object.fromEntries(changedTweaks().map(key => [key, resetValue(key)]))
  applyEdit({ launch: {}, settings }, 'Reset')
  views.refreshSettingsViewPreservingFocus()
}
