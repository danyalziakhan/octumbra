import { closeDropdown, syncDropdowns } from './dropdown'
import { markSvg } from './brand-mark'
import { parents } from './pages/settings/sections'
import { actionbar, updateActionbar, updateTopbarLiveChip } from './actionbar'
import { resetEngineOverrides, undoConsole } from './console-profile'
import { setPlayWhenDone } from './preparation'
import { icons, pathsReady } from './controls'
import { refreshDisplays } from './displays'
import { setNotice, updateSyncPill } from './feedback'
import { updateCrashCard } from './pages/crash-card'
import { refreshBindings } from './pages/keybinds'
import { resetRemap } from './pages/remap'
import { runLogAction } from './pages/logs'
import { benchmarkPage } from './pages/benchmark'
import { modsPage, refreshMods, runModAction } from './pages/mods'
import { gameFileWarning, launchNotices, playPage, updateQuickGraphics, updateShaderDrawer } from './pages/play'
import { refreshSaveSources, runSaveAction, savesPage } from './pages/saves'
import {
  drawSettingsTabContent,
  flushPendingWrites,
  refreshSettingsViewPreservingFocus,
  resetActiveSettingsTab,
  resetSetting,
  selectSettingsSection,
  syncSettingsCounts,
  settingsPage,
} from './pages/settings'
import {
  installRuntimeIds,
  refreshPcChecks,
  refreshRuntimes,
  runSetupAction,
  systemPage,
} from './pages/system'
import { changePath, pickPath, refreshReady } from './paths'
import { refreshSettings } from './persistence'
import {
  dlssFgStackState,
  el,
  isBusyProcess,
  larpRootDir,
  replaceContent,
  selectedRuntimes,
} from './render'
import { state } from './state'
import { drawCoreMismatch } from './core-pairing'
import { type ProcessKind, type Tab } from './types'
import { esc } from './ui'
import { connectViews, type Page } from './views'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { getCurrentWindow } from '@tauri-apps/api/window'

const pages: Record<Tab, { label: string; icon: string; page: Page }> = {
  Play: { label: 'Play', icon: icons.play, page: playPage },
  Settings: { label: 'Settings', icon: icons.settings, page: settingsPage },
  Benchmark: { label: 'Benchmark', icon: icons.benchmark, page: benchmarkPage },
  Saves: { label: 'Saves', icon: icons.folder, page: savesPage },
  Mods: { label: 'Mods', icon: icons.mods, page: modsPage },
  System: { label: 'System', icon: icons.setup, page: systemPage },
}

const app = document.querySelector<HTMLDivElement>('#app')!
let splashStartedAt: number | null = null
let splashDismissRequested = false
let splashDismissed = false

function dismissSplashNow(): void {
  if (splashDismissed) return
  splashDismissed = true
  const splash = el('boot-splash')
  if (!splash) return
  if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    splash.remove()
    return
  }
  splash.classList.add('is-leaving')
  const cleanup = () => splash.remove()
  splash.addEventListener('transitionend', cleanup, { once: true })
  window.setTimeout(cleanup, 240)
}

function scheduleSplashDismiss(): void {
  if (!splashDismissRequested || splashDismissed) return
  if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    dismissSplashNow()
    return
  }
  if (splashStartedAt === null) return
  // Dissolve as soon as the splash's 483ms animation completes (no extra hold).
  const remaining = Math.max(0, 490 - (performance.now() - splashStartedAt))
  window.setTimeout(dismissSplashNow, remaining)
}

function startBootSplash(): void {
  const splash = el('boot-splash')
  if (!splash || splashDismissed || splashStartedAt !== null) return
  if (window.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
    splashStartedAt = performance.now()
    scheduleSplashDismiss()
    return
  }
  const begin = () => {
    if (splashDismissed || splashStartedAt !== null) return
    splash.classList.add('is-playing')
    splashStartedAt = performance.now()
    scheduleSplashDismiss()
  }
  const kick = () => requestAnimationFrame(begin)
  if (document.visibilityState === 'hidden') {
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState !== 'hidden') kick()
    }, { once: true })
  } else {
    kick()
  }
}

