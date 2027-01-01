import { invoke } from '@tauri-apps/api/core'
import {
  benchmarkHistory, deleteBenchmarkRun, openBenchmarkRun, saveBenchmarkReport, startBenchmark, stopBenchmark,
  type BenchmarkOverview, type BenchmarkRun, type BenchmarkVariant,
} from '../api/benchmark'
import { confirmAction } from '../confirm'
import { icons } from '../controls'
import { flushPendingWrites } from '../flush'
import { el, formatChoiceLabel, isBusyProcess, resolutionOptions } from '../render'
import { shadersReady } from '../preparation'
import { state } from '../state'
import { esc } from '../ui'
import { type Page, views } from '../views'
import virageIcon from '../assets/virage-icon.png'
import { renderReport, type Measured } from './benchmark/report'
import './benchmark.css'

const TRACKS = [
  'virage-reference', 'atlantic', 'atlantic-day-night', 'abismo-key-road', 'vice-city-downtown-1',
  'atlantic-coast', 'port-gellhorn-road', 'jason-house', 'fast-drive', 'emerald-spring',
]
const MAX_SELECTION = 3
const MAX_VARIANTS = 3

type VariantKey = keyof BenchmarkVariant
// A variant's choices, with the settings key each one changes.
const FIELDS: { key: VariantKey; setting: string; label: string }[] = [
  { key: 'resolution', setting: 'resolution', label: 'Resolution' },
  { key: 'profile', setting: 'profile', label: 'Console profile' },
  { key: 'upscaler', setting: 'upscaler', label: 'Upscaler' },
  { key: 'upscalerMode', setting: 'upscaler_mode', label: 'Upscaler mode' },
  { key: 'textureDetail', setting: 'texture_detail', label: 'Texture detail' },
]
// What a run's details and its report show, in order.
const SAVED: [string, string][] = [
  ['resolution', 'Resolution'],
  ['profile', 'Console profile'],
  ['upscaler', 'Upscaler'],
  ['upscaler_mode', 'Upscaler mode'],
  ['texture_detail', 'Texture detail'],
  ['frame_rate', 'Frame-rate cap'],
  ['vsync', 'VSync'],
  ['frame_pacing', 'Smooth frame pacing'],
  ['reflex', 'NVIDIA Reflex'],
  ['dlss_preset', 'DLSS SR preset'],
  ['ray_reconstruction', 'Ray Reconstruction'],
  ['rr_preset', 'DLSS RR preset'],
  ['hdr', 'HDR'],
]
const STATUS: Record<string, string> = {
  running: 'Running',
  complete: 'Complete',
  failed: 'Failed',
  contaminated: 'Disturbed',
  cancelled: 'Stopped',
  interrupted: 'Interrupted',
}

const page = {
  track: 'virage-reference',
  repeats: 1,
  warmup: true,
  uncapped: true,
  variants: [] as BenchmarkVariant[],
  open: undefined as number | undefined, // -1 is the current settings
  historyCacheDir: '',
  history: { active: false, cacheReady: false, virageInstalled: false, downloading: false, virageVersion: null, runs: [] } as BenchmarkOverview,
  pending: false,
  stopping: false,
  error: '',
  selected: [] as string[],
  showWarmup: false,
  detail: '',
  report: undefined as { blob: Blob; canvas: HTMLCanvasElement } | undefined,
  exporting: false,
  reportError: '',
}
let timer: number | undefined

function redraw(): void {
  if (state.benchmarkActive !== active()) {
    state.benchmarkActive = active()
    views.updateChrome()
  }
  if (state.tab !== 'Benchmark') return
  const scroll = el('bench-history')?.scrollTop
  views.renderPane()
  const history = el('bench-history')
  if (history && scroll) history.scrollTop = scroll
}

async function refresh(): Promise<void> {
  try {
    const { cacheDir } = state.config.paths
    if (page.historyCacheDir !== cacheDir) {
      page.historyCacheDir = cacheDir
      page.history.cacheReady = false
    }
    const history = await benchmarkHistory(cacheDir)
    if (cacheDir !== state.config.paths.cacheDir) return
    page.history = history
    if (!active()) page.stopping = false
  } catch (reason) {
    page.error = String(reason)
  }
  redraw()
}

function active(): boolean {
  return page.pending || page.history.active
}

