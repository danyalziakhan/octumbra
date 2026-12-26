import { icons } from '../controls'
import { setNotice } from '../feedback'
import {
  compactGpuName,
  el,
  formatBytes,
  isBulkSetupFix,
  isBusyProcess,
  larpRootDir,
  runtimePercent,
  selectedRuntimes,
} from '../render'
import { state } from '../state'
import { updateCoreMismatch } from '../core-pairing'
import { type Package, type RuntimeStatus, type SetupCheck, type SetupOutcome, type SetupPreview } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { mountLogs, renderLogs } from './logs'
import { confirmSetupPreview, renderSetupGuide, setupOutcomeText } from './setup-review'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

import './system.css'

function renderRuntimeBadgeHtml(status: string): string {
  if (state.runtimeLoading) return 'Checking…'
  if (status === 'Verified') return 'Verified'
  if (status === 'Downloading') return 'Downloading'
  if (status === 'Installed') return 'Needs repair'
  return 'Not installed'
}

function runtimeDot(status: string): string {
  return status === 'Verified' ? 'ok' : status === 'Installed' ? 'warn' : status === 'Downloading' ? 'live' : 'hollow'
}

function renderRuntimeRow(pkg: Package): string {
  const id = esc(pkg.id)
  const status = state.runtimeProgress?.id === pkg.id ? 'Downloading' : pkg.status
  const unavailable = !state.config.paths.larpExe || state.runtimeLoading
  return `
    <article class="runtime-row">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <span class="dot ${runtimeDot(status)}" id="rt-dot-${id}"></span>
          <h3 class="runtime-title" id="package-${id}">${esc(pkg.title)}</h3>
        </div>
        ${pkg.detail && pkg.detail !== pkg.title ? `<p class="runtime-detail">${esc(pkg.detail)}</p>` : ''}
        ${pkg.missing.length ? `<p class="runtime-files-note">Missing: ${esc(pkg.missing.join(', '))}</p>` : ''}
        ${pkg.mismatched.length ? `<p class="runtime-files-note">SHA-256 differs: ${esc(pkg.mismatched.join(', '))}</p>` : ''}
      </div>
      <div class="runtime-actions" role="group" aria-labelledby="package-${id}">
        <span class="component-status" id="badge-${id}" data-status="${esc(status)}">${renderRuntimeBadgeHtml(status)}</span>
        ${pkg.status !== 'Verified' ? `<button type="button" class="btn sm ${pkg.status === 'Installed' ? 'primary' : ''}" data-runtime="${id}" data-unavailable="${unavailable}">
          ${pkg.status === 'Installed' ? 'Repair' : icons.download + 'Install'}
        </button>` : ''}
        <button type="button" class="btn sm ghost icon-only component-more" id="more-${id}" popovertarget="actions-${id}" aria-label="More actions for ${esc(pkg.title)}">⋯</button>
        <div popover="auto" id="actions-${id}" class="component-menu" role="group" aria-labelledby="package-${id}">
          <button type="button" class="btn sm ghost" data-runtime="import" data-package="${id}" data-unavailable="${unavailable}">${icons.upload}Import file…</button>
          <button type="button" class="btn sm ghost" data-open-runtime-folder="${id}"${!larpRootDir() ? ' disabled' : ''}>${icons.folder}Open folder</button>
        </div>
      </div>
      <div class="runtime-progress-slot" id="progress-${id}" hidden role="status">
        <div class="runtime-progress-meta">
          <span id="progress-label-${id}"></span>
          <span id="progress-pct-${id}"></span>
        </div>
        <div class="progress-track indeterminate" id="progress-track-${id}">
          <div class="progress-fill" id="progress-fill-${id}"></div>
        </div>
      </div>
    </article>`
}