function settingsNote(): string {
  // Launcher writes load at startup; only the in-game F10 menu applies changes live.
  if (state.process?.active && state.process.kind === 'play') {
    return 'Changes here apply the next time you start the game. Press F10 in game to change settings now.'.replace('F10', (state.values?.menu_key ?? 'f10').toUpperCase())
  }
  return ''
}

function updateSystemBadge(): void {
  const badge = el('nav-badge-system')
  const tab = el('tab-System')
  if (!badge || !tab) return
  const checks = state.setupChecks.filter(check => check.status === 'bad' || check.status === 'warn').length
  const runtimes = state.runtimesChecked ? selectedRuntimes().pending.length : 0
  badge.hidden = checks + runtimes === 0
  badge.textContent = String(checks + runtimes)
  if (badge.hidden) {
    tab.title = 'System'
    tab.removeAttribute('aria-description')
  } else {
    const detail = `PC checks needing attention · ${checks} · Runtimes pending · ${runtimes}`
    tab.title = 'System' + ' · ' + detail
    tab.setAttribute('aria-description', detail)
  }
}

function updateChrome(): void {
  for (const btn of document.querySelectorAll<HTMLButtonElement>('.nav [role="tab"][data-tab]')) {
    const selected = btn.dataset.tab === primaryTab()
    btn.setAttribute('aria-selected', String(selected))
    btn.tabIndex = selected ? 0 : -1
  }

  updateSystemBadge()
  positionMarks()
  updateHints()
  const nextLaunch = el('next-launch')
  if (nextLaunch) nextLaunch.hidden = !state.process?.active || state.process.kind !== 'play'
  updateShaderDrawer()

  const consoleDot = el('nav-dot-console')
  if (consoleDot) consoleDot.hidden = !state.process?.active

  updateActionbar()
  const note = el('settings-note')
  if (note) note.textContent = settingsNote()
  const recheck = el<HTMLButtonElement>('setup-recheck')
  if (recheck) {
    recheck.disabled = state.setupLoading || !!state.setupBusy || state.runtimeLoading || state.runtimeBusy
  }
  for (const button of document.querySelectorAll<HTMLButtonElement>('#setup-apply-all, .setup-row [data-fix]')) {
    button.disabled = !!state.setupBusy || state.setupLoading || state.runtimeBusy || state.starting
  }
  updateCrashCard()
  pages[state.tab].page.update?.()
  updateSyncPill()

  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-process]')) {
    const kind = btn.dataset.process as ProcessKind
    const valid = pathsReady(kind, state.pathStates)
    const installing = !!state.runtimeAuto?.active
    btn.disabled = !!state.process?.active || state.benchmarkActive || state.runtimeBusy ||
      (kind === 'play' ? state.starting && (!installing || !!state.runtimeAuto?.canceling) : state.starting || installing) ||
      !!state.setupBusy || !valid
    if (kind === 'shaders') {
      btn.disabled ||= state.hardwarePending || !!state.extraVariables?.error || btn.dataset.done === 'true'
      btn.title = btn.dataset.done === 'true' ? '' : valid ? "Translate and cache the game's shaders ahead of play" : 'Finish setup to play'
    }
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-runtime]')) {
    btn.disabled = isBusyProcess() || state.runtimeBusy || !!state.runtimeAuto?.active || !!state.setupBusy || btn.dataset.unavailable === 'true'
  }
  for (const btn of document.querySelectorAll<HTMLButtonElement>('[data-action="install-dlss-fg"]')) {
    btn.disabled = isBusyProcess() || state.runtimeBusy || !!state.runtimeAuto?.active || !!state.setupBusy || !state.config.paths.larpExe
  }
}

const primary: Tab[] = ['Settings', 'Saves', 'Mods', 'System']

function primaryTab(): Tab {
  return state.tab === 'Benchmark' ? 'System' : state.tab === 'Play' ? 'Settings' : state.tab
}