// VIrage must measure the game, not the shader and pipeline compilation that
// an unprepared cache triggers during the flight.
const SHADERS_FIRST = 'Prepare shaders before benchmarking: otherwise VIrage measures shader compilation, not the game.'

function blocked(): string {
  if (!state.config.paths.gameDir || !state.config.paths.larpExe || !state.config.paths.dataDir) {
    return 'Choose the game, Octumbra and data folders in Settings first.'
  }
  if (state.process?.active && state.process.kind === 'shaders') return 'Wait for shader preparation to finish.'
  if (isBusyProcess()) return 'Close the game before starting VIrage.'
  const cached = page.history.cacheReady && page.historyCacheDir === state.config.paths.cacheDir
  if (!shadersReady() && !cached) return SHADERS_FIRST
  return ''
}

function number(value: number): string {
  return value.toLocaleString('en', { maximumFractionDigits: 2 })
}

function date(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString('en', { dateStyle: 'short', timeStyle: 'short' })
}

const TRACK_NAMES: Record<string, string> = {
  'virage-reference': 'VIrage Reference',
  'abismo-key-road': 'Island Road',
  'vice-city-downtown-1': 'Downtown',
  'port-gellhorn-road': 'Port Road',
  'jason-house': 'House',
}

function trackName(track: string): string {
  return TRACK_NAMES[track]
    ?? track.split('-').map(word => word.charAt(0).toUpperCase() + word.slice(1)).join(' ')
}

function displayValue(key: string, value: string): string {
  if (key === 'rr_preset' && value === 'default') return 'NVIDIA default'
  if (key === 'profile') return { 'series-s': 'Series S', 'series-x': 'Series X' }[value] ?? value
  if (key === 'frame_rate' && value === 'unlimited') return 'Unlimited'
  return formatChoiceLabel(value)
}

function choices(field: VariantKey): string[] {
  switch (field) {
    case 'profile': return ['series-s', 'series-x']
    case 'upscaler': return ['off', 'dlss', 'fsr', 'xess']
    default: return state.definitions.get(FIELDS.find(f => f.key === field)!.setting)?.choices ?? []
  }
}

/** The current settings a variant starts from. */
function baseline(setting: string): string {
  if (setting === 'profile') return state.config.launch.console
  if (setting === 'resolution') return state.config.launch.resolution
  return state.values[setting] ?? 'default'
}

/** What a configuration runs with: a variant's "current" choices read as the current settings. */
function summary(variant?: BenchmarkVariant): string {
  const value = (field: (typeof FIELDS)[number]) =>
    variant && variant[field.key] !== 'current' ? variant[field.key] : baseline(field.setting)
  const upscaler = value(FIELDS[2])
  return FIELDS
    .filter(field => field.key !== 'upscalerMode' || upscaler !== 'off')
    .map(field => displayValue(field.setting, value(field)))
    .join(' · ')
}

function variantName(index: number): string {
  return index === 0 ? 'Current settings' : `Variant ${index}`
}

function comparable(run: BenchmarkRun): run is Measured {
  return run.status === 'complete' && !run.warmup && !!run.trackHash && run.summary !== null
}

/** VIrage 0.7 counted presented frames and 1.x counts rendered ones, so versions are not mixed. */
function sameTest(a: BenchmarkRun, b: BenchmarkRun): boolean {
  return a.trackHash === b.trackHash && a.virage === b.virage
}

function selectedRuns(): BenchmarkRun[] {
  return page.selected.flatMap(id => page.history.runs.find(run => run.id === id) ?? [])
}

function selectable(run: BenchmarkRun): boolean {
  const first = selectedRuns()[0]
  return page.selected.includes(run.id) ||
    (comparable(run) && page.selected.length < MAX_SELECTION && (!first || sameTest(first, run)))
}

function unavailableReason(run: BenchmarkRun): string {
  if (!comparable(run)) return 'Only finished runs can be compared.'
  if (page.selected.length >= MAX_SELECTION) return 'Select at most 3 runs.'
  return 'This run used another track or VIrage version.'
}

/** A report uses one to three finished runs of the same track. */
function reportRuns(): Measured[] | undefined {
  const chosen = selectedRuns()
  const runs = chosen.filter(comparable)
  const first = runs[0]
  return first && runs.length >= 1 && runs.length === chosen.length && runs.every(run => sameTest(first, run))
    ? runs
    : undefined
}