function renderRuntimes(): string {
  const root = larpRootDir()
  const { recommended, optional, pending, verified } = selectedRuntimes()
  const ready = !!root && state.runtimesChecked && !state.runtimeLoading
  return `<section id="runtime-section" aria-labelledby="runtimes-heading">
    <div class="card-head">
      <h2 class="card-title" id="runtimes-heading">Runtimes</h2>
      ${recommended.length ? `<span class="component-status" data-status="${!pending.length && ready ? 'Verified' : ''}">${state.runtimeLoading ? 'Checking…' : esc(`${verified}/${recommended.length} Verified`)}</span>` : ''}
      ${pending.length && ready ? `<button type="button" class="btn sm" data-runtime="all">${icons.download}Install recommended</button>` : ''}
    </div>
    ${recommended.map(renderRuntimeRow).join('')}
    ${optional.length ? `<details id="optional-runtimes"${state.optionalRuntimesOpen ? ' open' : ''}>
      <summary>Optional runtimes (${optional.length})
        <span class="checks-show">Show</span><span class="checks-hide">Hide</span>
      </summary>
      ${optional.map(renderRuntimeRow).join('')}
    </details>` : ''}
    ${!state.packages.length ? `<div class="empty-state">${state.runtimeLoading ? 'Verifying local runtime SHA-256 digests…'
      : root ? 'No components found. Recheck all to try again.' : 'Check the Octumbra core in Settings → Launcher → Folders first.'}</div>` : ''}
    ${root ? `<div class="runtimes-dir">
      <bdi dir="ltr" class="runtimes-dir-text" title="${esc(root)}">${esc(root)}</bdi>
      <button type="button" class="btn sm icon-only ghost" data-action="copy-runtime-dir" title="Copy runtime folder path" aria-label="Copy runtime folder path">${icons.copy}</button>
      <button type="button" class="btn sm" data-open-runtime-folder="">${icons.folder}Open folder</button>
    </div>` : ''}
  </section>`
}

// Use a native popover for Escape, focus order and outside clicks. Position it
// against the trigger without depending on CSS anchor support in the webview.
function wireComponentMenus(): void {
  for (const button of document.querySelectorAll<HTMLButtonElement>('.component-more')) {
    const menu = button.popoverTargetElement as HTMLElement
    menu.addEventListener('toggle', () => {
      if (!menu.matches(':popover-open')) return
      const canvas = el('canvas')
      const close = () => { if (menu.isConnected) menu.hidePopover() }
      canvas?.addEventListener('scroll', close, { once: true })
      menu.addEventListener('beforetoggle', () => canvas?.removeEventListener('scroll', close), { once: true })
      const rect = button.getBoundingClientRect()
      const x = rect.right - menu.offsetWidth
      menu.style.left = Math.max(4, Math.min(x, innerWidth - menu.offsetWidth - 4)) + 'px'
      menu.style.top = (rect.bottom + menu.offsetHeight + 4 <= innerHeight
        ? rect.bottom + 4 : Math.max(4, rect.top - menu.offsetHeight - 4)) + 'px'
    })
    menu.addEventListener('click', event => {
      if ((event.target as Element).closest('button')) {
        menu.hidePopover()
        button.focus({ preventScroll: true })
      }
    })
  }
}

function drawRuntimeProgress(): void {
  if (state.tab === 'Settings') {
    for (const slot of document.querySelectorAll<HTMLElement>('[data-runtime-percent]')) {
      const percent = runtimePercent(slot.dataset.runtimePercent!)
      if (slot.textContent !== percent) slot.textContent = percent
    }
    return
  }
  for (const pkg of state.packages) {
    const slot = el('progress-' + pkg.id)
    const badge = el('badge-' + pkg.id)
    const dot = el('rt-dot-' + pkg.id)
    if (!slot || !badge) continue

    const update = state.runtimeProgress
    const action = badge.parentElement?.querySelector<HTMLButtonElement>(':scope > [data-runtime]')
    if (action) action.hidden = pkg.status === 'Verified' || (update?.id === pkg.id)
    if (update?.id === pkg.id) {
      slot.hidden = false
      badge.dataset.status = 'Downloading'
      badge.innerHTML = renderRuntimeBadgeHtml('Downloading')
      if (dot) dot.className = 'dot live'

      const labelEl = el('progress-label-' + pkg.id)
      const pctEl = el('progress-pct-' + pkg.id)
      const track = el('progress-track-' + pkg.id)
      const fill = el('progress-fill-' + pkg.id)

      const sizeText = update.total
        ? `${formatBytes(update.bytes)} / ${formatBytes(update.total)}`
        : update.bytes > 0
          ? formatBytes(update.bytes)
          : ''
      const message = update.message
      if (labelEl) labelEl.textContent = sizeText ? `${message} · ${sizeText}` : message

      const hasTotal = update.total != null && update.total > 0
      const pct = hasTotal ? Math.min(100, Math.round((Math.min(update.bytes, update.total!) / update.total!) * 100)) : null
      if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
      if (track && fill) {
        track.classList.toggle('indeterminate', !hasTotal)
        fill.style.width = pct != null ? `${pct}%` : '34%'
      }
    } else {
      slot.hidden = true
      badge.dataset.status = pkg.status
      badge.innerHTML = renderRuntimeBadgeHtml(pkg.status)
      if (dot) {
        dot.className = 'dot ' + runtimeDot(pkg.status)
      }
    }
  }
}