export function positionMarks(): void {
  for (const mark of document.querySelectorAll<HTMLElement>('.slab, .ul')) {
    const selected = mark.parentElement?.querySelector<HTMLElement>('[aria-selected=true]')
    mark.style.setProperty('--x', (selected ? selected.offsetLeft : 0) + 'px')
    mark.style.setProperty('--w', (selected ? selected.offsetWidth : 0) + 'px')
    // Paint the initial selection at full width. Only subsequent moves slide.
    if (selected && !mark.classList.contains('placed')) {
      mark.getBoundingClientRect()
      mark.classList.add('placed')
    }
    if (selected && mark.parentElement && mark.parentElement.scrollWidth > mark.parentElement.clientWidth) {
      selected.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
  }
}

// Most players use the mouse. Name the shortcuts only once a key is used.
let usingKeyboard = false
let lastKey = 0

function setKeyboardHints(on: boolean): void {
  // Scrolling a row into view can move it under a resting pointer.
  if (on) lastKey = performance.now()
  else if (performance.now() - lastKey < 400) return
  if (usingKeyboard === on) return
  usingKeyboard = on
  updateHints()
}

document.addEventListener('keydown', event => {
  if (/^(Arrow\w+|Tab|[qer])$/i.test(event.key) && !event.ctrlKey && !event.altKey && !event.metaKey &&
      !(event.target as Element).closest('input:not([type=range],[type=checkbox]), textarea, [contenteditable]')) setKeyboardHints(true)
}, true)
for (const type of ['pointermove', 'pointerdown'] as const) {
  document.addEventListener(type, () => setKeyboardHints(false), { passive: true })
}

function updateHints(): void {
  const hints = el('key-hints')
  if (!hints) return
  const back = parents[state.settingsTab]
  hints.innerHTML = state.tab !== 'Settings' || !usingKeyboard ? '' : `
    <span><kbd>Q</kbd><kbd>E</kbd>Tab</span>
    <span><kbd>↑</kbd><kbd>↓</kbd>Select</span>
    <span><kbd>←</kbd><kbd>→</kbd>Change</span>
    <button data-row-reset><kbd>R</kbd>Default</button>
    ${back ? `<button data-settings-tab="${back}"><kbd>Esc</kbd>Back</button>` : ''}`
}

export function navigate(event: KeyboardEvent): boolean {
  if (event.isComposing || event.altKey) return false
  if (event.ctrlKey && /^[1-4]$/.test(event.key)) {
    selectTab(primary[Number(event.key) - 1], true)
  } else if (!event.ctrlKey && !event.metaKey && !event.shiftKey && /^[qe]$/i.test(event.key) &&
      !(event.target as Element).closest('input:not([type=range],[type=checkbox]), textarea, select, :is([contenteditable], :popover-open)')) {
    const items = [...document.querySelectorAll<HTMLButtonElement>('.tab-track [role=tab]')]
    if (!items.length) return false
    const index = items.findIndex(item => item.getAttribute('aria-selected') === 'true')
    items[(index + (event.key.toLowerCase() === 'q' ? -1 : 1) + items.length) % items.length].click()
  } else return false
  event.preventDefault()
  return true
}

function renderPane(): void {
  const canvas = el('canvas')
  const pane = el('pane')
  if (!canvas || !pane) return
  if (state.tab === 'Play' && !state.firstRunPending) state.tab = 'Settings'
  canvas.dataset.screen = state.tab
  pane.setAttribute('aria-labelledby', 'tab-' + primaryTab())

  const { page } = pages[state.tab]
  const html = page.render()
  if (page.restoreFocus) replaceContent(pane, html)
  else {
    closeDropdown(pane)
    pane.innerHTML = html
    syncDropdowns(pane)
  }
  page.mounted?.()

  updateChrome()
}

async function launchProcess(kind: ProcessKind): Promise<void> {
  const installing = kind === 'play' ? state.runtimeAuto?.active : undefined
  if (state.starting && installing) {
    const stopped = state.runtimeAuto!.stop(true)
    updateChrome()
    await stopped
    return
  }
  if (isBusyProcess() || state.setupBusy || state.runtimeBusy ||
      (kind !== 'play' && state.runtimeAuto?.active) || state.modsBusy) return
  if (!pathsReady(kind, state.pathStates)) return
  if (kind === 'play') state.runtimeAuto?.beginPlay()
  state.starting = true
  updateChrome()

  try {
    // Blur starts path validation before Play or Prepare gets the click.
    // That work can still be waiting to enter the config queue.
    const needsCache = kind !== 'profile'
    if (needsCache && state.cacheEdit && !state.cacheEdit.saved) void changePath('cacheDir', state.cacheEdit.value.trim())
    const edit = needsCache ? state.cacheEdit : undefined
    if (edit && !await edit.saved) {
      if (state.cacheEdit === edit) state.cacheEdit = undefined
      return
    }
    await flushPendingWrites()
    if (needsCache && edit !== state.cacheEdit) return
    if (!pathsReady(kind, state.pathStates)) return
    // A rejected blur can finish before this click. Preserve its error and the
    // previous run's counters until launch passes validation. The first active
    // status resets the counters for the new child.
    if (!installing) setNotice()
    // Recheck edits and setup after waiting for the DLL writer to release its lock.
    if (kind === 'play' && state.runtimeAuto) {
      await state.runtimeAuto.beforePlay(installing)
      await flushPendingWrites()
      if (state.process?.active || state.runtimeBusy || state.setupBusy ||
          edit !== state.cacheEdit || !pathsReady(kind, state.pathStates)) return
    }
    if (kind === 'shaders') setPlayWhenDone(false)
    await invoke<void>('start_process', { config: state.config, kind, changes: {} })
  } catch (error) {
    if (kind === 'shaders') setPlayWhenDone(false)
    state.telemetry.startedAt = null
    setNotice(error, true)
  } finally {
    state.starting = false
    updateChrome()
    state.runtimeAuto?.settled()
  }
}

async function stopProcess(): Promise<void> {
  if (state.stopping || !state.process?.active) return
  setPlayWhenDone(false)
  state.stopping = true
  updateChrome()
  try {
    await invoke<void>('stop_process')
  } catch (error) {
    state.stopping = false
    setNotice(error, true)
    updateChrome()
  }
}

function normalizeTab(value: string): Tab {
  switch (value) {
    case 'Setup':
    case 'Runtimes':
    case 'Logs': return 'System'
    case 'Benchmark': return state.boot?.platform.actions.includes('benchmark') ? value : 'System'
    case 'Play':
    case 'Settings':
    case 'Saves':
    case 'Mods':
    case 'System': return value
    default: return 'Settings'
  }
}

function selectTab(destination: string, focus = false): void {
  const next = destination === 'Play' && !state.firstRunPending ? 'Settings' : normalizeTab(destination)
  if (state.tab !== next) {
    state.tab = next
    if (state.tab === 'Mods') state.mods = undefined
    if (state.notice && !state.notice.error) setNotice()
    renderPane()
    const canvas = el('canvas')
    if (canvas) canvas.scrollTop = 0
    if (state.tab === 'Settings' || state.tab === 'Play') void refreshSettings()
    if (state.tab === 'Settings' && state.settingsTab === 'display') void refreshDisplays()
    if (state.tab === 'System') {
      void refreshPcChecks().then(updateSystemBadge)
      if (!state.runtimeBusy && !state.runtimeAuto?.active) void refreshRuntimes()
    }
    if (state.tab === 'Saves') void refreshSaveSources()
    if (state.tab === 'Mods') void refreshMods()
  }
  if (focus) el('tab-' + primaryTab())?.focus()
  if (destination === 'Runtimes') el('runtime-section')?.scrollIntoView({ block: 'start' })
  if (destination === 'Logs') el('log-section')?.scrollIntoView({ block: 'start' })
  if (destination === 'Setup') {
    const canvas = el('canvas')
    if (canvas) canvas.scrollTop = 0
  }
}

export function redrawFilteredSettings(): void {
  drawSettingsTabContent()
  for (const id of ['settings-scroll', 'canvas']) {
    const scroller = el(id)
    if (scroller) scroller.scrollTop = 0
  }
}

let closing = false
let closeFlushFailed = false
let closeListener: Promise<() => void> | undefined
const CLOSE_FLUSH_TIMEOUT_MS = 5000

function listenForClose(): void {
  if (closeListener || !isTauri()) return
  const appWindow = getCurrentWindow()
  if (!appWindow.onCloseRequested) return
  closeListener = appWindow.onCloseRequested(async event => {
    // Keep the JS listener permanently registered so reloading (F5/Ctrl+R) or a
    // cancelled close never leaves stale listeners blocking exit. Rust's
    // finish_close command enforces the busy guards and calls destroy().
    event.preventDefault()
    await closeAfterSaving()
  })
  void closeListener.catch(error => {
    closeListener = undefined
    setNotice(error, true)
  })
}

async function closeAfterSaving(): Promise<void> {
  if (closing) return
  closing = true
  let timer: ReturnType<typeof setTimeout> | undefined
  try {
    if (!closeFlushFailed) {
      await Promise.race([
        flushPendingWrites(),
        new Promise<never>((_, reject) => {
          timer = setTimeout(
            () => reject(new Error('Save failed')),
            CLOSE_FLUSH_TIMEOUT_MS,
          )
        }),
      ])
    }
    closeFlushFailed = false
    await invoke<boolean>('finish_close')
  } catch (error) {
    closeFlushFailed = true
    setNotice(error, true)
  } finally {
    if (timer !== undefined) clearTimeout(timer)
    closing = false
  }
}

async function runAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'mods-refresh':
    case 'mods-link':
    case 'mods-check':
    case 'mods-open':
    case 'mods-clear':
    case 'mods-browse':
      await runModAction(name, triggerBtn)
      break
    case 'dismiss-shader-result':
      state.shaderResult = undefined
      updateShaderDrawer()
      break
    case 'dismiss-notice':
      setNotice()
      break
    case 'view-crash':
      state.capturingBind = null
      selectTab('Setup')
      el('crash-card')?.focus()
      break
    case 'notice-open-setup':
      state.capturingBind = null
      selectTab('Setup', true)
      break
    case 'notice-open-runtimes':
      state.capturingBind = null
      selectTab('Runtimes', true)
      el('package-agility')?.scrollIntoView({ block: 'nearest' })
      break
    case 'notice-pick-game':
      if (state.capturingBind) {
        state.capturingBind = null
        drawSettingsTabContent()
      }
      await pickPath('gameDir')
      break
    case 'notice-open-graphics':
      selectSettingsSection('graphics', selectTab)
      break
    case 'hero-play':
    case 'topbar-launch':
      if (state.process?.active) await stopProcess()
      else await launchProcess('play')
      break
    case 'stop-process':
      await stopProcess()
      break
    case 'rail-status':
      if (state.runtimeBusy || state.runtimeAuto?.active) {
        const id = state.runtimeProgress?.id
        selectTab('Runtimes', true)
        const row = (id && el('progress-' + id)?.closest('.runtime-row')) || el('runtime-section')
        row?.scrollIntoView({ block: 'center' })
      } else if (state.process?.active || state.process?.failed) selectTab('Logs')
      else if (!state.firstRunPending && gameFileWarning()) selectTab('Setup', true)
      else if (!state.firstRunPending && state.extraVariables?.error) {
        selectSettingsSection('advanced', selectTab)
        const field = el('option-extraVariables')
        field?.scrollIntoView({ block: 'center' })
        field?.focus({ preventScroll: true })
      } else selectTab(state.firstRunPending ? 'Play' : 'Settings')
      break
    case 'win-min':
      await getCurrentWindow().minimize()
      break
    case 'win-max':
      await getCurrentWindow().toggleMaximize()
      await syncWindowMaxState()
      break
    case 'win-close':
      await closeAfterSaving()
      break
    case 'clear-search': {
      state.search = ''
      const inp = el<HTMLInputElement>('setting-search')
      if (inp) {
        inp.value = ''
        inp.focus()
      }
      redrawFilteredSettings()
      break
    }
    case 'undo-console':
      undoConsole()
      break
    case 'reset-engine':
      resetEngineOverrides()
      break
    case 'reset-remap':
      await resetRemap()
      break
    case 'install-dlss-fg':
      await installRuntimeIds(dlssFgStackState().missingIds)
      break
    case 'reload-settings':
      await refreshSettings(true)
      break
    case 'reload-bindings':
      state.capturingBind = null
      await refreshBindings(true)
      break
    case 'reset-tab':
      await resetActiveSettingsTab({ changePath })
      break
    case 'reset-setting':
      if (triggerBtn?.dataset.revertKey) await resetSetting(triggerBtn.dataset.revertKey, { changePath })
      break
    case 'changed-filter':
      state.changedOnly = !state.changedOnly
      redrawFilteredSettings()
      break
    case 'copy-runtime-dir': {
      const dir = larpRootDir()
      if (!dir) break
      await navigator.clipboard.writeText(dir)
      setNotice('Copied runtime directory path.')
      break
    }
    case 'copy-diagnostics':
    case 'jump-latest':
    case 'copy-logs':
    case 'clear-logs':
      await runLogAction(name, triggerBtn)
      break
    case 'open-cache': {
      if (state.cacheEdit && !state.cacheEdit.saved) void changePath('cacheDir', state.cacheEdit.value.trim())
      const edit = state.cacheEdit
      if (edit) {
        const saved = await edit.saved
        if (state.cacheEdit !== edit) return
        state.cacheEdit = undefined
        if (!saved || state.config.paths.cacheDir !== edit.value) return
      } else if (state.cacheWrite) {
        try { await state.cacheWrite.done } catch { return }
        await refreshReady()
        if (state.pathStates.cacheDir.state !== 'ok') return
        if (state.cacheEdit) return
      }
      if (triggerBtn?.isConnected === false) return
      await invoke<void>('open_cache', { path: state.config.paths.cacheDir })
      break
    }
    case 'open-logs':
      await invoke<void>('open_logs')
      break
    case 'setup-recheck':
    case 'setup-pagefile':
    case 'setup-review':
    case 'setup-restore':
    case 'setup-fix':
    case 'setup-shader-folder':
    case 'setup-apply-all':
      await runSetupAction(name, triggerBtn)
      updateSystemBadge()
      break
    case 'show-saves':
      if (state.pathStates.dataDir.state !== 'ok') {
        selectSettingsSection('launcher', selectTab, 'dataDir')
      } else {
        selectTab('Saves')
        el('saves-heading')?.focus()
        el('saves-heading')?.scrollIntoView({ block: 'start' })
      }
      break
    case 'saves-refresh':
    case 'saves-backup':
    case 'saves-restore':
    case 'saves-open':
    case 'saves-browse':
    case 'saves-import':
    case 'saves-use':
      await runSaveAction(name, triggerBtn)
      break
  }
}