function mean(values: number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / values.length
}

function chevron(open: boolean): string {
  return `<span class="bench-chevron${open ? ' open' : ''}" aria-hidden="true">${icons.chevron}</span>`
}

function select(field: (typeof FIELDS)[number], variant: BenchmarkVariant, index: number, disabled: boolean): string {
  const id = `bench-${index}-${field.key}`
  const option = (value: string, label: string) =>
    `<option value="${esc(value)}"${variant[field.key] === value ? ' selected' : ''}>${esc(label)}</option>`
  const options = field.key === 'resolution'
    ? resolutionOptions(variant.resolution)
    : choices(field.key).map(value => option(value, displayValue(field.setting, value))).join('')
  return `<div class="setting-row">
    <label class="setting-label" for="${id}">${esc(field.label)}</label>
    <div class="select-wrap">
      <select id="${id}" class="select-native" data-bench-field="${field.key}" data-bench-index="${index}"${disabled ? ' disabled' : ''}>
        ${option('current', 'Current')}${options}
      </select>
      <span class="select-chevron">${icons.chevron}</span>
    </div>
  </div>`
}

function switchRow(key: string, label: string, checked: boolean, disabled: boolean): string {
  return `<div class="setting-row">
    <span class="setting-label">${esc(label)}</span>
    <span class="switch">
      <input type="checkbox" role="switch" id="bench-switch-${key}" data-bench-switch="${key}" aria-label="${esc(label)}"${checked ? ' checked' : ''}${disabled ? ' disabled' : ''}>
      <span class="switch-track" aria-hidden="true"></span>
    </span>
  </div>`
}

function renderOptions(disabled: boolean): string {
  const repeats = [1, 3, 5].map(value => `<button type="button" class="seg-btn" role="radio" id="bench-repeats-${value}" data-bench-repeats="${value}"
    aria-checked="${page.repeats === value}"${disabled ? ' disabled' : ''}>${value}</button>`).join('')
  return `<section class="card">
    <div class="card-head"><h2 class="card-title">Run options</h2></div>
    <div class="bench-body">
      <div class="setting-row">
        <label class="setting-label" for="bench-track">Track</label>
        <div class="select-wrap">
          <select id="bench-track" class="select-native" data-bench-track${disabled ? ' disabled' : ''}>
            ${TRACKS.map(track => `<option value="${track}"${page.track === track ? ' selected' : ''}>${esc(trackName(track))}</option>`).join('')}
          </select>
          <span class="select-chevron">${icons.chevron}</span>
        </div>
      </div>
      <div class="setting-row">
        <span class="setting-label">Repeats</span>
        <div class="segmented" role="radiogroup" aria-label="Repeats">${repeats}</div>
      </div>
      ${switchRow('warmup', 'Warm-up run', page.warmup, disabled)}
      ${switchRow('uncapped', 'Uncapped frame rate', page.uncapped, disabled)}
      <p class="setting-desc">Frame generation is always off: VIrage measures rendered frames only.</p>
    </div>
  </section>`
}

function renderVariants(disabled: boolean): string {
  const current = page.open === -1
  const needsProfileHint = page.variants.some(({ profile }) =>
    profile !== 'current' && profile !== baseline('profile') && !shadersReady(profile))
  const rows = page.variants.map((variant, index) => {
    const open = page.open === index
    return `<div class="bench-variant">
      <div class="bench-variant-head">
        <button type="button" class="bench-toggle" id="bench-open-${index}" data-bench-open="${index}" aria-expanded="${open}" aria-controls="bench-variant-${index}">
          ${chevron(open)}<span class="bench-variant-name">${esc(variantName(index + 1))}</span>
          <span class="bench-summary" title="${esc(summary(variant))}">${esc(summary(variant))}</span>
        </button>
        <button type="button" class="btn sm ghost" data-bench-remove="${index}"${disabled ? ' disabled' : ''}>Remove</button>
      </div>
      <div class="bench-variant-body" id="bench-variant-${index}"${open ? '' : ' hidden'}>
        ${FIELDS.filter(field => field.key !== 'upscalerMode' || variant.upscaler !== 'off')
          .map(field => select(field, variant, index, disabled)).join('')}
      </div>
    </div>`
  }).join('')
  return `<section class="card">
    <div class="card-head">
      <h2 class="card-title">Configurations</h2>
      <button type="button" class="btn sm" id="bench-add" data-bench-add${disabled || page.variants.length >= MAX_VARIANTS ? ' disabled' : ''}>Add variant</button>
    </div>
    <div class="bench-body bench-variants">
      <p class="setting-desc">Each variant runs after your current settings and changes only what it names.</p>
      ${needsProfileHint ? `<p class="setting-desc">A variant uses a different console profile. Prepare shaders for both profiles if needed.</p>` : ''}
      <div class="bench-variant">
        <div class="bench-variant-head">
          <button type="button" class="bench-toggle" id="bench-open-current" data-bench-open="-1" aria-expanded="${current}" aria-controls="bench-variant-current">
            ${chevron(current)}<span class="bench-variant-name">Current settings</span>
            <span class="bench-summary" title="${esc(summary())}">${esc(summary())}</span>
          </button>
        </div>
        <dl class="bench-variant-body bench-facts" id="bench-variant-current"${current ? '' : ' hidden'}>
          ${FIELDS.filter(field => field.key !== 'upscalerMode' || baseline('upscaler') !== 'off')
            .map(field => `<dt>${esc(field.label)}</dt><dd>${esc(displayValue(field.setting, baseline(field.setting)))}</dd>`).join('')}
        </dl>
      </div>
      ${rows}
    </div>
  </section>`
}

