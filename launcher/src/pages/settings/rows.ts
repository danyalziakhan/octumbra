import { engineOverrides } from '../../console-profile'
import { controllerGroups, gameTabPathKeys, hdrSliderFields, icons, padActionOf, remapFieldsOf } from '../../controls'
import { renderSubviewLink } from './links'
import { engineGroups, groups } from './sections'
import { settingValue, unlockerRelevant } from '../../render'
import { isNvidiaGpu, renderFieldByKey, renderLaunchFieldRow, renderPathSettingRow } from '../../render'
import { state } from '../../state'
import { esc, renderChoices } from '../../ui'
import { renderKeybindsTab } from '../keybinds'
import { renderRemapNote, renderRemapRow } from '../remap'
import { renderLauncherRows } from '../settings-launcher-rows'
import { consoleField, renderConsoleProfileControl } from './console'
import type { Section } from './sections'

function renderAppearanceSection(): string {
  const options = [{ value: 'dark', label: 'Dark' }, { value: 'light', label: 'Light' }]
  return `
    <div class="adv-section">
      <h3 class="adv-section-title">Appearance</h3>
      <div class="flat-rows">
        <div class="setting-row" data-row-key="theme">
          <div class="setting-info">
            <div class="setting-label-row">
              <span class="setting-label">Theme</span>
            </div>
          </div>
          <div class="setting-control-cell">
            ${renderChoices('option', 'theme', 'Theme', state.config.theme, options)}
          </div>
        </div>
      </div>
    </div>`
}

function fields(keys: string[], filtering = false): string {
  return `<div class="flat-rows">${keys.map(key => {
    if (key === 'rain_fix' && settingValue(key) === 'default') return ''
    if (!filtering) {
      if (hdrSliderFields.includes(key) && settingValue('hdr') !== 'on') return ''
      if (key === 'panel_scale' && ['default', 'off'].includes(settingValue('perf_overlay'))) return ''
      if (key === 'useMfgUnlocker' && !unlockerRelevant()) return ''
    }
    if (key.startsWith('pad:')) {
      const action = padActionOf(key)
      return action && state.definitions.has(remapFieldsOf(action.set ?? 'foot')[0]) ? renderRemapRow(key) : ''
    }
    switch (key) {
      case 'console': return renderLaunchFieldRow(consoleField, renderConsoleProfileControl())
      case 'buttons': return renderSubviewLink('buttons')
      case 'shaderReplace': return renderPathSettingRow('shaderReplace')
      case 'driverProfile': return isNvidiaGpu() ? `<div class="setting-row" data-row-key="driverProfile">
        <div class="setting-info">
          <div class="setting-label-row">
            <span class="setting-label">NVIDIA Driver Shader Profile</span>
          </div>
          <p class="setting-desc">Changes NVIDIA driver settings. May ask for administrator approval.</p>
        </div>
        <div class="setting-control-cell">
          <button type="button" class="btn sm" data-process="profile">${icons.spark}<span>Apply NV Profile</span></button>
        </div>
      </div>` : ''
      default: return renderFieldByKey(key)
    }
  }).join('')}</div>`
}

function group(label: string, contents: string): string {
  return `<div class="adv-section"><h3 class="adv-section-title">${esc(label)}</h3>${contents}</div>`
}

function renderEngineOverrides(): string {
  const count = engineOverrides().length
  return `<div class="engine-tweaks">
    <h2 class="engine-title">Engine tweaks</h2>
    ${count ? `<div class="engine-changes"><span>${esc(count)} changed</span>
      <button type="button" class="btn sm" data-action="reset-engine">Reset</button></div>` : ''}
    ${fields(['console'])}
    ${engineGroups.map(([label, keys]) => group(label, fields(keys))).join('')}
  </div>`
}

export function renderSection(section: Section, filtering: boolean): string {
  switch (section.id) {
    case 'controls':
      return renderKeybindsTab(false) + groups.controls!.slice(3).map(([label, keys]) => group(label, fields(keys, filtering))).join('')
    case 'keybinds':
      return renderKeybindsTab()
    case 'buttons':
      return controllerGroups.map(({ label, keys, note }, at) =>
        group(label, (at === 0 && !filtering ? renderRemapNote() : '') +
          (note && !filtering ? `<div class="remap-note"><p class="setting-desc">${esc(note)}</p></div>` : '') +
          fields(keys, filtering))).join('')
    case 'launcher':
      return renderAppearanceSection() +
        group('Behavior', fields(['autoMinimize', 'autoRuntimes']) + renderLauncherRows()) +
        group('Folders', gameTabPathKeys.map(renderPathSettingRow).join(''))
    case 'advanced':
      return groups.advanced!.map(([label, keys]) => group(label, fields(keys, filtering))).join('') + renderEngineOverrides()
    default:
      return groups[section.id]!.map(([label, keys]) => group(label, fields(keys, filtering))).join('')
  }
}