async function refreshRuntimes(rerender = true): Promise<void> {
  const firstCheck = !state.runtimesChecked
  const previousMismatch = state.coreMismatch
  const request = ++state.runtimeRequest
  state.runtimeLoading = true
  if (rerender && state.tab === 'System') views.renderPane()
  try {
    const next = await invoke<RuntimeStatus>('runtime_status', { larpExe: state.config.paths.larpExe })
    if (request === state.runtimeRequest) {
      state.packages = next.packages
      if (next.mismatch || state.coreMismatch) updateCoreMismatch(next.mismatch)
      state.runtimesChecked = true
    }
  } catch (error) {
    if (request === state.runtimeRequest && rerender) setNotice(error, true)
  } finally {
    if (request === state.runtimeRequest) {
      state.runtimeLoading = false
      if ((firstCheck || previousMismatch !== state.coreMismatch) && state.runtimesChecked) state.runtimeAuto?.changed()
      else state.runtimeAuto?.settled()
      if (state.tab === 'System') views.renderPane()
      else if (state.tab === 'Play') {
        views.updateQuickGraphics()
      } else if (state.tab === 'Settings' && (state.settingsTab === 'graphics' ||
        state.search || state.changedOnly || (state.settingsTab === 'controls' && state.config.launch.dsInput === 'sdl'))) {
        views.drawSettingsTabContent()
        views.updateChrome()
      } else {
        views.updateChrome()
      }
    }
  }
}

export function finishRuntimeInstall(): void {
  state.runtimeBusy = false
  state.runtimeProgress = undefined
  if (state.tab === 'System') views.renderPane()
  else if (state.tab === 'Play') {
    views.updateQuickGraphics()
  } else if (state.tab === 'Settings') views.refreshSettingsViewPreservingFocus()
  views.updateChrome()
  state.runtimeAuto?.settled()
}

async function installRuntimeIds(ids: string[], trigger?: import('../runtime-auto').RuntimeTrigger, batch?: number): Promise<void> {
  const larpExe = state.config.paths.larpExe
  if (state.runtimeBusy || state.setupBusy || state.process?.active ||
      (state.starting && !trigger) || !larpExe || !ids.length) return
  if (!trigger) {
    if (state.runtimeAuto?.active) return
    state.runtimeAuto?.retry(ids)
    state.runtimeBusy = true
    setNotice()
  }
  const request = ++state.runtimeRequest
  state.runtimeLoading = false
  try {
    if (!trigger && ids.length > 1) batch = await invoke<number>('begin_runtime_batch', { automatic: false })
    for (const id of ids) {
      // An edit can switch providers or disable an opt-in while the previous DLL downloads.
      if (request !== state.runtimeRequest || larpExe !== state.config.paths.larpExe ||
          state.process?.active || state.setupBusy) return
      if (trigger && state.runtimeAuto?.canceling) return
      if (trigger && (!state.config.launch.autoRuntimes || !selectedRuntimes().pending.some(pkg => pkg.id === id && pkg.status === 'Missing'))) continue
      const title = state.packages.find(pkg => pkg.id === id)?.title ?? id
      state.runtimeProgress = { id, message: `Installing ${title}…`, bytes: 0, total: null }
      if (state.tab === 'Settings' && (state.settingsTab === 'graphics' || state.search || state.changedOnly)) {
        views.refreshSettingsViewPreservingFocus()
      } else views.updateChrome()
      drawRuntimeProgress()
      const packages = await invoke<Package[]>('install_runtimes', { larpExe, id, automatic: !!trigger, batch })
      if (request !== state.runtimeRequest || larpExe !== state.config.paths.larpExe) return
      state.packages = packages
      state.runtimesChecked = true
      state.runtimeAuto?.settled()
    }
    if (!trigger) setNotice('Runtime installation complete.')
  } catch (error) {
    if (trigger) throw error
    if (request === state.runtimeRequest) await refreshRuntimes(false)
    setNotice(error, true)
  } finally {
    if (!trigger) finishRuntimeInstall()
  }
}