function renderLatest(): string {
  const batch = page.history.runs.find(run => !run.warmup)?.batch
  const latest = page.history.runs.filter(comparable).filter(run => run.batch === batch)
  const groups = [...new Set(latest.map(run => run.variant))].sort((a, b) => a - b)
  if (!groups.length) return ''
  const rows = groups.map(id => {
    const runs = latest.filter(run => run.variant === id)
    return `<tr><th scope="row">${esc(variantName(id))}</th><td>${runs.length}</td>
      <td>${number(mean(runs.map(run => run.summary.fps_mean)))}</td>
      <td>${number(mean(runs.map(run => run.summary.frametime_p95_ms)))}</td>
      <td>${number(mean(runs.map(run => run.summary.frametime_p99_ms)))}</td></tr>`
  }).join('')
  return `<section class="card">
    <div class="card-head"><h2 class="card-title">Latest series</h2></div>
    <div class="bench-table-wrap"><table class="bench-table">
      <thead><tr><th>Configuration</th><th>Runs</th><th>FPS</th><th>p95 (ms)</th><th>p99 (ms)</th></tr></thead>
      <tbody>${rows}</tbody>
    </table></div>
  </section>`
}

function renderDetail(run: BenchmarkRun): string {
  const passes = run.passes.length
    ? `<table class="bench-table">
        <thead><tr><th>Pass</th><th>FPS</th><th>p95 (ms)</th><th>p99 (ms)</th></tr></thead>
        <tbody>${run.passes.map(pass => `<tr><th scope="row">${esc(pass.name)}</th>
          <td>${pass.summary ? number(pass.summary.fps_mean) : '—'}</td>
          <td>${pass.summary ? number(pass.summary.frametime_p95_ms) : '—'}</td>
          <td>${pass.summary ? number(pass.summary.frametime_p99_ms) : '—'}</td></tr>`).join('')}</tbody>
      </table>`
    : ''
  return `<tr class="bench-detail" id="bench-run-${esc(run.id)}"><td colspan="7"><div class="bench-detail-body">
    <p>${esc(run.adapter ?? 'Unknown graphics card')} · Octumbra ${esc(run.octumbra)} · VIrage ${esc(run.virage)}</p>
    ${run.duration !== null ? `<p>Duration: ${esc(run.duration)} s</p>` : ''}
    ${run.message ? `<p class="bench-error">${esc(run.message)}</p>` : ''}
    <dl class="bench-facts">${SAVED.map(([key, label]) => `<dt>${esc(label)}</dt><dd>${run.settings[key] ? esc(displayValue(key, run.settings[key])) : '—'}</dd>`).join('')}</dl>
    ${passes}
    <div class="bench-actions">
      <button type="button" class="btn sm" data-bench-folder="${esc(run.id)}">Open folder</button>
      <button type="button" class="btn sm ghost" data-bench-delete="${esc(run.id)}"${active() ? ' disabled' : ''}>Delete</button>
    </div>
  </div></td></tr>`
}

