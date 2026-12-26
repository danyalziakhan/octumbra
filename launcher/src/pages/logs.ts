import { copyDiagnostics, type DiagnosticLogLine, type DiagnosticStatus } from '../api/diagnostics'
import { defaultUpscalerMode, icons, launchFields } from '../controls'
import { flashCopied, setNotice } from '../feedback'
import { el, isBulkSetupFix, larpRootDir, settingValue, shaderFolderIssue } from '../render'
import { state, type NoticeAction } from '../state'
import { type ProcessStatus } from '../types'
import { esc, renderChoices, renderSwitch } from '../ui'
import { LogBuffer, logSearch, matchesLog, type StoredLogLine } from './log-buffer'

function refineFailureNotice({ kind, message: raw, startupError, total }: ProcessStatus): { text: string; actions: NoticeAction[] } {
  // Keep native crash details in Logs. Only the current child's diagnosis
  // can offer a startup action, never an HRESULT quoted in another message.
  const logs = { label: 'Open Logs Folder', action: 'open-logs' }
  if (startupError === 'agility') {
    return {
      text: 'Direct3D 12 failed to start (0x887E0003). Check the Agility SDK and install or repair it if needed.',
      actions: [{ label: 'Open Runtimes', action: 'notice-open-runtimes', primary: true }, logs],
    }
  }
  if (startupError === 'enhancedBarriers') {
    return {
      text: 'Octumbra requires Direct3D 12 enhanced barriers, which are unavailable on the selected GPU (0x887A0004).',
      actions: [{ ...logs, primary: true }],
    }
  }
  if (startupError && typeof startupError === 'object' && 'd3d12' in startupError) {
    const code = '0x' + startupError.d3d12.toString(16).toUpperCase().padStart(8, '0')
    return {
      text: `Octumbra could not initialize Direct3D 12 (${code}). See launcher.log for details.`,
      actions: [{ ...logs, primary: true }],
    }
  }
  if (startupError === 'gameBuild') {
    return {
      text: 'Unsupported game build. Choose a folder with an unmodified game_scarlett_master.exe from a supported build.',
      actions: [{ label: 'Choose Folder', action: 'notice-pick-game', primary: true }, logs],
    }
  }
  if (kind === 'shaders' && raw === 'Shader preparation incomplete') {
    // An empty scan can be retried with another game folder. Skipped shaders
    // or rejected pipelines alone do not implicate the folder.
    return {
      text: raw,
      actions: total === 0 ? [{ label: 'Choose Folder', action: 'notice-pick-game', primary: true }, logs] : [logs],
    }
  }
  if (raw.startsWith('Incompatible lighting-tile shaders: ')) {
    const custom = state.config.paths.shaderReplace
    const root = larpRootDir()
    const issue = shaderFolderIssue()
    const folder = custom || (root && root + (root.includes('\\') ? '\\' : '/') + 'shader-replace')
    return {
      text: raw + (folder ? ' ' + `Shader folder in use: ${folder}` : issue ? ' ' + issue.detail : ''),
      actions: issue?.fix
        ? [{ label: 'Use bundled shaders', action: 'setup-shader-folder', primary: true }, logs]
        : custom
          ? [{ label: 'Open System', action: 'notice-open-setup', primary: true }, logs]
          : [{ ...logs, primary: true }],
    }
  }
  // Refine the backend's diagnosis, never a code embedded in a panic or quoted game output.
  // In particular, 0xC0000409 alone says nothing about VRAM (#216).
  const isPagefileOom = /^Windows ran out of virtual memory \/ pagefile/i.test(raw)
  const gpuCode = /^GPU (?:failure|Driver Reset \/ Device Removed) \(0x(887a000[567])\)/i.exec(raw)?.[1]
  const isVramOom = /^Out of VRAM\b/i.test(raw)
  if (/internal Octumbra error|0xc0000409/i.test(raw) && !isVramOom) {
    return { text: raw, actions: [logs] }
  }
  if (gpuCode) {
    // Only the canonical Play diagnosis carries a separate removal reason.
    // Neither a hang nor a reset establishes memory pressure.
    const match = kind === 'play'
      ? /^GPU failure \(0x887A0005\)\. (([A-Z_]+) \(0x887A([0-9A-F]{4})\))\.$/.exec(raw)
      : null
    const names: Record<string, string> = {
      '0001': 'DXGI_ERROR_INVALID_CALL',
      '0006': 'DXGI_ERROR_DEVICE_HUNG',
      '0007': 'DXGI_ERROR_DEVICE_RESET',
      '0020': 'DXGI_ERROR_DRIVER_INTERNAL_ERROR',
      '002B': 'DXGI_ERROR_ACCESS_DENIED',
    }
    const reason = match && match[3] !== '0005' && match[2] === (names[match[3]] ?? 'HRESULT') ? match[1] : undefined
    const details = kind === 'play' && !state.config.launch.gpuCrashDiagnostics
      ? launchFields.find(field => field.key === 'gpuCrashDiagnostics') : undefined
    let text = `GPU failure (0x${gpuCode.toUpperCase()})`
    if (reason) text += ' · ' + reason
    if (details) text += '. ' + ['Settings', 'Advanced', details.label].join(' → ') + '. ' + details.description
    return { text, actions: [{ ...logs, primary: true }] }
  }
  const missingFixes = state.setupChecks.filter(isBulkSetupFix)
  const warnings = state.setupChecks.filter(c => (c.status === 'bad' || c.status === 'warn') && !c.fix)

  const actions: NoticeAction[] = []
  if (missingFixes.length > 0) {
    actions.push({ label: `Apply missing fixes (${missingFixes.length})`, action: 'setup-apply-all', primary: true })
    actions.push({ label: 'Open System', action: 'notice-open-setup' })
  }

  if (isPagefileOom) {
    const pf = state.setupChecks.find(c => c.id === 'pagefile')
    if (pf?.review) {
      return {
        text: `Windows ran out of virtual memory (os error 1455). ${pf.detail} Review the suggested pagefile change below, then restart Windows.`,
        actions: [
          { label: 'Review pagefile fix', action: 'setup-pagefile', primary: true },
          { label: 'Open System', action: 'notice-open-setup' },
          { label: 'Open Logs Folder', action: 'open-logs' },
        ],
      }
    }
    const detail = pf?.status === 'warn'
      ? pf.detail
      : 'Free up 20+ GB on your Windows drive (or add a pagefile on another SSD) and close browsers/heavy apps.'
    return {
      text: `Windows ran out of virtual memory (os error 1455). Commit limit was exhausted. ${detail}`,
      actions: [
        { label: 'Open System', action: 'notice-open-setup' },
        { label: 'Open Logs Folder', action: 'open-logs' },
      ],
    }
  }

  if (isVramOom) {
    const prefix = 'Out of video memory'

    if (missingFixes.length > 0) {
      const names = missingFixes.map(c => c.title).join(', ')
      return {
        text: `${prefix}. Review ${names} under PC recommendations in System and try again.`,
        actions: [...actions, { label: 'Open Logs Folder', action: 'open-logs' }],
      }
    }

    // All PC fixes are already applied — only suggest settings not yet lowered.
    const tips: string[] = []
    const tex = String(settingValue('texture_detail') ?? 'default').toLowerCase()
    if (tex === 'default' || tex === 'full' || tex === '0') tips.push('lower Texture Detail (-1 or -2)')
    const fg = String(settingValue('frame_generation') ?? 'off').toLowerCase()
    if (fg !== 'off' && fg !== 'default' && fg !== '0') tips.push('try Frame Generation Off')
    const requested = settingValue('upscaler_mode')
    const mode = requested === 'default' ? defaultUpscalerMode(state.config.launch.console) : requested
    if (settingValue('upscaler') !== 'off' && ['native', 'ultra quality', 'quality'].includes(mode)) {
      tips.push('lower Upscaler Mode to Balanced or Performance')
    }
    if (warnings.length > 0) {
      tips.push(`check ${warnings.map(w => w.title).join(', ')} under PC recommendations in System`)
    }
    tips.push('close browsers and overlays (Discord, GeForce Experience, RivaTuner)')

    const nextStep = tips.length > 0 ? `To reduce GPU memory pressure: ${tips.join('; ')}.` : ''
    return {
      text: `${prefix}. ${nextStep} If this continues, share your logs.`,
      actions: [
        { label: 'Open Graphics Settings', action: 'notice-open-graphics', primary: true },
        { label: 'Open Logs Folder', action: 'open-logs' },
      ],
    }
  }

  actions.push({ label: 'Open Logs Folder', action: 'open-logs' })
  return { text: raw, actions }
}