async function syncWindowMaxState(): Promise<void> {
  try {
    const maximized = await getCurrentWindow().isMaximized()
    const frame = el('app-frame')
    if (frame) frame.classList.toggle('is-maximized', maximized)
    const btn = el<HTMLButtonElement>('win-max-btn')
    if (btn) {
      btn.innerHTML = maximized ? icons.winRestore : icons.winMax
      btn.setAttribute('aria-label', maximized ? 'Restore window' : 'Maximize window')
      btn.title = maximized ? 'Restore' : 'Maximize'
    }
  } catch {
    // Ignore when running outside Tauri window context
  }
}

let shellObserver: ResizeObserver | undefined

/** Shrinks the tabs first and then hides the name beside the logo. */
function fitTopBar(): void {
  const top = app.querySelector<HTMLElement>('.top')
  const nav = top?.querySelector<HTMLElement>('.nav')
  if (!top || !nav) return
  // Measure only tab boxes. The animated slab and badge can extend beyond them.
  const tabs = nav.querySelectorAll<HTMLElement>('.nv')
  const overflows = () => {
    const first = tabs[0].getBoundingClientRect()
    const last = tabs[tabs.length - 1].getBoundingClientRect()
    const span = Math.max(first.right, last.right) - Math.min(first.left, last.left)
    const padding = parseFloat(getComputedStyle(nav).paddingInlineStart)
    return span + 2 * padding > nav.getBoundingClientRect().width + 0.5
  }
  top.classList.remove('compact', 'tight')
  if (!overflows()) return
  top.classList.add('compact')
  if (overflows()) top.classList.add('tight')
}