function renderHistory(): string {
  const visible = page.history.runs.filter(run => page.showWarmup || !run.warmup)
  const ready = reportRuns()
  const rows = visible.map(run => {
    const checked = page.selected.includes(run.id)
    const can = selectable(run)
    const open = page.detail === run.id
    const name = date(run.started) + ' · ' + variantName(run.variant)
    return `<tr class="${checked ? 'picked' : ''}${can ? '' : ' locked'}">
      <td><button type="button" role="checkbox" class="bench-pick" id="bench-pick-${esc(run.id)}" data-bench-pick="${esc(run.id)}" aria-checked="${checked}"
        aria-label="${esc(name)}"${can ? '' : ` disabled title="${esc(unavailableReason(run))}"`}>${icons.check}</button></td>
      <td>${esc(date(run.started))}</td>
      <td>${esc(trackName(run.track))}</td>
      <td>${esc(variantName(run.variant))} · ${run.warmup ? 'Warm-up' : run.repeat}</td>
      <td>${esc(STATUS[run.status] ?? 'Interrupted')}</td>
      <td>${run.summary ? number(run.summary.fps_mean) : '—'}</td>
      <td><button type="button" class="bench-toggle bench-detail-toggle" id="bench-details-${esc(run.id)}" data-bench-detail="${esc(run.id)}" aria-expanded="${open}"
        aria-controls="bench-run-${esc(run.id)}">${chevron(open)}Details</button></td>
    </tr>${open ? renderDetail(run) : ''}`
  }).join('')
  const body = visible.length
    ? `<p class="setting-desc bench-hint">Select 1 to 3 finished runs of the same track.</p>
      <div class="bench-table-wrap bench-history" id="bench-history"><table class="bench-table">
        <thead><tr><th><span class="visually-hidden">Compare</span></th><th>Date</th><th>Track</th>
          <th>Configuration</th><th>Status</th><th>FPS</th><th>Details</th></tr></thead>
        <tbody>${rows}</tbody>
      </table></div>
      ${page.reportError && !page.report ? `<p class="bench-error" role="alert">${esc(page.reportError)}</p>` : ''}
      <div class="bench-report-actions">
        ${ready ? '' : `<span class="setting-desc" id="bench-report-hint">Select 1 to 3 finished runs of the same track.</span>`}
        <button type="button" class="btn primary sm" data-bench-report${page.exporting || !ready ? ' disabled' : ''}
          ${ready ? '' : ' aria-describedby="bench-report-hint"'}>Generate report</button>
      </div>`
    : `<p class="setting-desc bench-hint">No runs yet.</p>`
  return `<section class="card">
    <div class="card-head">
      <h2 class="card-title">Run history</h2>
      <label class="bench-inline">Show warm-up runs
        <span class="switch"><input type="checkbox" role="switch" id="bench-switch-showWarmup" data-bench-switch="showWarmup"${page.showWarmup ? ' checked' : ''}>
          <span class="switch-track" aria-hidden="true"></span></span>
      </label>
    </div>
    ${body}
  </section>`
}

/** Why the benchmark cannot start, beside the options, with the fix when there is one. */
function renderStatus(reason: string, busy: boolean): string {
  const blockedNote = reason && !busy
  if (!blockedNote && !page.error) return ''
  const shaders = blockedNote && reason === SHADERS_FIRST
  return `<section class="side-card bench-status"${shaders ? ' data-kind="shaders"' : ''}>
    ${shaders ? `<h2>${icons.shaders}Prepare shaders</h2>` : ''}
    ${blockedNote ? `<p role="status">${esc(reason)}</p>` : ''}
    ${page.error ? `<p class="bench-error" role="alert">${esc(page.error)}</p>` : ''}
    ${shaders ? `<button type="button" class="btn primary" data-process="shaders">${icons.shaders}Prepare shaders</button>` : ''}
  </section>`
}