async function runRuntimeAction(act: string, id?: string): Promise<void> {
  if (state.runtimeBusy || state.runtimeAuto?.active || state.setupBusy || isBusyProcess() || !state.config.paths.larpExe) return
  if (act !== 'import') {
    await installRuntimeIds(act === 'all' ? selectedRuntimes().pending.map(pkg => pkg.id) : [act])
    return
  }
  const larpExe = state.config.paths.larpExe
  const selection = await open({
    title: 'Import runtime files',
    multiple: true,
    filters: [{ name: 'Runtime files', extensions: ['dll', 'zip', 'nupkg', 'txt'] }],
  })
  const files = Array.isArray(selection) ? selection : selection ? [selection] : []
  if (!id || !files.length || state.runtimeBusy || state.runtimeAuto?.active || state.setupBusy || isBusyProcess() ||
      larpExe !== state.config.paths.larpExe) return

  state.runtimeAuto?.retry([id])
  state.runtimeBusy = true
  const request = ++state.runtimeRequest
  state.runtimeLoading = false
  state.runtimeProgress = { id, message: 'Preparing…', bytes: 0, total: null }
  views.updateChrome()
  drawRuntimeProgress()
  setNotice()
  try {
    const packages = await invoke<Package[]>('import_runtime', { larpExe, id, files })
    if (request !== state.runtimeRequest || larpExe !== state.config.paths.larpExe) return
    state.packages = packages
    state.runtimesChecked = true
    setNotice('Verified and imported runtime files.')
  } catch (error) {
    setNotice(error, true)
    if (request === state.runtimeRequest) await refreshRuntimes(false)
  } finally {
    finishRuntimeInstall()
  }
}

async function openRuntimeFolder(pkgId: string): Promise<void> {
  if (!larpRootDir()) return
  await invoke<void>('open_runtime_folder', { larpExe: state.config.paths.larpExe, id: pkgId || null })
}

async function refreshPcChecks(coreChanged = false): Promise<void> {
  if (coreChanged) {
    state.setupRevision++
    state.setupChecks = []
    state.setupResults = {}
  }
  if (state.setupLoading) {
    if (coreChanged) state.recheckCore = true
    return
  }
  state.setupLoading = true
  if (state.tab === 'System') views.renderPane()
  try {
    const revision = state.setupRevision
    const snapshot = JSON.stringify(state.config)
    const checks = await invoke<SetupCheck[]>('pc_checks', {
      config: state.config,
    })
    if (snapshot === JSON.stringify(state.config) && revision === state.setupRevision) {
      state.setupChecks = checks
    }
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.setupLoading = false
    if (state.recheckCore) {
      state.recheckCore = false
      await refreshPcChecks()
    }
    if (state.tab === 'System') views.renderPane()
    else views.updateChrome()
    updateSetupBadge()
  }
}

function updateSetupBadge(): void {
  const badge = el('nav-badge-setup')
  if (!badge) return
  const problems = state.setupChecks.filter(c => c.status === 'bad' || c.status === 'warn').length
  badge.hidden = problems === 0
  badge.textContent = String(problems)
}

