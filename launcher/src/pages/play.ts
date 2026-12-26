import { defaultUpscalerMode, outputSize } from '../controls'
import { updateFrameMetrics } from '../frameMetrics'
import { activeConsoleProfile, engineOverrides } from '../console-profile'
import {
  displayChoice,
  el,
  formatDuration,
  formatChoiceLabel,
  isNvidiaGpu,
  settingValue,
} from '../render'
import { progressText, ShaderStats } from '../shaderStats'
import { state } from '../state'
import { type LogLine, type ProcessKind } from '../types'
import { type Page, views } from '../views'
import { consoleField } from './settings/console'
import { renderFirstRunSetup, updateFirstRunActions } from './first-run'

function resetLiveMetrics(kind: ProcessKind): void {
  state.telemetry = { startedAt: Date.now(), fps: null, frameMs: null }
  if (kind === 'play') state.shaderResult = undefined
  if (kind === 'shaders') {
    state.shaderStats = new ShaderStats()
    state.shaderResult = undefined
  }
}

function ingestLogMetrics(line: LogLine): void {
  const text = line.text
  if (state.process?.active && state.process.kind === 'play') {
    updateFrameMetrics(state.telemetry, text)
  }
  if (state.process?.active && state.process.kind === 'shaders' && state.shaderStats.ingest(text)) updateShaderDrawer()
}

function updateShaderDrawer(): void {
  const result = el('shader-result')
  const summary = el('shader-result-text')
  if (result && summary) {
    result.hidden = !state.shaderResult || !!state.process?.active || (state.firstRunPending && state.shaderResult.interrupted)
    if (state.shaderResult) summary.textContent = state.shaderStats.summary(state.shaderResult.interrupted)
  }
  const drawer = el('shader-drawer')
  const show = !!state.process?.active && state.process.kind === 'shaders'
  if (drawer) drawer.hidden = !show
  const limitEl = el('shader-compile-limit')
  if (limitEl) {
    const limit = show ? state.shaderStats.compileLimit : null
    const notice = !limit ? '' : limit.reason === 'commit'
      ? `Windows is near its commit limit. Worker limit reduced to ${limit.workers}.`
      : `Available RAM is low. Worker limit reduced to ${limit.workers}.`
    limitEl.hidden = !notice
    if (limitEl.textContent !== notice) limitEl.textContent = notice
  }
  if (!show || !state.process) return

  const msgEl = el('shader-msg')
  const pctEl = el('shader-pct')
  const track = el('shader-track')
  const fill = el('shader-fill')
  const cTrans = el('shader-c-translated')
  const cCached = el('shader-c-cached')
  const cPipes = el('shader-c-pipelines')
  const cElapsed = el('shader-c-elapsed')

  const label = el('shader-counter-label')
  if (label) label.textContent = state.shaderStats.label
  const done = state.process.done ?? state.shaderStats.done
  const total = state.process.total ?? state.shaderStats.total
  const hasDeterminate = done != null && total != null && total > 0
  const pct = hasDeterminate ? Math.min(100, Math.round((Math.min(done, total) / total) * 100)) : null

  if (msgEl) {
    if (hasDeterminate) {
      msgEl.textContent = state.shaderStats.compatibility ? 'Translating shaders in compatibility mode'
        : done >= total ? 'Finishing…' : 'Preparing shaders'
    } else if (!state.process.message || /^preparing shaders$/i.test(state.process.message.trim()) || /^starting/i.test(state.process.message.trim())) {
      msgEl.textContent = state.firstRunPending ? 'Scanning game shader archives…' : 'Scanning game shader archives (1 to 2 min on first pass)…'
    } else {
      msgEl.textContent = progressText(state.process.message)
    }
  }

  if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
  const eta = el('shader-eta')
  if (eta) {
    const elapsed = state.telemetry.startedAt ? Date.now() - state.telemetry.startedAt : 0
    eta.textContent = hasDeterminate && done > 0 && done < total && elapsed > 0
      ? `About ${formatDuration(Math.ceil(elapsed * (total - done) / done / 1000) * 1000)} left`
      : hasDeterminate && done >= total ? 'Finishing…' : 'Estimating…'
  }
  if (track && fill) {
    if (pct == null) track.removeAttribute('aria-valuenow')
    else track.setAttribute('aria-valuenow', String(pct))
    track.classList.toggle('indeterminate', !hasDeterminate)
    fill.style.width = pct != null ? `${pct}%` : '34%'
  }

  if (cTrans) {
    cTrans.textContent =
      done != null && total != null ? `${done.toLocaleString('en')} / ${total.toLocaleString('en')}` : done != null ? done.toLocaleString('en') : '—'
  }
  if (cCached) cCached.textContent = state.shaderStats.cached != null ? state.shaderStats.cached.toLocaleString('en') : '—'
  if (cPipes) cPipes.textContent = state.shaderStats.pipelines != null ? state.shaderStats.pipelines.toLocaleString('en') : '—'
  if (cElapsed) {
    cElapsed.textContent = state.telemetry.startedAt ? formatDuration(Date.now() - state.telemetry.startedAt) : '00:00'
  }
}

