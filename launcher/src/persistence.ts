import { segmentedTitleControls, titleSwitchOff } from './controls'
import { flashSaved, setNotice, updateSyncPill } from './feedback'
import { bindingKeyId, shortcutConflict } from './pages/settings/bindings'
import { settingCopy } from './pages/settings/copy'
import { el, formatChoiceLabel, frameGenerationOptions, settingValue } from './render'
import { vendor } from './runtimePlan'
import { state } from './state'
import type { Theme, Values } from './types'
import { views } from './views'
import { invoke } from '@tauri-apps/api/core'

function reportSaveFailure(error: unknown, retry?: () => Promise<void>): void {
  // flushPendingWrites tracks failure identity independently of the visible feedback.
  state.lastSaveFailure = { error }
  if (state.saveFlashTimer !== undefined) window.clearTimeout(state.saveFlashTimer)
  state.saveFlashText = ''
  const hasStatus = !!el('settings-sync-pill')
  if (hasStatus) {
    state.saveError = { message: String(error), retry }
    updateSyncPill()
  }
  // Keep detailed instructions for failures that need a manual fix.
  if (!hasStatus || !retry) setNotice(error, true)
}

type ConfigEdit = { key: 'dataDir' | 'cacheDir' | 'larpExe' | 'gameDir' | 'shaderReplace', value: string } | { key: 'rememberWindowState', value: boolean }

function saveConfig(flashLabel?: string, edit?: ConfigEdit, retryEdit?: () => Promise<void>): Promise<void> {
  const snapshot = structuredClone(state.config)
  state.saveError = undefined
  state.savingCount++
  updateSyncPill()
  const write = state.configQueue.then(async () => {
    // Resolve staged fields when the queued write starts. A failed edit must
    // never redirect an update or leak into a later, unrelated save.
    snapshot.paths.dataDir = state.config.paths.dataDir
    snapshot.paths.cacheDir = state.config.paths.cacheDir
    snapshot.paths.larpExe = state.config.paths.larpExe
    snapshot.paths.gameDir = state.config.paths.gameDir
    snapshot.paths.shaderReplace = state.config.paths.shaderReplace
    snapshot.rememberWindowState = state.config.rememberWindowState
    if (edit?.key === 'rememberWindowState') snapshot.rememberWindowState = edit.value
    else if (edit) snapshot.paths[edit.key] = edit.value
    await invoke<void>('save_config', { config: snapshot })
    if (edit?.key === 'rememberWindowState') state.config.rememberWindowState = edit.value
    else if (edit) state.config.paths[edit.key] = edit.value
  })
  state.configQueue = write
    .then(() => {
      if (edit?.key !== 'larpExe') state.runtimeAuto?.changed()
      if (flashLabel) flashSaved(`Saved · ${flashLabel}`)
    })
    .catch(error => {
      // Paths and runners require their own validation and follow-up effects.
      // Retry ordinary changes against the latest config, never the old snapshot.
      const retry = edit ? retryEdit : () => saveConfig(flashLabel ?? 'Settings').catch(() => undefined)
      reportSaveFailure(error, retry)
    })
    .finally(() => {
      state.savingCount = Math.max(0, state.savingCount - 1)
      updateSyncPill()
    })
  return write
}

function flushSettingWrites(flashLabel?: string): Promise<void> {
  window.clearTimeout(state.settingFlushTimer)
  state.settingFlushTimer = undefined
  const batch = { ...state.pendingSettingWrites }
  const keys = Object.keys(batch)
  if (!keys.length) return state.settingsQueue
  state.pendingSettingWrites = {}

  if (!state.config.paths.dataDir) {
    reportSaveFailure('Set the data folder in Settings → Launcher → Folders to save settings.ini.')
    return Promise.resolve()
  }

  state.saveError = undefined
  state.savingCount++
  const request = ++state.settingsRequest
  updateSyncPill()
  const dataDir = state.config.paths.dataDir
  const write = state.settingsQueue.then(() => invoke<Values>('save_settings', { dataDir, changes: batch }))
  let failed = false
  state.settingsQueue = write
    .then(result => {
      if (request !== state.settingsRequest) return
      state.values = result
      state.runtimeAuto?.changed()
      if (flashLabel) flashSaved(`Saved · ${flashLabel}`)
    })
    .catch(error => {
      failed = true
      // Never offer an older batch over an edit that has already superseded it.
      const retry = request !== state.settingsRequest ? undefined : async () => {
        if (dataDir !== state.config.paths.dataDir || Object.keys(state.pendingSettingWrites).length) return
        state.pendingSettingWrites = { ...batch }
        await flushSettingWrites(flashLabel ?? 'Settings')
        views.refreshSettingsViewPreservingFocus()
      }
      reportSaveFailure(error, retry)
    })
    .finally(() => {
      state.savingCount = Math.max(0, state.savingCount - 1)
      updateSyncPill()
      if (failed) void refreshSettings()
    })
  return state.settingsQueue
}