function fitShell(): void {
  fitTopBar()
  positionMarks()
}

function mountShell(): void {
  state.tab = normalizeTab(state.tab)
  listenForClose()
  window.addEventListener('resize', fitShell)
  void document.fonts.ready.then(fitShell)
  const brandMark = markSvg('class="brand-mark" width="30" height="30" aria-hidden="true" data-tauri-drag-region')
  closeDropdown(app)
  app.innerHTML = `
    <div class="app-frame" id="app-frame">
      <div class="titlebar" data-tauri-drag-region>
        <div class="win-controls" role="group" aria-label="Window controls">
          <button type="button" class="win-btn" data-action="win-min" title="Minimize" aria-label="Minimize window">${icons.winMin}</button>
          <button type="button" class="win-btn" id="win-max-btn" data-action="win-max" title="Maximize" aria-label="Maximize window">${icons.winMax}</button>
          <button type="button" class="win-btn close" data-action="win-close" title="Close" aria-label="Close window">${icons.winClose}</button>
        </div>
      </div>

      <header class="top" data-tauri-drag-region>
        <div class="brand" data-tauri-drag-region>${brandMark}<b data-tauri-drag-region>Octumbra</b></div>
        <nav class="nav" role="tablist" aria-label="Primary views">
          <span class="slab"></span>
          ${primary.map(id => `<button class="nv" id="tab-${id}" role="tab" data-tab="${id}" aria-controls="pane"
            aria-selected="${id === primaryTab()}">${esc(id)}
            ${id === 'System' ? '<span class="badge" id="nav-badge-system" aria-hidden="true" hidden></span>' : ''}
          </button>`).join('')}
        </nav>
        <div class="grow" data-tauri-drag-region></div>
      </header>
      <main class="canvas" id="canvas">
        <div class="canvas-inner">
          <div class="notice error" id="core-mismatch" role="alert" hidden></div>
          <div class="notice" id="notice" role="status" hidden></div>
          <div class="launch-notices">${launchNotices()}</div>
          <div id="pane" role="tabpanel"></div>
        </div>
      </main>

      ${actionbar()}
    </div>`

  if (state.coreMismatch) drawCoreMismatch()
  el<HTMLInputElement>('play-after')!.onchange = event => {
    setPlayWhenDone((event.target as HTMLInputElement).checked)
    updateChrome()
  }
  shellObserver?.disconnect()
  shellObserver = new ResizeObserver(fitShell)
  shellObserver.observe(app.querySelector('.top')!)
  fitShell()
}

function playBrandIntro(): void {
  splashDismissRequested = true
  startBootSplash()
  scheduleSplashDismiss()
}

connectViews({
  renderPane,
  changePath,
  updateChrome,
  updateTopbarLiveChip,
  updateQuickGraphics,
  drawSettingsTabContent,
  syncSettingsCounts,
  refreshSettingsViewPreservingFocus,
})

export {
  app,
  launchProcess,
  mountShell,
  playBrandIntro,
  renderPane,
  runAction,
  selectTab,
  startBootSplash,
  syncWindowMaxState,
  updateChrome,
  updateSystemBadge,
  updateTopbarLiveChip,
}
