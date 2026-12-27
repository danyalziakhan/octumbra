import { refreshDisplays } from '../../displays'
import { checkExtraVariables } from '../../extra-variables'
import { flashSaved } from '../../feedback'
import { clearConsoleUndo, consoleProfileEdit } from '../../console-profile'
import { flushSettingWrites, saveConfig, setTheme } from '../../persistence'
import { isFieldModified, resetValue } from '../../render'
import { state } from '../../state'
import { esc } from '../../ui'
import { views } from '../../views'
import { persistBindings, refreshBindings } from '../keybinds'
import { remapActionMoved, stageRemapReset } from '../remap'
import { bindingDefaults, bindingChanged, resetBinding } from './bindings'
import { settingsSections, type Section } from './sections'

export function changedSettings(sections: Section[]): Set<string> {
  const changed = new Set<string>()
  for (const section of sections) {
    for (const key of section.keys) {
      if (section.id === 'keybinds' || Object.hasOwn(bindingDefaults, key)) {
        if (state.bindingsState && bindingChanged(state.bindingsState, key)) changed.add(key)
      } else if (key.startsWith('pad:')) {
        if (remapActionMoved(key)) changed.add(key)
      } else if (key === 'theme') {
        if (state.config.theme !== 'dark') changed.add(key)
      } else if (key === 'rememberWindowState') {
        if (state.config.rememberWindowState === false) changed.add(key)
      } else if (key === 'bindings' || key === 'shaderReplace') {
        // Required install paths have no factory value. Optional overrides do.
        if (state.config.paths[key]) changed.add(key)
      } else if ((state.definitions.has(key) || Object.hasOwn(state.boot.defaultLaunch, key)) && isFieldModified(key)) {
        changed.add(key)
      }
    }
  }
  return changed
}

type ResetHooks = {
  changePath: (key: 'bindings' | 'shaderReplace', value: string) => Promise<boolean>
}

function confirmSection(label: string): Promise<boolean> {
  const dialog = document.createElement('dialog')
  dialog.className = 'version-picker reset-section-dialog'
  dialog.setAttribute('aria-labelledby', 'reset-heading')
  dialog.innerHTML = `<form method="dialog">
    <h2 id="reset-heading">Reset ${esc(label)} to defaults?</h2>
    <div class="version-actions">
      <button type="submit" value="cancel" class="btn" autofocus>Cancel</button>
      <button type="submit" value="reset" class="btn primary">Reset section</button>
    </div>
  </form>`
  document.body.append(dialog)
  return new Promise(resolve => {
    dialog.addEventListener('close', () => {
      dialog.remove()
      resolve(dialog.returnValue === 'reset')
    }, { once: true })
    dialog.showModal()
  })
}

export async function resetActiveSettingsTab(hooks: ResetHooks): Promise<void> {
  const sections = settingsSections()
  const section = sections.find(item => item.id === state.settingsTab)!
  if (state.search.trim() || state.changedOnly || !await confirmSection(section.label)) return
  if (state.tab !== 'Settings' || state.settingsTab !== section.id) return
  if (section.id === 'keybinds') {
    state.capturingBind = null
    if (state.bindingsLoading) return
    if (!state.bindingsState) {
      // A malformed file still has a digest. Retry a failed read first so
      // reset never replaces an unseen revision or a newly repaired file.
      if (!state.bindingsSource) await refreshBindings(true)
      if (state.bindingsError && state.bindingsSource && !state.bindingsState) {
        await persistBindings('Keybinds reset', true)
      }
      return
    }
    for (const key of section.keys) resetBinding(state.bindingsState, key)
    await persistBindings('Keybinds reset')
    views.drawSettingsTabContent()
    return
  }
  const changed = changedSettings(sections)
  const keys = section.keys.filter(key => changed.has(key))
  let launchChanged = false
  let bindingsChanged = false
  if (section.id === 'advanced') {
    clearConsoleUndo()
    // The console goes back to its default as well, so take the levels of that one.
    const { settings } = consoleProfileEdit(state.boot.defaultLaunch.console)
    Object.assign(state.values, settings)
    Object.assign(state.pendingSettingWrites, settings)
  }
  // The actions' buttons, in every seat's set.
  if (keys.some(key => key.startsWith('pad:'))) stageRemapReset()
  for (const key of keys) {
    if (key.startsWith('pad:')) continue
    if (section.id === 'controls' && state.bindingsState && Object.hasOwn(bindingDefaults, key)) {
      resetBinding(state.bindingsState, key)
      bindingsChanged = true
    } else if (Object.hasOwn(state.boot.defaultLaunch, key)) {
      Object.assign(state.config.launch, { [key]: state.boot.defaultLaunch[key as keyof typeof state.boot.defaultLaunch] })
      launchChanged = true
    } else if (state.definitions.get(key)?.consoleLevels) {
      continue
    } else if (state.definitions.has(key)) {
      const value = resetValue(key)
      if (value === 'default') delete state.values[key]
      else state.values[key] = value
      state.pendingSettingWrites[key] = value
    }
  }
  const label = `${section.label} reset`
  const writes: Promise<void>[] = [flushSettingWrites(label)]
  if (launchChanged) writes.push(saveConfig(label))
  if (keys.includes('gameDisplay')) void refreshDisplays()
  if (keys.includes('extraVariables')) void checkExtraVariables()
  if (bindingsChanged) writes.push(persistBindings(label))
  views.drawSettingsTabContent()
  await Promise.all(writes)
  for (const key of keys) {
    if (key.startsWith('pad:') || (bindingsChanged && Object.hasOwn(bindingDefaults, key))) continue
    if (!state.definitions.has(key) && !Object.hasOwn(state.boot.defaultLaunch, key)) await resetSetting(key, hooks)
  }
}

export async function resetSetting(key: string, hooks: ResetHooks): Promise<void> {
  if (key === 'bindings' || key === 'shaderReplace') {
    await hooks.changePath(key, '')
    return
  }
  if (key === 'rememberWindowState') {
    await saveConfig(undefined, { key, value: true })
    flashSaved('Saved')
  } else if (key === 'theme') {
    await setTheme('dark')
  } else if (state.bindingsState) {
    resetBinding(state.bindingsState, key)
    void persistBindings('Keybind saved')
  }
  views.drawSettingsTabContent()
}
