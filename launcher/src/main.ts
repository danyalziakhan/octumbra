import type { DiagnosticLogLine, DiagnosticStatus } from './api/diagnostics'
import { listenForProcessStatus } from './api/launcherShell'
import { fovSetting, hdrSliderFields, memorySliders, percentageKeys, titleSwitchOff } from './controls'
import { refreshDisplays } from './displays'
import { installDropdowns } from './dropdown'
import { checkExtraVariables } from './extra-variables'
import { setNotice } from './feedback'
import { type ModChange } from './mods'
import { firstRunProcessChanged, runFirstRunAction } from './pages/first-run'
import { setWindowPreference } from './pages/settings-launcher-rows'
import {
  commitCapturedKey,
  domKeyToToken,
  handleBindingChange,
  handleBindingClick,
  handleBindingRange,
  mouseButtonToToken,
  refreshBindings,
} from './pages/keybinds'
import { appendLogs, refreshLogs, setAutoScroll, showProcessResult } from './pages/logs'
import { cancelRemapCapture, resetRemapAction, startRemapCapture } from './pages/remap'
import { changeMods, refreshMods, setMod } from './pages/mods'
import {
  ingestLogMetrics,
  resetLiveMetrics,
  updateQuickGraphics,
  updateShaderDrawer,
} from './pages/play'
import { refreshSaveSources } from './pages/saves'
import {
  selectSettingsSection,
  drawSettingsTabContent,
  handleSettingsShortcut,
  syncSettingsCounts,
  handleLaunchInput,
  refreshSettingsViewPreservingFocus,
  saveSegmentedSetting,
  setLaunchOptionValue,
  moveMemorySlider,
  saveMemorySlider,
  syncSliderInPlace,
} from './pages/settings'
import {
  drawRuntimeProgress,
  openRuntimeFolder,
  refreshPcChecks,
  refreshRuntimes,
  runRuntimeAction,
} from './pages/system'
import { changePath, pickPath, refreshReady, resolveCoreMismatch } from './paths'
import { applyConsoleProfile, defaultConsole } from './console-profile'
import { refreshSettings, saveTitleSetting, setTheme } from './persistence'
import { el, formatTimestamp, resetValue, shaderFolderIssue } from './render'
import { loadPreparation, beginGame, beginPreparation, finishPreparation, noteGameStart } from './preparation'
import {
  app,
  launchProcess,
  mountShell,
  playBrandIntro,
  redrawFilteredSettings,
  renderPane,
  runAction,
  selectTab, navigate,
  startBootSplash,
  syncWindowMaxState,
  updateChrome,
  updateSystemBadge,
  updateTopbarLiveChip,
} from './shell'
import { state } from './state'
import { createRuntimeAuto } from './runtime-auto'
import {
  type Bootstrap,
  type Hardware,
  type LaunchOptions,
  type LogFilter,
  type Paths,
  type ProcessKind,
  type RuntimeProgress,
  type SettingsTab,
  type Theme,
} from './types'
import { navigationIndex } from './ui'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import './mods.css'
import './theme.css'
import './style.css'
import './shell.css'
import './redesign.css'
import './brand-splash.css'
import { showRow, stepRow } from './pages/settings/selector'

