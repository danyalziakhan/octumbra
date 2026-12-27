import { gameFileWarning, graphicsSummary } from './pages/play'
import { icons } from './controls'
import { firstRunPlayHint, firstRunReady } from './pages/first-run'
import { updateShaderDrawer } from './pages/play'
import { playWhenDone, shadersReady } from './preparation'
import { el, formatDuration } from './render'
import { state } from './state'
import { esc } from './ui'

function actionbar(): string {
  return `<footer class="actionbar">
    <button type="button" class="foot-status" id="foot-status" data-action="rail-status" title="Show details" hidden>
      <strong id="rail-status-text"></strong>
      <span id="rail-status-detail"></span>
    </button>
    <div class="shader-progress" id="shader-progress" hidden>
      <div><span id="shader-pct" class="shader-pct">…</span><span id="shader-eta"></span></div>
      <div class="progress-track indeterminate" id="shader-track" role="progressbar" aria-label="Shader preparation progress">
        <div class="progress-fill" id="shader-fill"></div>
      </div>
    </div>
    <label id="play-after-label" hidden>
      <input type="checkbox" id="play-after">Play when done
    </label>
    <div class="key-hints" id="key-hints"></div>
    <div class="launch-group">
      <button type="button" class="btn btn-launch" id="prepare-shaders" data-process="shaders" disabled></button>
      <button type="button" class="btn primary btn-launch" id="topbar-launch" data-action="topbar-launch" disabled>
        ${icons.play}<span>Play</span>
      </button>
    </div>
  </footer>`
}

const CHECK_VARIABLES = 'Check Extra variables'

/** What the launcher is doing, then the setup a Play click would use. */
function statusText(): [string, string] {
  const activity = activityText()
  if (activity) return [activity, '']
  if (!firstRunReady()) return [firstRunPlayHint(), '']
  const warning = gameFileWarning()
  if (warning) return [warning, 'See System']
  if (state.extraVariables?.error) return [CHECK_VARIABLES, '']
  return ['Ready to play', graphicsSummary()]
}

function activityText(): string {
  if (state.stopping) return 'Stopping…'
  if (state.process?.active) {
    if (state.process.kind === 'profile') return 'NV Profile…'
    if (state.process.kind === 'shaders') return 'Preparing shaders'
    const start = state.telemetry.startedAt
    return `Running · ${start ? formatDuration(Date.now() - start) : '00:00'}`
  }
  if (state.runtimeAuto?.canceling) return 'Canceling…'
  if (state.runtimeBusy || state.runtimeAuto?.active) {
    const progress = state.runtimeProgress
    if (!progress) return 'Installing runtimes…'
    const pkg = state.packages.find(item => item.id === progress.id)
    const label = state.starting && state.runtimeAuto?.active
      ? 'Installing… then starting'
      : `Installing ${pkg ? pkg.title : progress.id}…`
    return progress.total && progress.total > 0
      ? label + ' · ' + Math.min(100, Math.round(progress.bytes * 100 / progress.total)) + '%'
      : label
  }
  return state.starting ? 'Starting…' : ''
}

function updateTopbarLiveChip(): void {
  const status = el('foot-status')
  if (!status) return
  const [title, detail] = statusText()
  status.hidden = false
  status.title = detail || title
  status.classList.toggle('is-error', title === CHECK_VARIABLES)
  el('rail-status-text')!.textContent = title
  el('rail-status-detail')!.textContent = detail.replace(/\d+×\d+/g, size => '⁦' + size + '⁩')
}

function updateActionbar(): void {
  const main = el<HTMLButtonElement>('topbar-launch')
  if (!main) return
  const active = !!state.process?.active
  const playing = active && state.process?.kind === 'play'
  const preparing = active && state.process?.kind === 'shaders'
  // The Play handler joins an automatic download. Manual installs own the files exclusively.
  const joining = state.starting && !!state.runtimeAuto?.active && !state.runtimeAuto.canceling
  const blocked = state.stopping || (!joining && (state.starting || state.runtimeBusy)) || !!state.setupBusy || !!state.benchmarkActive
  const label = active
    ? state.stopping ? (playing ? 'Stopping…' : 'Canceling…') : playing ? 'Stop game' : 'Cancel'
    : joining ? 'Play now' : state.starting ? 'Starting…' : 'Play'
  main.innerHTML = `${active ? icons.stop : icons.play}<span>${esc(label)}</span>`
  main.classList.toggle('is-running', active)
  main.disabled = !!state.stopping || (active ? !!state.starting : !!blocked || !firstRunReady() || !!state.extraVariables?.error)
  main.title = !active && !firstRunReady() ? firstRunPlayHint() : ''

  const prepare = el<HTMLButtonElement>('prepare-shaders')!
  const ready = shadersReady()
  const text = ready ? 'Shaders ready' : 'Prepare shaders'
  prepare.hidden = active
  // The click handler and the shared rule for process buttons decide the rest.
  prepare.dataset.done = String(ready)
  if (prepare.textContent !== text) prepare.innerHTML = `${ready ? icons.check : icons.shaders}<span>${esc(text)}</span>`
  el('shader-progress')!.hidden = !preparing
  el('play-after-label')!.hidden = !preparing
  const after = el<HTMLInputElement>('play-after')!
  after.checked = playWhenDone()
  after.disabled = !firstRunReady() || state.stopping
  updateTopbarLiveChip()
  if (preparing) updateShaderDrawer()
}

export { actionbar, updateActionbar, updateTopbarLiveChip }