function saveTitleSetting(key: string, nextValue: string, label?: string, debounceMs = 0): void {
  if (nextValue !== 'default' && ['panel_key', 'menu_key', 'first_person_key'].includes(key)) {
    if (nextValue !== 'off' && (shortcutConflict(state.values, nextValue, key) ||
      (nextValue !== 'f10' && Object.values(state.bindingsState?.keys ?? {}).flat().some(k => bindingKeyId(k) === bindingKeyId(nextValue))))) {
      setNotice('That key is already in use.', true)
      views.drawSettingsTabContent()
      return
    }
  }
  state.settingsRequest++ // Invalidate older reads and writes even while this edit is debounced.
  if (nextValue === 'default') delete state.values[key]
  else state.values[key] = nextValue
  state.pendingSettingWrites[key] = nextValue

  // An unidentified GPU may still support DLSS. Preserve its multiplier on Auto.
  if (key === 'frame_generator' && (nextValue !== 'default' || vendor(state.hardware) !== 'unknown')) {
    const fg = settingValue('frame_generation')
    if (frameGenerationOptions().some(opt => opt.value === fg && opt.disabled)) {
      state.values.frame_generation = '2x'
      state.pendingSettingWrites.frame_generation = '2x'
    }
  }

  const readable = label ?? settingCopy[key]?.label ?? state.definitions.get(key)?.label ?? key
  // A default write can mean Off, Borderless or Full depending on the control.
  const option = segmentedTitleControls[key]?.find(opt => opt.matches?.includes(nextValue) ?? opt.value === nextValue)
  const valLabel = option ? option.label
    : titleSwitchOff[key] === nextValue ? 'Off' : formatChoiceLabel(nextValue)
  const flashMsg = `${readable}: ${valLabel}`

  if (debounceMs > 0) {
    window.clearTimeout(state.settingFlushTimer)
    state.settingFlushTimer = window.setTimeout(() => {
      void flushSettingWrites(flashMsg)
    }, debounceMs)
  } else {
    void flushSettingWrites(flashMsg)
  }
}

async function setTheme(theme: Theme): Promise<void> {
  state.config.theme = theme
  document.documentElement.dataset.theme = theme
  views.drawSettingsTabContent()
  await saveConfig('Theme')
}

async function refreshSettings(report = false): Promise<void> {
  if (state.savingCount > 0 || Object.keys(state.pendingSettingWrites).length > 0 || !state.config.paths.dataDir) return
  const request = ++state.settingsRequest
  try {
    const snapshot = await invoke<Values>('load_settings', { dataDir: state.config.paths.dataDir })
    if (request !== state.settingsRequest) return
    const changed = !state.settingsLoaded || JSON.stringify(snapshot) !== JSON.stringify(state.values)
    state.settingsLoaded = true
    state.values = snapshot
    if (changed) {
      state.runtimeAuto?.changed()
      if (state.tab === 'Play') views.updateQuickGraphics()
      else if (state.tab === 'Settings' && (state.search || state.changedOnly || state.settingsTab !== 'launcher')) views.refreshSettingsViewPreservingFocus()
    }
    if (report) setNotice('Reloaded settings.ini from disk.')
  } catch (error) {
    if (report && request === state.settingsRequest) setNotice(error, true)
  }
}

export {
  flushSettingWrites,
  refreshSettings,
  reportSaveFailure,
  saveConfig,
  saveTitleSetting,
  setTheme,
}