function showProcessResult(status: DiagnosticStatus): void {
  // Guided setup renders the same diagnosis and recovery inside its shader step.
  if (status.crash) return
  if (status.kind === 'shaders' && status.failed && state.firstRunPending &&
      state.tab === 'Play' && state.pathStates.cacheDir.state === 'ok') return
  if (status.failed && status.message) {
    const refined = refineFailureNotice(status)
    setNotice(refined.text, true, refined.actions)
    if (status.kind === 'shaders' && state.shaderResult) state.shaderResult.notice = state.notice
  } else {
    setNotice(status.message, status.failed)
  }
}

const filters = [
  { value: 'all', label: 'All' },
  { value: 'game', label: 'Game' },
  { value: 'shaders', label: 'Shaders' },
  { value: 'launcher', label: 'Launcher' },
  { value: 'problems', label: 'Problems' },
] as const

let logBuffer = new LogBuffer()
let nextToRender = 0
let pendingFrame: number | undefined
let scrollPosition = 0

function renderLogs(): string {
  return `
    <section class="console-shell" id="log-section" aria-labelledby="logs-heading">
      <div class="card-head">
        <h2 class="card-title" id="logs-heading">Logs</h2>
        <button type="button" class="btn sm" data-action="copy-diagnostics" title="Personal paths are removed">${icons.copy}<span>Copy diagnostics</span></button>
        <button type="button" class="btn sm" data-action="open-logs">${icons.folder}<span>Open folder</span></button>
      </div>
      <div class="console-toolbar">
        ${renderChoices('log-filter', 'logs', 'Log filter', state.logFilter,
          filters.map(option => ({ ...option, count: logBuffer.counts[option.value] })))}
        <label class="search-wrap">
          <span class="search-icon">${icons.search}</span>
          <input class="input" type="search" id="log-search" value="${esc(state.logSearch)}"
            placeholder="Filter lines…" aria-label="Filter log lines" autocomplete="off" spellcheck="false">
        </label>
      </div>
      <div class="console-surface">
        <div class="console-output" id="log-console" role="log" aria-label="Process output" tabindex="0">
          <div class="console-empty" id="log-empty" hidden></div>
          <div id="log-rows"></div>
        </div>
        <button type="button" class="btn sm primary jump-latest" id="jump-latest" data-action="jump-latest" hidden>Jump to latest</button>
      </div>
      <div class="console-actions log-footer">
        <label class="console-autoscroll">
          Auto-scroll
          ${renderSwitch('autoscroll', 'logs', 'Auto-scroll', state.autoScroll)}
        </label>
        <button type="button" class="btn sm" id="copy-logs-btn" data-action="copy-logs">${icons.copy}<span>Copy</span></button>
        <button type="button" class="btn sm" id="clear-logs-btn" data-action="clear-logs">Clear</button>
      </div>
    </section>`
}