async function applySetupFix(id: string): Promise<boolean> {
  state.setupBusy = id
  if (state.tab === 'System') views.renderPane()
  try {
    if (id === 'shader-folder') {
      // Only the setting changes. The old folder may be a mod someone still wants.
      delete state.setupResults[id]
      await invoke<void>('check_bundled_shaders', { larpExe: state.config.paths.larpExe })
      if (!await views.changePath('shaderReplace', '')) {
        state.setupResults[id] = `The shader folder setting was not changed. ${state.notice?.text ?? ''}`
        return false
      }
      state.setupResults[id] = 'Octumbra now uses its bundled shaders. The old folder was kept.'
    } else if (id === 'gpu') {
      await invoke<void>('open_link', { name: 'larpcity-releases' })
    } else if (id === 'driver') {
      await invoke<void>('open_link', { name: 'nvidia-driver' })
    } else {
      if (['nvprofile', 'gpupref', 'shaders'].includes(id)) await state.runtimeAuto?.stop()
      state.setupResults[id] = await invoke<string>('pc_fix', { config: state.config, id })
    }
    return true
  } catch (error) {
    state.setupResults[id] = String(error)
    return false
  } finally {
    state.setupBusy = null
    state.runtimeAuto?.settled()
    // An import button mounted during the PC fix was disabled by the shared lock.
    if (state.tab === 'Saves') views.renderPane()
    else if (state.tab !== 'System') views.updateChrome()
  }
}

/**
 * Previews a reviewed change (`pagefile`, `dxr`) or its restore, applies it
 * only after an explicit Apply, and reports the outcome. A canceled Windows
 * prompt is reported neutrally.
 */
async function reviewSetupChange(id: string, restore: boolean): Promise<void> {
  if (state.setupBusy || state.setupLoading || state.runtimeBusy || state.starting) return
  const revision = state.setupRevision
  const config = JSON.stringify(state.config)
  let preview: SetupPreview
  state.setupBusy = id
  if (state.tab === 'System') views.renderPane()
  try {
    preview = await invoke<SetupPreview>('pc_setup_preview', { config: state.config, id, restore })
  } catch (error) {
    state.setupResults[id] = String(error)
    setNotice(String(error), true)
    return
  } finally {
    state.setupBusy = null
    state.runtimeAuto?.settled()
    if (state.tab === 'System') views.renderPane()
  }
  if (!await confirmSetupPreview(id, preview)) {
    el(`setup-${restore ? 'restore' : 'review'}-${id}`)?.focus({ preventScroll: true })
    return
  }
  // Settings or the selected core changed while the dialog was open.
  if (revision !== state.setupRevision || config !== JSON.stringify(state.config) || state.setupBusy) {
    setNotice('Something changed since the preview, so nothing was changed. Review it again.', true)
    return
  }
  state.setupBusy = id
  if (state.tab === 'System') views.renderPane()
  let message: { text: string, error: boolean }
  try {
    if (id === 'dxr') {
      await state.runtimeAuto?.stop()
      if (revision !== state.setupRevision || config !== JSON.stringify(state.config)) {
        setNotice('Something changed since the preview, so nothing was changed. Review it again.', true)
        return
      }
    }
    const result = await invoke<SetupOutcome>('pc_setup_apply', { config: state.config, id, restore, token: preview.token })
    message = setupOutcomeText(id, restore, result)
  } catch (error) {
    message = { text: String(error), error: true }
  } finally {
    state.setupBusy = null
    state.runtimeAuto?.settled()
    if (state.tab === 'System') views.renderPane()
  }
  state.setupResults[id] = message.text
  await refreshPcChecks()
  setNotice(message.text, message.error)
}

async function applyAllSetupFixes(): Promise<void> {
  const fixable = state.setupChecks.filter(isBulkSetupFix)
  const errors: string[] = []
  for (const check of fixable) {
    if (!await applySetupFix(check.id)) errors.push(state.setupResults[check.id])
  }
  await refreshPcChecks()
  if (errors.length) {
    setNotice(errors.join('\n'), true)
    return
  }
  const reboot = fixable.some(c => c.reboot)
  setNotice(reboot ? 'Recommended fixes applied. Restart Windows so the pagefile / GPU scheduling changes take effect.' : 'Recommended fixes applied.')
}