function wireEvents(): void {
  app.addEventListener('click', async event => {
    const target = event.target as HTMLElement

    const button = target.closest<HTMLButtonElement>('button')
    const row = target.closest<HTMLElement>('#settings-content .setting-row')
    if (row) {
      if (!row.classList.contains('focused')) showRow(row)
      if (button?.dataset.step) {
        row.focus({ preventScroll: true })
        stepRow(row, Number(button.dataset.step))
        return
      }
      if (!button && !target.closest('label, input, select, .picker')) row.querySelector<HTMLButtonElement>('.sub-link')?.click()
    }
    if (!button) return

    try {
      if (button.dataset.rowReset !== undefined) document.querySelector<HTMLButtonElement>('.focused .revert-btn, .focused [data-clear-path]')?.click()
      else if (handleBindingClick(button)) {
        return
      } else if (button.dataset.remapCapture) {
        startRemapCapture(button.dataset.remapCapture)
      } else if (button.dataset.remapCancel) {
        cancelRemapCapture()
      } else if (button.dataset.jumpSettings || button.dataset.settingsTab) {
        state.capturingRemap = null
        selectSettingsSection((button.dataset.jumpSettings || button.dataset.settingsTab) as SettingsTab, selectTab, button.dataset.focusPath)
      } else if (button.dataset.tab) {
        state.capturingBind = null
        state.capturingRemap = null
        selectTab(button.dataset.tab, button.getAttribute('role') !== 'tab')
      } else if (button.dataset.onboard) {
        await runFirstRunAction(button, pickPath, launchProcess)
      } else if (button.dataset.action) {
        await runAction(button.dataset.action, button)
        if (button.dataset.action.startsWith('setup-') && state.firstRunPending && state.tab === 'Play') renderPane()
      } else if (button.dataset.core) {
        await resolveCoreMismatch(button.dataset.core)
      } else if (button.dataset.pick) {
        await pickPath(button.dataset.pick as keyof Paths | 'mfgUnlocker')
      } else if (button.dataset.clearPath) {
        await changePath(button.dataset.clearPath as keyof Paths | 'mfgUnlocker', '')
      } else if (button.dataset.process) {
        await launchProcess(button.dataset.process as ProcessKind)
      } else if (button.dataset.runtime) {
        await runRuntimeAction(button.dataset.runtime, button.dataset.package)
      } else if (button.dataset.openRuntimeFolder !== undefined) {
        await openRuntimeFolder(button.dataset.openRuntimeFolder)
      } else if (button.dataset.segKind && button.dataset.segKey && button.dataset.segValue !== undefined) {
        const kind = button.dataset.segKind
        const key = button.dataset.segKey
        const val = button.dataset.segValue
        if (kind === 'setting') {
          saveSegmentedSetting(key, val)
          refreshSettingsViewPreservingFocus()
        } else if (key === 'console') {
          applyConsoleProfile(val)
        } else if (key === 'theme') {
          await setTheme(val as Theme)
        } else {
          setLaunchOptionValue(key as keyof LaunchOptions, val)
        }
      } else if (button.dataset.revertKind && button.dataset.revertKey) {
        const kind = button.dataset.revertKind
        const key = button.dataset.revertKey
        if (kind === 'setting') {
          saveSegmentedSetting(key, resetValue(key))
          refreshSettingsViewPreservingFocus()
        } else if (kind === 'remap') {
          resetRemapAction(key)
        } else if (key === 'console') {
          applyConsoleProfile(defaultConsole)
        } else if (key === 'mfgUnlocker') {
          await changePath('mfgUnlocker', '')
        } else {
          const defVal = state.boot.defaultLaunch[key as keyof LaunchOptions]
          setLaunchOptionValue(key as keyof LaunchOptions, defVal)
        }
      } else if (button.dataset.logFilter) {
        state.logFilter = button.dataset.logFilter as LogFilter
        for (const b of document.querySelectorAll<HTMLButtonElement>('[data-log-filter]')) {
          const selected = b.dataset.logFilter === state.logFilter
          b.setAttribute('aria-checked', String(selected))
          b.tabIndex = selected ? 0 : -1
        }
        refreshLogs()
      }
    } catch (error) {
      setNotice(error, true)
    }
  })

  app.addEventListener('change', event => {
    const target = event.target as HTMLInputElement | HTMLSelectElement
    if (target.dataset.mod && target instanceof HTMLInputElement) {
      const action: ModChange = JSON.parse(decodeURIComponent(target.dataset.mod))
      const checked = target.checked
      void changeMods(() => setMod(action, checked))
    } else if (target.dataset.autoscroll && target instanceof HTMLInputElement) {
      setAutoScroll(target.checked)
    } else if (target.dataset.launcher === 'rememberWindowState' && target instanceof HTMLInputElement) {
      void setWindowPreference(target).then(() => {
        if (state.tab !== 'Settings') return
        if (state.changedOnly) drawSettingsTabContent()
        else syncSettingsCounts()
      })
    } else if (memorySliders.has(target.dataset.slider ?? '')) {
      saveMemorySlider(target.dataset.slider!)
    } else if (target.dataset.kbRange && state.changedOnly) {
      drawSettingsTabContent()
    } else if (target.dataset.path) {
      void changePath(target.dataset.path as keyof Paths | 'mfgUnlocker', target.value.trim())
    } else if (target.dataset.titleSwitch && target instanceof HTMLInputElement) {
      const key = target.dataset.titleSwitch
      const off = titleSwitchOff[key] ?? (state.definitions.get(key)?.consoleLevels || state.definitions.get(key)?.startChoice ? 'off' : undefined)
      if (off) {
        saveTitleSetting(key, target.checked ? 'on' : off)
        refreshSettingsViewPreservingFocus()
      }
    } else if (target.dataset.setting) {
      saveTitleSetting(target.dataset.setting, target.value)
      refreshSettingsViewPreservingFocus()
    } else if (target.dataset.option) {
      handleLaunchInput(target, target.dataset.option as keyof LaunchOptions | 'aspectRatio')
    } else if (handleBindingChange(target)) {
      if (target.dataset.kbBool === 'enabled' || target.dataset.kbBool === 'nativeAim') {
        drawSettingsTabContent()
      } else {
        syncSettingsCounts()
        if (state.changedOnly && !target.closest('.is-modified')) drawSettingsTabContent()
      }
      return
    }
  })

  app.addEventListener('input', event => {
    const target = event.target as HTMLInputElement

    if (target.dataset.path === 'cacheDir') {
      // Invalidate older checks as soon as typing resumes, before the next blur.
      state.cacheEdit = { value: target.value }
    } else if (target.id === 'setting-search') {
      state.search = target.value
      redrawFilteredSettings()
    } else if (target.dataset.slider) {
      const key = target.dataset.slider
      const idx = Number.parseInt(target.value, 10)
      if (memorySliders.has(key)) moveMemorySlider(key, idx)
      if (key === 'upscaler_sharpening') {
        const steps = ['off', '0.1', '0.2', '0.3', '0.4', '0.5', '0.6', '0.7', '0.8', '0.9', '1']
        saveTitleSetting(key, steps[idx] ?? 'off', undefined, 180)
        syncSliderInPlace(key)
      } else if (key === 'first_person_fov') {
        saveTitleSetting(key, fovSetting(state.definitions.get(key)?.choices ?? [], idx), undefined, 180)
        syncSliderInPlace(key)
      } else if (percentageKeys.has(key) || hdrSliderFields.includes(key) || key === 'motion_blur_strength') {
        const choice = state.definitions.get(key)?.choices[idx]
        if (choice) saveTitleSetting(key, choice, undefined, 180)
        syncSliderInPlace(key)
      } else if (key === 'gamma') {
        saveTitleSetting(key, String(idx), undefined, 180)
        syncSliderInPlace(key)
      }
    } else if (target.dataset.option === 'extraVariables') {
      state.config.launch.extraVariables = target.value
      void checkExtraVariables()
    } else if (handleBindingRange(target)) {
      syncSettingsCounts()
      return
    }
  })

  app.addEventListener(
    'toggle',
    event => {
      const target = event.target as HTMLElement
      if (target.id === 'kb-look-disclosure' && !state.search.trim() && !state.changedOnly) {
        state.lookKeysOpen = (target as HTMLDetailsElement).open
      }
    },
    true,
  )

  document.addEventListener(
    'keydown',
    event => {
      state.capturedButton = null
      if (event.target instanceof Element && event.target.closest('dialog')) return
      if (state.capturingBind) {
        if (event.key !== 'Escape' && event.target instanceof Element && event.target.closest('#notice button')) return
        event.preventDefault()
        event.stopPropagation()
        // Holding the Enter that opened capture must not bind it.
        if (event.key === 'Enter' && event.repeat) return
        if (event.key === 'Escape') {
          state.capturingBind = null
          drawSettingsTabContent()
          return
        }
        const token = domKeyToToken(event)
        if (token) commitCapturedKey(token)
        return
      }
      if (state.capturingRemap) {
        if (event.key !== 'Escape' && event.target instanceof Element && event.target.closest('#notice button')) return
        event.preventDefault()
        event.stopPropagation()
        // Holding the Enter that started listening does nothing. The rest wait
        // for the controller, but Escape and the Cancel button cancel.
        const onCancel = event.target instanceof Element && event.target.closest('[data-remap-cancel]')
        if (event.key === 'Escape' || (onCancel && !event.repeat && (event.key === 'Enter' || event.key === ' '))) {
          cancelRemapCapture()
        }
        return
      }
      if (navigate(event)) return
      const search = state.search
      if (handleSettingsShortcut(event)) {
        if (search && !state.search) el('settings-scroll')?.scrollTo(0, 0)
        return
      }
      if ((event.ctrlKey || event.metaKey) && ['k', 'f'].includes(event.key.toLowerCase())) {
        event.preventDefault()
        if (state.tab !== 'Settings') selectTab('Settings')
        else drawSettingsTabContent()
        el<HTMLInputElement>('setting-search')?.focus()
        return
      }

      if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
      const current = event.target
      if (!(current instanceof HTMLButtonElement)) return
      const group = current.closest('[role="tablist"], [role="radiogroup"]')
      if (!group) return
      const items = [...group.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')]
      const next = navigationIndex(event.key, items.indexOf(current), items.length)
      if (next === null) return
      event.preventDefault()
      if (items[next] !== current) {
        items[next].focus()
        items[next].click()
      }
    },
    true,
  )

  document.addEventListener(
    'mousedown',
    event => {
      state.capturedButton = null
      if (!state.capturingBind) {
        if ((event.target as HTMLElement | null)?.closest('#settings-content .picker .step')) {
          event.preventDefault()
        }
        return
      }
      const target = event.target as HTMLElement | null
      if (target?.closest('[data-kb-cancel], [data-kb-bind-esc], #notice button')) return
      event.preventDefault()
      event.stopPropagation()
      const token = mouseButtonToToken(event.button)
      if (token) {
        state.capturedButton = event.button
        commitCapturedKey(token)
      }
    },
    true,
  )

  // Capture completes on mousedown. Its follow-up events must not activate
  // whichever control appears under the pointer after the row is redrawn.
  for (const type of ['click', 'auxclick', 'contextmenu'] as const) {
    document.addEventListener(type, event => {
      if (state.capturedButton === event.button && (event.detail > 0 || type === 'contextmenu')) {
        event.preventDefault()
        event.stopPropagation()
      } else if (state.capturingBind && type === 'contextmenu') {
        event.preventDefault()
      }
    }, true)
  }

  document.addEventListener(
    'wheel',
    event => {
      if (!state.capturingBind || event.deltaY === 0) return
      if (event.target instanceof Element && event.target.closest('#notice button')) return
      event.preventDefault()
      event.stopPropagation()
      commitCapturedKey(event.deltaY < 0 ? 'WheelUp' : 'WheelDown')
    },
    { capture: true, passive: false },
  )

  window.addEventListener('focus', () => {
    if (state.tab === 'Mods') void refreshMods()
    void refreshSettings()
    void refreshDisplays()
  })

  window.setInterval(() => {
    if (!document.hidden && (state.tab === 'Settings' || state.tab === 'Play')) {
      void refreshSettings()
    }
  }, 2500)

  window.setInterval(() => {
    if (!state.process?.active || !state.telemetry.startedAt) return
    updateTopbarLiveChip()
    updateShaderDrawer()
  }, 1000)
}

async function refreshSetup(): Promise<void> {
  const redraw = () => {
    if (!state.firstRunPending || state.tab !== 'Play') return
    if (state.saveSourcesNotice && state.saveSourcesNotice === state.notice) setNotice()
    renderPane()
  }
  const checks = refreshPcChecks().then(() => {
    updateSystemBadge()
    const shaders = shaderFolderIssue()
    if (shaders && !state.notice) {
      setNotice(shaders.detail, true, [shaders.fix
        ? { label: shaders.fix, action: 'setup-shader-folder', primary: true }
        : { label: 'Open System', action: 'notice-open-setup', primary: true }])
    }
    if (state.firstRunPending) redraw()
  })
  await Promise.all([checks, refreshSaveSources().then(redraw)])
}

function handleProcessStatus(payload: DiagnosticStatus): void {
  const wasActive = !!state.process?.active
  state.process = payload
  if (state.tab === 'Mods' && wasActive !== state.process.active) renderPane()
  if (state.process.active && !wasActive) {
    resetLiveMetrics(state.process.kind)
    if (state.process.kind === 'shaders') beginPreparation()
    if (state.process.kind === 'play') beginGame()
  }
  const autoPlay = wasActive && !state.process.active && state.process.kind === 'shaders' && finishPreparation()
  // After finishPreparation, so the page sees whether shaders are now ready.
  if (state.tab === 'Benchmark' && wasActive !== state.process.active) renderPane()
  if (!state.process.active) {
    state.stopping = false
    // Run an automatic runtime install that waited for the game to exit.
    if (wasActive) state.runtimeAuto?.settled()
    if (state.process.kind === 'shaders') {
      state.shaderStats.compileLimit = null
      state.shaderResult = { interrupted: state.process.cancelled || state.process.failed }
    }
    state.telemetry.startedAt = null
    const hasSummary = state.process.kind === 'shaders' && state.tab === 'Play' &&
      !state.process.failed && !state.process.cancelled && state.shaderStats.newlyTranslated != null
    if (!hasSummary) showProcessResult(state.process)
    if (state.process.kind === 'play') {
      if (state.tab === 'Saves') void refreshSaveSources()
      void refreshSettings()
      void refreshBindings()
    }
  }
  if (state.firstRunPending && wasActive !== state.process.active) firstRunProcessChanged()
  updateChrome()
  if (autoPlay) void launchProcess('play')
}

async function main(): Promise<void> {
  // Start the splash as soon as the window paints while bootstrap runs underneath.
  startBootSplash()
  // Quick play can already be running or finishing as the UI opens.
  const deliverStartupStatus = await listenForProcessStatus(handleProcessStatus)
  state.boot = await invoke<Bootstrap>('bootstrap')
  state.config = state.boot.config
  state.extraVariables = state.boot.extraVariables
  state.config.rememberWindowState ??= true
  state.firstRunPending = state.boot.firstRun
  if (state.firstRunPending) state.tab = 'Play'
  mountShell()
  state.definitions = new Map(state.boot.definitions.map(def => [def.key, def]))

  await Promise.all([
    listen<DiagnosticLogLine[]>('process-log', ({ payload }) => {
      for (const line of payload) {
        ingestLogMetrics(line)
        noteGameStart(line.text)
      }
      appendLogs(payload, formatTimestamp())
    }),
    listen<RuntimeProgress>('runtime-progress', ({ payload }) => {
      if (state.runtimeProgress?.id !== payload.id) return
      state.runtimeProgress = payload
      updateTopbarLiveChip()
      if (state.tab === 'System' || state.tab === 'Settings') drawRuntimeProgress()
    }),
  ])

  document.documentElement.dataset.theme = state.config.theme
  installDropdowns(app, () => !!state.capturingBind)
  wireEvents()
  renderPane()
  void syncWindowMaxState()
  playBrandIntro()
  window.addEventListener('resize', () => void syncWindowMaxState())

  if (state.boot.notice) {
    setNotice(state.boot.notice + '\n' + state.boot.configPath, true)
  }
  deliverStartupStatus(state.boot.startupStatus)

  void refreshReady()
  const settings = refreshSettings()
  void refreshBindings()
  const runtimes = state.config.paths.larpExe ? refreshRuntimes(false) : undefined

  // Keep the Play checklist visible while recommendations load in the background.
  void refreshSetup()

  const hardware = detectHardware().catch(error => setNotice(error, true))
  // runtime_status includes the build comparison. Publish the choice before
  // auto-install can target the old installation (including on a Play request).
  state.runtimeAuto?.start(Promise.all([settings, runtimes, hardware]))
}

async function detectHardware(): Promise<void> {
  try {
    state.hardware = await invoke<Hardware>('hardware_info')
    void loadPreparation()
    await refreshDisplays()
  } finally {
    state.hardwarePending = false
    if (state.tab === 'Play') updateQuickGraphics()
    else if (state.tab === 'Settings') drawSettingsTabContent()
    else if (state.tab === 'System') renderPane()
    updateChrome()
  }
}

state.runtimeAuto = createRuntimeAuto()
void main().catch(error => {
  if (el('notice')) setNotice(error, true)
  else {
    // Bootstrap can fail before the config needed by mountShell exists.
    const notice = document.createElement('div')
    notice.className = 'notice error'
    notice.role = 'alert'
    notice.textContent = String(error)
    const close = document.createElement('button')
    close.className = 'btn sm'
    close.textContent = 'Close'
    close.onclick = () => void runAction('win-close')
    notice.append(close)
    app.replaceChildren(notice)
  }
  playBrandIntro()
})