function renderBenchmark(): string {
  const busy = active()
  const reason = busy ? '' : blocked()
  const downloading = page.history.downloading || (page.pending && !page.history.virageInstalled)
  const head = busy
    ? `<span class="setting-desc" role="status">${esc(page.stopping ? 'Stopping…' : downloading ? 'Downloading VIrage…' : 'Running…')}</span>
       <button type="button" class="btn" data-bench-stop${page.stopping ? ' disabled' : ''}>${icons.stop}Stop</button>`
    : `<button type="button" class="btn primary" data-bench-start${reason ? ' disabled' : ''}>${icons.play}Start benchmark</button>`
  const status = renderStatus(reason, busy)
  const options = renderOptions(busy) + renderVariants(busy)
  const version = page.history.virageVersion
  const brand = version ? `VIrage ${esc(version)}` : 'VIrage'
  return `<div class="runtimes-stack bench-page">
    <button type="button" class="btn sm ghost bench-back" data-tab="System">System</button>
    <div class="page-head bench-head">
      <button type="button" class="bench-brand" data-bench-link title="${brand} · GitHub · GPLv3+"><img src="${virageIcon}" alt="" width="52" height="52"></button>
      <div><h1 id="bench-title">Benchmark</h1><button type="button" class="bench-link" data-bench-link>${brand} · The VIrage Team · GPLv3+</button></div>
      <div class="bench-actions">${head}</div>
    </div>
    ${version && !busy && !page.history.virageInstalled ? `<p class="setting-desc">First run downloads VIrage (~11.6 MB) from GitHub.</p>` : ''}
    ${status ? `<div class="page-cols"><div class="page-main bench-main">${options}</div><div class="bench-aside">${status}</div></div>` : `<div class="bench-main">${options}</div>`}
    ${renderLatest()}
    ${renderHistory()}
  </div>`
}

async function start(): Promise<void> {
  if (active() || blocked()) return
  page.pending = true
  page.stopping = false
  page.error = ''
  redraw()
  try {
    await flushPendingWrites()
    if (page.stopping) return
    await startBenchmark(state.config, {
      track: page.track,
      repeats: page.repeats,
      warmup: page.warmup,
      uncapped: page.uncapped,
      variants: page.variants,
    })
  } catch (reason) {
    page.error = String(reason)
  } finally {
    page.pending = false
    await refresh()
  }
}

async function generate(): Promise<void> {
  const runs = reportRuns()
  if (!runs || page.exporting) return
  page.exporting = true
  page.reportError = ''
  redraw()
  try {
    page.report = await renderReport(runs, {
      title: 'Benchmark report',
      credit: 'Powered by VIrage',
      failure: 'Could not create the PNG report.',
      track: trackName(runs[0].track),
      metrics: ['Average FPS', 'FPS at p95', 'FPS at p99'],
      name: run => variantName(run.variant) + ' · ' + run.repeat,
      number,
      settings: run => SAVED.slice(0, 8).filter(([key]) => key in run.settings).map(([key, label]) =>
        `${label}: ${displayValue(key, run.settings[key] ?? 'default')}`),
    })
    showReport()
  } catch (reason) {
    page.reportError = String(reason)
  } finally {
    page.exporting = false
    redraw()
  }
}

/** The preview is a dialog over the whole window, with the report's own canvas (no blob: images under the CSP). */
function showReport(): void {
  const report = page.report
  if (!report) return
  document.getElementById('bench-report')?.remove()
  const dialog = document.createElement('dialog')
  dialog.id = 'bench-report'
  dialog.className = 'bench-report'
  dialog.setAttribute('aria-labelledby', 'bench-report-title')
  dialog.innerHTML = `<div class="card-head">
      <h2 class="card-title" id="bench-report-title">Benchmark report</h2>
      <button type="button" class="btn sm icon-only ghost" data-report="close" title="Close" aria-label="Close">${icons.close}</button>
    </div>
    <div class="bench-preview"></div>
    <div class="bench-report-foot">
      <span class="setting-desc" role="status" id="bench-report-status"></span>
      <button type="button" class="btn sm" data-report="copy">${icons.copy}Copy</button>
      <button type="button" class="btn sm primary" data-report="save">${icons.download}Save</button>
    </div>`
  dialog.querySelector('.bench-preview')!.replaceChildren(report.canvas)
  const status = (text: string, error = false) => {
    const node = dialog.querySelector<HTMLElement>('#bench-report-status')!
    node.textContent = text
    node.classList.toggle('bench-error', error)
  }
  dialog.addEventListener('click', async event => {
    const action = (event.target as HTMLElement).closest<HTMLElement>('[data-report]')?.dataset.report
    if (event.target === dialog || action === 'close') dialog.close()
    else if (action === 'copy') {
      try {
        await navigator.clipboard.write([new ClipboardItem({ 'image/png': report.blob })])
        status('Report copied.')
      } catch (reason) {
        status(String(reason), true)
      }
    } else if (action === 'save') {
      try {
        const saved = await saveBenchmarkReport(Array.from(new Uint8Array(await report.blob.arrayBuffer())))
        status(saved ? 'Report saved.' : '')
      } catch (reason) {
        status(String(reason), true)
      }
    }
  })
  dialog.addEventListener('close', () => {
    dialog.remove()
    page.report = undefined
  })
  document.body.appendChild(dialog)
  dialog.showModal()
}