function formatPlainLog(line: StoredLogLine): string {
  return `[${line.timestamp}] [${line.source}] ${line.text}\n`
}

function createLogRowElement(line: StoredLogLine, highlights?: RegExp): HTMLDivElement {
  const row = document.createElement('div')
  row.className = 'log-row'
  row.dataset.index = String(line.index)
  row.dataset.level = line.level

  const time = document.createElement('span')
  time.className = 'log-time'
  time.textContent = line.timestamp

  const src = document.createElement('span')
  src.className = 'log-src'
  src.textContent = line.category
  src.title = line.source
  if (line.level === 'warn' || line.level === 'error') {
    const warning = line.level === 'warn'
    const marker = document.createElement('span')
    marker.className = 'log-severity'
    marker.title = warning ? 'Warning' : 'Error'
    marker.setAttribute('role', 'img')
    marker.setAttribute('aria-label', marker.title)
    marker.innerHTML = `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
      ${warning ? '<path d="M8 1.5 15 14H1Z M8 6v3 M8 11.5v.1"/>' : '<circle cx="8" cy="8" r="6.5"/><path d="m5.5 5.5 5 5m0-5-5 5"/>'}
    </svg>`
    src.append(marker)
  }

  const msg = document.createElement('span')
  msg.className = 'log-msg'
  let start = 0
  if (highlights) {
    for (const match of line.text.matchAll(highlights)) {
      const mark = document.createElement('mark')
      mark.textContent = match[0]
      msg.append(line.text.slice(start, match.index), mark)
      start = match.index + match[0].length
    }
    msg.append(line.text.slice(start))
  } else {
    msg.textContent = line.text
  }
  row.append(time, src, msg)
  return row
}

