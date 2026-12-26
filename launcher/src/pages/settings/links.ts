import { icons } from '../../controls'
import { esc } from '../../ui'
import { settingCopy } from './copy'

export function renderSubviewLink(key: 'keybinds' | 'buttons'): string {
  return `<div class="setting-row" data-row-key="${key}">
    <div class="setting-info"><span class="setting-label">${esc(settingCopy[key].label)}</span></div>
    <div class="setting-control-cell">
      <button class="sub-link" data-settings-tab="${key}" aria-label="${esc(settingCopy[key].label)}">
        <span id="summary-${key}"></span>${icons.chevron}
      </button>
    </div></div>`
}