export function gameFileWarning(): string {
  return state.setupChecks.some(check => check.id === 'gamefiles' && check.status === 'bad')
    ? ['Game files', 'Fix needed'].join(' · ')
    : ''
}

export function graphicsSummary(): string {
  const profile = activeConsoleProfile()
  const up = settingValue('upscaler')
  const provider = up === 'default' ? (isNvidiaGpu() ? 'dlss' : 'fsr') : up
  const mode = displayChoice('upscaler_mode')
  return [
    engineOverrides().length ? 'Custom' : consoleField.choices!.find(([id]) => id === profile)![1],
    provider === 'off' ? 'TAAU' :
      formatChoiceLabel(provider) + ' ' + formatChoiceLabel(mode === 'default' ? defaultUpscalerMode(state.config.launch.console) : mode),
    formatChoiceLabel(outputSize(state.config.launch.console, state.config.launch.resolution, state.hardware, state.config.launch.ultrawide)),
  ].join(', ')
}

function updateQuickGraphics(): void {
  if (state.tab === 'Settings') views.drawSettingsTabContent()
  views.updateChrome()
}

export function launchNotices(): string {
  return `
      <section id="crash-card" tabindex="-1" aria-labelledby="crash-title" hidden></section>
      <div class="callout" id="shader-result" hidden>
        <p class="callout-text" id="shader-result-text" role="status"></p>
        <button type="button" class="btn sm ghost" data-action="dismiss-shader-result">Dismiss</button>
      </div>
      <div class="shader-drawer" id="shader-drawer" aria-label="Shader preparation" hidden>
        <div class="shader-drawer-top">
          <div class="shader-drawer-title">
            <span class="shader-drawer-msg" id="shader-msg">Starting…</span>
          </div>
        </div>
        <p class="callout-text" id="shader-compile-limit" role="status" hidden></p>
        <dl class="shader-counters">
          <div class="shader-counter"><dt id="shader-counter-label">Processed</dt><dd id="shader-c-translated">—</dd></div>
          <div class="shader-counter"><dt>Cached</dt><dd id="shader-c-cached">—</dd></div>
          <div class="shader-counter"><dt>Pipelines</dt><dd id="shader-c-pipelines">—</dd></div>
          <div class="shader-counter"><dt>Elapsed</dt><dd id="shader-c-elapsed">00:00</dd></div>
        </dl>
      </div>

      `
}

const playPage: Page = {
  render: renderFirstRunSetup, restoreFocus: true, update: updateFirstRunActions,
}

export {
  ingestLogMetrics,
  playPage,
  resetLiveMetrics,
  updateQuickGraphics,
  updateShaderDrawer,
}