function appendLogs(batch: DiagnosticLogLine[], timestamp: string): void {
  logBuffer.append(batch, timestamp)
  // Adapted from PengVIn by joshdude (GPL-3.0-or-later),
  // 988fe7da and 92932246. Normalize complete CSI controls once on ingestion
  // so search, highlighting and copy share identical text even for older hosts.
  const lines = logBuffer.lines
  for (let i = Math.max(0, lines.length - batch.length); i < lines.length; i++) {
    const line = lines[i]
    if (/[\x1b\x9b]/.test(line.text)) {
      const suffix = line.text.endsWith(' [truncated]') ? ' [truncated]' : ''
      const body = line.text.slice(0, line.text.length - suffix.length)
      line.text = body.replace(/(?:\x1b\[|\x9b)[0-?]*[ -/]*[@-~]/g, '') + suffix
    }
  }
  if (state.tab !== 'System' || pendingFrame !== undefined) return
  pendingFrame = requestAnimationFrame(() => {
    pendingFrame = undefined
    if (state.tab === 'System') paintLogs(false)
  })
}

function refreshLogs(): void {
  paintLogs(true)
}

function paintLogs(reset: boolean): void {
  const output = el('log-console')
  const rows = el('log-rows')
  const placeholder = el('log-empty')
  if (!output || !rows || !placeholder) return
  const { lines, counts, nextIndex } = logBuffer
  const firstIndex = nextIndex - lines.length
  if (reset) {
    rows.replaceChildren()
    nextToRender = firstIndex
  }
  for (const { value } of filters) {
    const count = el('log-count-' + value)
    if (count) count.textContent = String(counts[value])
  }

  // The oldest visible line need not be the oldest line in the buffer.
  while (rows.firstElementChild && Number(rows.firstElementChild.getAttribute('data-index')) < firstIndex) {
    rows.firstElementChild.remove()
  }
  const search = logSearch(state.logSearch)
  const highlights = search && new RegExp(search, 'giu')
  const fragment = document.createDocumentFragment()
  for (let i = Math.max(0, nextToRender - firstIndex); i < lines.length; i++) {
    const line = lines[i]
    if (matchesLog(line, state.logFilter, search)) fragment.append(createLogRowElement(line, highlights))
  }
  nextToRender = nextIndex
  rows.append(fragment)
  el('log-section')?.classList.toggle('no-logs', !lines.length)
  const empty = !rows.childElementCount
  placeholder.hidden = !empty
  if (empty) {
    const message = lines.length ? 'No lines match.' : 'No logs yet. Start the game or prepare shaders.'
    if (placeholder.textContent !== message) placeholder.textContent = message
  }
  const copy = el<HTMLButtonElement>('copy-logs-btn')
  if (copy) copy.disabled = empty
  const clear = el<HTMLButtonElement>('clear-logs-btn')
  if (clear) clear.disabled = !lines.length
  if (state.autoScroll) output.scrollTop = output.scrollHeight
  updateJumpButton(output)
}

function atBottom(output: HTMLElement): boolean {
  return output.scrollHeight - output.scrollTop - output.clientHeight <= 2
}

function updateJumpButton(output: HTMLElement): void {
  const jump = el('jump-latest')
  if (jump) jump.hidden = state.autoScroll || atBottom(output)
}

function setAutoScroll(enabled: boolean): void {
  state.autoScroll = enabled
  const toggle = el<HTMLInputElement>('autoscroll-logs')
  if (toggle) toggle.checked = enabled
  const output = el('log-console')
  if (!output) return
  if (enabled) output.scrollTop = output.scrollHeight
  updateJumpButton(output)
}

function mountLogs(): void {
  refreshLogs()
  const input = el<HTMLInputElement>('log-search')
  input?.addEventListener('input', () => {
    state.logSearch = input.value
    refreshLogs()
  })
  const output = el('log-console')
  if (output && !state.autoScroll) output.scrollTop = scrollPosition
  output?.addEventListener('scroll', () => {
    scrollPosition = output.scrollTop
    const follow = atBottom(output)
    if (follow !== state.autoScroll) setAutoScroll(follow)
  })
}

function showDiagnosticsToast(): void {
  el('diagnostics-toast')?.remove()
  const toast = document.createElement('div')
  toast.id = 'diagnostics-toast'
  toast.setAttribute('role', 'status')
  document.body.append(toast)
  toast.textContent = 'Diagnostics copied with personal paths removed'
  window.setTimeout(() => toast.remove(), 3200)
}

let diagnosticsError: typeof state.notice

async function runLogAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  switch (name) {
    case 'copy-diagnostics':
      el('diagnostics-toast')?.remove()
      if (diagnosticsError && state.notice === diagnosticsError) setNotice()
      diagnosticsError = undefined
      try {
        await copyDiagnostics(state.config)
        showDiagnosticsToast()
      } catch (error) {
        setNotice(error, true)
        diagnosticsError = state.notice
        el('notice')?.scrollIntoView({ block: 'nearest' })
      }
      break
    case 'jump-latest':
      setAutoScroll(true)
      el('log-console')?.focus()
      break
    case 'copy-logs': {
      const search = logSearch(state.logSearch)
      const visible = logBuffer.lines.filter(line => matchesLog(line, state.logFilter, search))
      if (!visible.length) break
      await navigator.clipboard.writeText(visible.map(formatPlainLog).join(''))
      if (triggerBtn) flashCopied(triggerBtn, 1400)
      break
    }
    case 'clear-logs':
      logBuffer = new LogBuffer()
      refreshLogs()
      break
  }
}

export {
  appendLogs,
  mountLogs,
  refreshLogs,
  refineFailureNotice,
  renderLogs,
  runLogAction,
  setAutoScroll,
  showProcessResult,
}