function renderHardware(): string {
  const hw = state.hardware
  const unknown = state.hardwarePending ? 'Detecting…' : 'Not reported'
  const driver = state.setupChecks.find(check => check.id === 'driver')
  // Older backends expose only the NVIDIA setup check with its recommendation.
  const version = hw?.driverVersion || driver?.detail.match(/^Version (\d+(?:\.\d+)*)\.(?: |$)/)?.[1]
  const facts = [
    ['Graphics', compactGpuName(hw?.gpu)],
    ['VRAM', hw?.vramBytes ? `${Math.round(hw.vramBytes / 2 ** 30)} GB` : unknown],
    ['Driver', version || (driver?.detail ? driver.detail : state.setupLoading ? 'Checking…' : 'Not reported')],
    ['CPU', hw?.logicalCores ? `${hw.logicalCores} threads` : unknown],
    ['OS', hw?.os || unknown],
  ]
  return `<dl class="system-hardware">${facts.map(([label, value]) =>
    `<div><dt>${esc(label)}</dt><dd><bdi>${esc(value)}</bdi></dd></div>`).join('')}</dl>`
}

function renderSetupRow(check: SetupCheck): string {
  const dot = check.status === 'ok' ? 'ok' : check.status === 'info' ? 'hollow' : 'warn'
  const busy = state.setupBusy === check.id
  const result = state.setupResults[check.id]
  const flags = [check.admin ? 'Admin' : '', check.reboot ? 'Restart' : ''].filter(Boolean)
  const locked = state.setupBusy || state.setupLoading || state.runtimeBusy || state.starting ? ' disabled' : ''
  const id = esc(check.id)
  const actions = [
    check.fix ? `<button type="button" class="btn sm ${check.status === 'bad' ? 'primary' : ''}" data-action="setup-fix" data-fix="${id}"${locked}>
          ${busy ? icons.refresh : ''}<span>${busy ? 'Applying…' : esc(check.fix)}</span>
        </button>` : '',
    check.review ? `<button type="button" class="btn sm ${check.status === 'bad' ? 'primary' : ''}" id="setup-review-${id}" data-action="setup-review" data-fix="${id}"${locked}>
          ${busy ? icons.refresh : icons.search}<span>${busy ? 'Checking…' : esc(check.review)}</span>
        </button>` : '',
    check.restore ? `<button type="button" class="btn sm ghost" id="setup-restore-${id}" data-action="setup-restore" data-fix="${id}"${locked}>
          ${icons.revert}<span>Restore previous</span>
        </button>` : '',
  ].filter(Boolean)
  return `
    <article class="runtime-row setup-row" data-status="${esc(check.status)}">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <span class="dot ${dot}"></span>
          <h3 class="runtime-title">${esc(check.title)}</h3>
          ${check.status === 'bad' ? `<span class="runtime-tag setup-tag-bad">Fix needed</span>` : ''}
          ${check.status === 'info' ? `<span class="runtime-tag">Info</span>` : ''}
          ${check.pendingRestart ? `<span class="runtime-tag setup-tag-restart">Restart needed</span>` : ''}
        </div>
        ${check.detail && check.detail !== check.title ? `<p class="runtime-detail">${esc(check.detail)}</p>` : ''}
        ${result ? `<p class="runtime-files-note">${esc(result)}</p>` : ''}
        ${renderSetupGuide(check)}
      </div>
      ${actions.length ? `<div class="runtime-actions" role="group" aria-label="${esc(check.title)}">
        ${check.fix || check.review ? flags.map(flag => `<span class="runtime-tag">${esc(flag)}</span>`).join('') : ''}
        ${actions.join('')}
      </div>` : ''}
    </article>`
}