async function manageRun(id: string, remove: boolean): Promise<void> {
  const run = page.history.runs.find(run => run.id === id)
  if (!run) return
  try {
    if (!remove) {
      await openBenchmarkRun(id)
      return
    }
    const description = `<p>${esc(date(run.started))} · ${esc(trackName(run.track))} · ${esc(variantName(run.variant))}</p>`
    if (active() || !await confirmAction('Delete this run and its files?', description, 'Delete')) return
    await deleteBenchmarkRun(id)
    page.selected = page.selected.filter(selected => selected !== id)
    if (page.detail === id) page.detail = ''
    await refresh()
  } catch (reason) {
    page.error = String(reason)
    redraw()
  }
}

function onClick(event: Event): void {
  const target = (event.target as HTMLElement).closest<HTMLButtonElement>('button')
  if (!target || target.disabled) return
  const data = target.dataset
  if ('benchStart' in data) void start()
  else if ('benchStop' in data) {
    page.stopping = true
    redraw()
    stopBenchmark().catch(reason => {
      page.stopping = false
      page.error = String(reason)
      redraw()
    })
  } else if ('benchLink' in data) {
    void invoke('open_link', { name: 'virage' })
  } else if (data.benchRepeats) {
    page.repeats = Number(data.benchRepeats)
    redraw()
  } else if (data.benchOpen !== undefined) {
    const index = Number(data.benchOpen)
    page.open = page.open === index ? undefined : index
    redraw()
  } else if ('benchAdd' in data) {
    page.variants.push({ resolution: 'current', profile: 'current', upscaler: 'current', upscalerMode: 'current', textureDetail: 'current' })
    page.open = page.variants.length - 1
    redraw()
  } else if (data.benchRemove !== undefined) {
    const index = Number(data.benchRemove)
    page.variants.splice(index, 1)
    if (page.open === index) page.open = undefined
    else if (page.open !== undefined && page.open > index) page.open--
    redraw()
  } else if (data.benchPick) {
    const id = data.benchPick
    if (page.selected.includes(id)) page.selected = page.selected.filter(run => run !== id)
    else if (page.selected.length < MAX_SELECTION) page.selected = [...page.selected, id]
    redraw()
  } else if (data.benchDetail) {
    page.detail = page.detail === data.benchDetail ? '' : data.benchDetail
    redraw()
  } else if (data.benchFolder) void manageRun(data.benchFolder, false)
  else if (data.benchDelete) void manageRun(data.benchDelete, true)
  else if ('benchReport' in data) void generate()
}

function onChange(event: Event): void {
  const target = event.target as HTMLInputElement | HTMLSelectElement
  const data = target.dataset
  if ('benchTrack' in data) page.track = target.value
  else if (data.benchField) {
    page.variants[Number(data.benchIndex)][data.benchField as VariantKey] = target.value
  } else if (data.benchSwitch) {
    const checked = (target as HTMLInputElement).checked
    if (data.benchSwitch === 'warmup') page.warmup = checked
    else if (data.benchSwitch === 'uncapped') page.uncapped = checked
    else if (data.benchSwitch === 'showWarmup') page.showWarmup = checked
  } else return
  event.stopPropagation()
  redraw()
}

export const benchmarkPage: Page = {
  render: renderBenchmark,
  restoreFocus: true,
  mounted() {
    const root = document.querySelector<HTMLElement>('.bench-page')
    root?.addEventListener('click', onClick)
    root?.addEventListener('change', onChange)
    if (timer === undefined || page.historyCacheDir !== state.config.paths.cacheDir) void refresh()
    if (timer === undefined) {
      timer = window.setInterval(() => {
        if (state.tab !== 'Benchmark' && !active()) {
          window.clearInterval(timer)
          timer = undefined
        } else if (active()) void refresh()
      }, 2000)
    }
  },
}
