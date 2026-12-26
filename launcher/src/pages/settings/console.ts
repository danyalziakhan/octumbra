import { icons, launchFields } from '../../controls'
import { activeConsoleProfile, canUndoConsole } from '../../console-profile'
import {
  getFieldDimState, int8Loaded, isBusyProcess, isNvidiaGpu, renderSegmentedHtml, runtimeInstallStatus,
  selectedFrameGenProvider, selectedRuntimes, settingValue,
} from '../../render'
import { state } from '../../state'
import { esc } from '../../ui'

export const consoleField = launchFields.find(field => field.key === 'console')!

export function renderConsoleProfileControl(): string {
  const current = activeConsoleProfile()
  const options = consoleField.choices!.map(([value, label]) => ({ value, label }))
  const control = renderSegmentedHtml('option', 'console', current, options, state.hardwarePending || !state.settingsLoaded)
  const undo = canUndoConsole()
  return `<div class="console-choice">${control}
    ${undo ? `<button type="button" class="link-btn" data-action="undo-console">Undo</button>` : ''}
  </div>`
}

export function renderDlssRuntimeCallouts(): string {
  if (!state.runtimesChecked) return ''
  const dlssAvailable = !getFieldDimState('ray_reconstruction').disabled
  const fg = settingValue('frame_generation')
  const fgActive = fg !== 'default' && fg !== 'off'
  const wantsXess = settingValue('upscaler') === 'xess' || (fgActive && settingValue('frame_generator') === 'xess')
  const features = [
    { enabled: isNvidiaGpu() && ['default', 'dlss'].includes(settingValue('upscaler')), id: 'dlss', label: 'DLSS' },
    { enabled: isNvidiaGpu() && settingValue('neural_rendering') === 'on',
      id: state.hardware?.arch === 'blackwell' ? 'dlss-nr' : 'dlss-nr-compat', label: 'Neural Rendering' },
    { enabled: selectedRuntimes().recommended.some(pkg => pkg.id === 'dlss-latewarp'),
      id: 'dlss-latewarp', label: 'Reflex 2 Frame Warp' },
    { enabled: wantsXess, id: 'xess', label: 'Intel XeSS 3.0.2' },
    { enabled: dlssAvailable && settingValue('ray_reconstruction') === 'on', id: 'dlss-rr', label: 'DLSS Ray Reconstruction' },
    // The frame generator row already offers a single install for its entire stack.
    { enabled: dlssAvailable && int8Loaded() && selectedFrameGenProvider() !== 'int8',
      id: 'dlss-int8', label: 'DLSS INT8 Accelerator' },
  ]
  const unavailable = !state.config.paths.larpExe
  const disabled = unavailable || state.runtimeBusy || !!state.runtimeAuto?.active || isBusyProcess()
  return features
    .filter(({ enabled, id }) => enabled && state.packages.some(pkg => pkg.id === id && pkg.status === 'Missing'))
    .map(({ id, label }) => {
      const status = runtimeInstallStatus(id, label)
      if (status === '') return ''
      const action = status ? '' : `
        <div class="callout-actions">
          <button type="button" class="btn sm primary" data-runtime="${esc(id)}" data-unavailable="${unavailable}"${disabled ? ' disabled' : ''}>
            ${icons.download}<span>Install ${esc(label)}</span>
          </button>
        </div>`
      return `
        <div class="callout" role="note">
          <div class="callout-body">
            <span class="callout-icon">${icons.info}</span>
            <p class="callout-text">${status ?? esc(`Install ${label} to use this option.`)}</p>
          </div>
          ${action}
        </div>`
    })
    .join('')
}