function renderSetup(): string {
  const fixable = state.setupChecks.filter(isBulkSetupFix)
  const recommendations = state.setupChecks
  const passed = recommendations.filter(check => check.status === 'ok')
  const remaining = ['bad', 'warn', 'info'].flatMap(status => recommendations.filter(check => check.status === status))
  return `
    <div class="runtimes-stack system-page">
      <div class="page-head">
        <h1>System</h1>
        <div class="runtime-actions">
          ${state.boot.platform.actions.includes('benchmark') ? `<button type="button" class="btn ghost" data-tab="Benchmark">${icons.benchmark}<span>Benchmark</span></button>` : ''}
          <button type="button" class="btn" id="setup-recheck" data-action="setup-recheck">${icons.refresh}<span>Recheck all</span></button>
        </div>
      </div>
      ${renderHardware()}
      <section aria-labelledby="recommendations-heading">
        <div class="card-head">
          <h2 class="card-title" id="recommendations-heading">PC recommendations</h2>
          ${state.setupLoading ? `<span class="runtime-detail" role="status">Checking…</span>` : ''}
          ${fixable.length > 1 ? `<button type="button" class="btn sm" id="setup-apply-all" data-action="setup-apply-all"${state.setupBusy || state.setupLoading || state.runtimeBusy ? ' disabled' : ''}>
            ${icons.check}<span>Apply all recommended (${esc(fixable.length)})</span>
          </button>` : ''}
        </div>
        ${remaining.map(renderSetupRow).join('')}
        ${!state.setupChecks.length && !state.setupLoading ? `<p class="runtime-detail">No PC checks available.</p>` : ''}
        ${passed.length ? `<details id="passed-checks"${state.passedChecksOpen ? ' open' : ''}>
          <summary>${icons.check}${passed.length === 1 ? '1 check passed' : esc(`${passed.length} checks passed`)}
            <span class="checks-show">Show</span><span class="checks-hide">Hide</span>
          </summary>
          ${passed.map(renderSetupRow).join('')}
        </details>` : ''}
      </section>
      ${renderRuntimes()}
      ${renderLogs()}
    </div>`
}

const systemPage: Page = {
  render: renderSetup,
  restoreFocus: true,
  mounted() {
    const checks = el<HTMLDetailsElement>('passed-checks')
    if (checks) checks.ontoggle = () => {
      if (checks.isConnected) state.passedChecksOpen = checks.open
    }
    const optional = el<HTMLDetailsElement>('optional-runtimes')
    if (optional) optional.ontoggle = () => {
      if (optional.isConnected) state.optionalRuntimesOpen = optional.open
    }
    mountLogs()
    wireComponentMenus()
    drawRuntimeProgress()
  },
}

async function runSetupAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  if (state.setupBusy || state.runtimeBusy || state.starting) return
  switch (name) {
    case 'setup-recheck':
      if (state.setupLoading || state.runtimeLoading || state.runtimeBusy) return
      for (const check of state.setupChecks) delete state.setupResults[check.id]
      await Promise.all([refreshPcChecks(), state.runtimeAuto?.active ? undefined : refreshRuntimes()])
      break
    case 'setup-pagefile':
      // The 1455 notice opens the same reviewed preview as the System row.
      if (state.setupChecks.some(c => c.id === 'pagefile' && c.review)) await reviewSetupChange('pagefile', false)
      break
    case 'setup-review':
    case 'setup-restore': {
      const id = triggerBtn?.dataset.fix ?? ''
      if (id === 'pagefile' || id === 'dxr') await reviewSetupChange(id, name === 'setup-restore')
      break
    }
    case 'setup-shader-folder':
    case 'setup-fix': {
      // Notices offer the shader folder fix without a row of their own.
      const id = name === 'setup-shader-folder' ? 'shader-folder' : triggerBtn?.dataset.fix ?? ''
      if (id) {
        const ok = await applySetupFix(id)
        await refreshPcChecks()
        if (state.setupResults[id] && (!ok || id === 'shader-folder' || state.setupChecks.some(c => c.id === id && c.status === 'ok'))) {
          setNotice(state.setupResults[id], !ok)
        }
      }
      break
    }
    case 'setup-apply-all':
      await applyAllSetupFixes()
      break
  }
}

export {
  drawRuntimeProgress,
  installRuntimeIds,
  openRuntimeFolder,
  refreshPcChecks,
  refreshRuntimes,
  reviewSetupChange,
  runRuntimeAction,
  runSetupAction,
  systemPage,
  updateSetupBadge,
}
