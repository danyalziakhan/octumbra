import { prepareRow, rowShortcut, showRow, syncPicker } from './settings/selector'
import { parents, settingsSections } from './settings/sections'
import { settingCopy } from './settings/copy'
import { demandingPreset, suggestInt8 } from '../dlss-advice'
import { icons, launchFields, memorySliders, resolutionChoices, resolutionForAspect, settingsTabs } from '../controls'
import { chosenDisplay, gameDisplayOptions, refreshDisplays } from '../displays'
import { checkExtraVariables } from '../extra-variables'
import { setNotice, updateSyncPill } from '../feedback'
import { saveConfig, saveTitleSetting } from '../persistence'
import {
  el, focusPath, formatChoiceLabel, formatSliderReadout, launchChoiceLabel, memoryAmounts, memoryReadout, neuralRenderingWarning,
  replaceContent, runtimeNote, selectedFrameGenProvider, settingValue,
} from '../render'
import { state } from '../state'
import type { LaunchOptions, SettingsTab } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { watchPadLook } from './remap'
import { renderDlssRuntimeCallouts } from './settings/console'
import { renderSection } from './settings/rows'
import { filterRow, highlighted, searchTerms } from './settings/search'
import { changedSettings } from './settings/defaults'
import './settings/settings.css'

export { resetActiveSettingsTab, resetSetting } from './settings/defaults'

export { flushPendingWrites } from '../flush'

// Saved once the slider is released, not at every step on the way.
function moveMemorySlider(key: string, position: number): void {
  Object.assign(state.config.launch, { [key]: position ? memoryAmounts(key)[position - 1] : null })
  syncSliderInPlace(key)
}

function saveMemorySlider(key: string): void {
  const launchKey = key as keyof LaunchOptions
  setLaunchOptionValue(launchKey, state.config.launch[launchKey] as number | null)
}

function syncSliderInPlace(key: string): void {
  const slider = document.querySelector<HTMLInputElement>(`input[data-slider="${CSS.escape(key)}"]`)
  if (!slider) return
  // Keep pointer capture during input. On commit rebuild dependent controls and
  // filters, restoring the range by its stable ID through replaceContent.
  const memory = memorySliders.has(key)
  if (!memory) slider.onchange = refreshSettingsViewPreservingFocus
  const sl = memory ? memoryReadout(key, state.config.launch[key as keyof LaunchOptions] as number | null)
    : formatSliderReadout(key, settingValue(key))
  slider.value = String(sl.index)
  slider.setAttribute('aria-valuetext', sl.text)
  slider.style.setProperty('--fill', `${sl.pct}%`)
  slider.classList.toggle('is-default', sl.isDefault)
  const readout = el('slider-readout-' + key)
  if (readout) {
    readout.textContent = sl.text
    readout.classList.toggle('is-default', sl.isDefault)
  }
  syncSettingsCounts()
  const row = slider.closest<HTMLElement>('.setting-row.focused')
  if (row) showRow(row)
}

function refreshSettingsViewPreservingFocus(): void {
  if (state.tab === 'Play') {
    views.updateQuickGraphics()
    return
  }
  if (state.tab !== 'Settings') return
  drawSettingsTabContent()
}

// A manual multiplier/generator change selects its provider. Leave an explicit
// unlocker opt-out alone when the player changes unrelated settings. Off, FSR
// and XeSS need no provider and keep the choice for the next switch to DLSS.
function saveSegmentedSetting(key: string, value: string): void {
  saveTitleSetting(key, value)
  if (key !== 'frame_generation' && key !== 'frame_generator') return
  if (state.hardwarePending || !state.hardware || state.hardware.arch === 'unknown') return
  const provider = selectedFrameGenProvider()
  if (provider === 'none') return
  const unlock = provider === 'unlocker'
  if (state.config.launch.useMfgUnlocker === unlock) return
  state.config.launch.useMfgUnlocker = unlock
  void saveConfig().catch(() => undefined)
}

function setLaunchOptionValue(key: keyof LaunchOptions, value: string | boolean | number | null): void {
  const before = key === 'dlssInt8' || key === 'rrInt8' ? selectedFrameGenProvider() : undefined
  Object.assign(state.config.launch, { [key]: value })
  if (before) {
    const after = selectedFrameGenProvider()
    if (before !== after && after !== 'none') state.config.launch.useMfgUnlocker = after === 'unlocker'
  }
  if (key === 'gameDisplay') {
    state.config.launch.gameDisplayName = chosenDisplay()?.name ?? ''
    void refreshDisplays()
  }
  if (key === 'extraVariables') void checkExtraVariables()
  const field = launchFields.find(f => f.key === key)
  const label = key === 'resolution' ? 'Resolution' : (field?.label ?? key)
  const choice = field?.choices?.find(([id]) => id === String(value))
  const valStr = key === 'gameDisplay' ? gameDisplayOptions().find(([id]) => id === value)?.[1] ?? ''
    : choice ? launchChoiceLabel(choice[1])
    : key === 'extraVariables' ? (value ? 'Changed' : 'None')
    : typeof value === 'boolean' ? (value ? 'On' : 'Off')
    : field?.control === 'slider' ? memoryReadout(key, value as number | null).text
    : value == null ? String(field?.fallback ?? 'Default') : formatChoiceLabel(String(value))
  void saveConfig(`${label}: ${valStr}`).catch(() => undefined)
  refreshSettingsViewPreservingFocus()
}

function handleLaunchInput(target: HTMLInputElement | HTMLSelectElement, key: keyof LaunchOptions | 'aspectRatio'): void {
  if (!target.reportValidity()) return
  if (key === 'aspectRatio') {
    const size = resolutionForAspect(target.value, state.config.launch, resolutionChoices(state.definitions), state.hardware)
    setLaunchOptionValue('resolution', size)
    return
  }
  const field = launchFields.find(f => f.key === key)
  let value: string | boolean | number | null = target.value
  if (target instanceof HTMLInputElement) {
    if (target.type === 'checkbox') value = target.checked
    else if (target.type === 'number') value = target.value === '' ? null : target.valueAsNumber
  } else if (key === 'subrenderWorkers') {
    value = Number(target.value)
  }
  if (
    typeof value === 'number' &&
    (!Number.isFinite(value) || (field?.control === 'integer' && !Number.isSafeInteger(value)))
  ) {
    setNotice(`Enter a valid number for ${field?.label ?? key}.`, true)
    return
  }
  if (value === field?.fallback) value = null
  setLaunchOptionValue(key, value)
}

function renderSettings(): string {
  return `<div class="settings-shell">
    <div class="tabs">
      <div class="tab-track" role="tablist" aria-label="Settings categories">
        <span class="ul"></span>
        ${settingsTabs.map(({ id, label }) => `<button type="button" role="tab" class="tab" id="category-${id}"
          aria-controls="settings-content" data-settings-tab="${id}">${esc(label)}</button>`).join('')}
      </div>
      <div class="grow"></div>
      <div class="search-wrap">
        <span class="search-icon">${icons.search}</span>
        <input type="text" class="input" id="setting-search" value="${esc(state.search)}"
          placeholder="Find a setting" autocomplete="off" spellcheck="false"
          aria-label="Search settings" aria-keyshortcuts="/ Control+k Control+f">
        <button type="button" class="search-clear" id="search-clear" data-action="clear-search" aria-label="Clear search">${icons.close}</button>
      </div>
    </div>
    <div class="settings-scroll" id="settings-scroll">
    <div id="breadcrumb"></div>
    <div id="settings-note" class="settings-note"></div>
    <div class="settings-layout">
      <div class="settings-content" id="settings-content"></div>
      <aside class="inspector">
        <div id="row-info"></div>
        <div id="inspector-notes"></div>
        <span id="row-announcement" class="spoken-value" aria-live="polite" aria-atomic="true"></span>
        <p id="next-launch" hidden>Applies on next launch</p>
        <div class="settings-tools">
          <button type="button" class="btn sm" id="changed-filter" data-action="changed-filter" aria-pressed="${state.changedOnly}">
            Show changed <b id="changed-count"></b>
          </button>
          <button type="button" class="btn sm ghost" id="reset-tab-btn" data-action="reset-tab">Reset section</button>
          <button type="button" class="btn sm ghost" id="reload-ini" data-action="reload-settings" hidden>Reload INI</button>
          <span class="sync-pill" id="settings-sync-pill" role="status"></span>
        </div>
      </aside>
    </div>
    </div>
  </div>`
}

export function syncSettingsCounts(): void {
  if (!el('settings-content')) return
  const sections = settingsSections()
  const changed = changedSettings(sections)
  const filtering = !!state.search.trim() || state.changedOnly
  el('changed-count')!.textContent = `(${changed.size})`
  el('changed-filter')!.setAttribute('aria-pressed', String(state.changedOnly))
  el('search-clear')!.hidden = !state.search
  const reset = el<HTMLButtonElement>('reset-tab-btn')!
  reset.hidden = filtering
  const parent = parents[state.settingsTab]
  for (const { id, keys } of sections) {
    const count = keys.filter(key => changed.has(key)).length
    const btn = el('category-' + id)
    if (btn) {
      const active = id === (parent ?? state.settingsTab)
      btn.tabIndex = active ? 0 : -1
      btn.setAttribute('aria-selected', String(active && !filtering))
    }
    const summary = el('summary-' + id)
    if (summary) {
      summary.textContent = `${count} changed`
      summary.parentElement?.classList.toggle('has-changes', count > 0)
    }
    if (id === state.settingsTab) {
      const repair = id === 'keybinds' && !state.bindingsState && !!state.bindingsError
      reset.disabled = (!count && !repair) || (id === 'keybinds' && state.bindingsLoading)
    }
  }
  for (const row of document.querySelectorAll<HTMLElement>('#settings-content [data-row-key]')) {
    row.classList.toggle('is-modified', changed.has(row.dataset.rowKey!))
    syncPicker(row)
  }
  const rowReset = el('row-reset')
  if (rowReset) rowReset.hidden = !document.querySelector('#settings-content .setting-row.focused.is-modified')
}

function decorateRow(row: HTMLElement, key: string): void {
  const label = row.querySelector<HTMLElement>('.setting-label')!
  const cell = row.querySelector<HTMLElement>('.setting-control-cell')
  if (!cell || ['aspectRatio', 'keybinds', 'buttons', 'driverProfile'].includes(key)) return
  const existing = cell.querySelector<HTMLButtonElement>('.revert-btn')
  if (existing) {
    // A locked model is still the saved fallback, including for the R shortcut.
    if (['dlssPreset', 'rrPreset', 'dlssInt8', 'rrInt8'].includes(key)) return
    // A disabled dependency can still have an explicit preference to clear.
    if (key !== 'frame_generator' || !state.hardwarePending) existing.disabled = false
    return
  }
  const title = esc(`Reset ${label.textContent ?? key}`)
  cell.insertAdjacentHTML('afterbegin', `<button type="button" class="btn sm icon-only ghost revert-btn"
    data-action="reset-setting" data-revert-key="${esc(key)}" title="${title}" aria-label="${title}">${icons.revert}</button>`)
}

function focusRow(event: Event): void {
  const row = (event.target as Element).closest<HTMLElement>('.setting-row')
  if (row && !row.classList.contains('focused')) showRow(row)
}

function replaceSettingsRows(host: HTMLElement, fragment: DocumentFragment, fallback: string) {
  const previous = host.querySelector<HTMLElement>('.focused')?.dataset.rowKey
  const wasEditing = host.contains(document.activeElement)
  const onOverride = document.activeElement?.closest('#row-rain_fix')
  replaceContent(host, fragment)
  if (onOverride && !el('row-rain_fix')) {
    const rainFix = el('row-rainFix')
    if (rainFix) {
      rainFix.focus({ preventScroll: true })
      return rainFix
    }
  }
  if (wasEditing && document.activeElement === document.body) el(fallback)?.focus({ preventScroll: true })
  return (previous && el('row-' + previous)) || host.querySelector<HTMLElement>('.setting-row') || undefined
}

function renderInspectorNotes(filtering: boolean, host: HTMLElement): string {
  if (!filtering) {
    if (state.settingsTab === 'graphics') {
      return neuralRenderingWarning() + runtimeNote('dlss') + renderDlssRuntimeCallouts()
    }
    if (state.settingsTab === 'advanced') {
      return neuralRenderingWarning()
    }
    return ''
  }
  if (host.querySelector('#row-frame_generation, #row-frame_generator, #row-useMfgUnlocker, #row-neural_rendering, #row-dlssInt8, #row-rrInt8')) {
    return neuralRenderingWarning() + runtimeNote('dlss')
  }
  return ''
}

function drawSettingsTabContent(): void {
  const host = el('settings-content')
  if (!host) return
  const scroller = host.closest?.<HTMLElement>('.settings-scroll') ?? host
  const viewKey = `${state.settingsTab}|${state.changedOnly ? '1' : '0'}|${state.search.trim()}`
  const sameView = host.dataset.viewKey === viewKey
  const prevScrollTop = scroller.scrollTop
  const prevRow = sameView ? host.querySelector<HTMLElement>('.setting-row.focused') : null
  const prevRowKey = prevRow?.dataset.rowKey
  const prevHostRect = sameView && typeof scroller.getBoundingClientRect === 'function' ? scroller.getBoundingClientRect() : null
  const prevRowRect = prevRow && prevHostRect && prevHostRect.height > 0 && typeof prevRow.getBoundingClientRect === 'function'
    ? prevRow.getBoundingClientRect()
    : null
  const prevRowOffset = prevRowRect && prevHostRect ? prevRowRect.top - prevHostRect.top : null
  host.dataset.viewKey = viewKey
  const input = el<HTMLInputElement>('setting-search')
  if (input && input.value !== state.search) input.value = state.search
  const terms = searchTerms(state.search)
  const filtering = terms.length > 0 || state.changedOnly
  const sections = settingsSections()
  const changed = state.changedOnly ? changedSettings(sections) : undefined
  const parent = parents[state.settingsTab]
  const breadcrumb = el('breadcrumb')!
  breadcrumb.innerHTML = parent && !filtering
    ? `<button class="back" data-settings-tab="${parent}">‹ ${esc(settingsTabs.find(tab => tab.id === parent)!.label)}</button>
       <strong>${esc(settingCopy[state.settingsTab].label)}</strong>` : ''
  el('reload-ini')!.hidden = filtering || state.settingsTab !== 'advanced'
  const fragment = document.createDocumentFragment()
  const demanding = demandingPreset(state.config.launch, state.hardware, settingValue('upscaler'), settingValue('ray_reconstruction'))
  for (const section of sections) {
    if (!filtering && section.id !== state.settingsTab) continue
    if (changed && !section.keys.some(key => changed.has(key))) continue
    const block = document.createElement('section')
    block.className = 'settings-group'
    block.innerHTML = renderSection(section, filtering)
    for (const row of block.querySelectorAll<HTMLElement>('.setting-row')) {
      const key = row.dataset.rowKey ?? row.dataset.pathRow!
      row.dataset.rowKey = key
      prepareRow(row, key)
      // A capture replaces its key pill with the prompt. Keep the row
      // mounted even if the player found it by searching for that pill.
      const capturing = state.capturingBind?.action === key
      if (!capturing && ((changed && !changed.has(key)) ||
          (terms.length && !filterRow(row, key, state.definitions.get(key), terms, section.label)))) {
        row.remove()
        continue
      }
      if (demanding?.key === key) {
        row.querySelector('.setting-info')?.insertAdjacentHTML('beforeend',
          `<p class="setting-desc">DLSS preset ${demanding.preset} is demanding on this GPU. Try preset K.</p>`)
      }
      if ((key === 'ray_reconstruction' || key === 'rrInt8') && !row.classList.contains('is-dimmed')
          && suggestInt8(state.config.launch, state.hardware, settingValue('ray_reconstruction'))) {
        row.querySelector('.setting-info')?.insertAdjacentHTML('beforeend',
          `<p class="setting-desc">Ray Reconstruction is heavy on this card. Set DLSS RR INT8 to Mixed (INT8) to make it faster.</p>`)
      }
      decorateRow(row, key)
    }
    if (filtering) {
      if (!block.querySelector('.setting-row')) continue
      block.querySelector('.kb-toolbar')?.remove()
      block.querySelector('.engine-changes')?.remove()
      for (const group of block.querySelectorAll('.adv-section, .engine-tweaks, details, .flat-rows')) {
        if (!group.querySelector('.setting-row')) group.remove()
      }
      for (const details of block.querySelectorAll('details')) details.open = true
      block.insertAdjacentHTML('afterbegin', `<h2>${highlighted(section.label, terms)}</h2>`)
    }
    fragment.append(block)
  }
  if (!fragment.childElementCount) {
    const empty = document.createElement('div')
    empty.className = 'empty-state'
    empty.setAttribute('role', 'status')
    empty.textContent = terms.length ? `No settings match “${state.search.trim()}”.` : 'All settings are at default.'
    fragment.append(empty)
  }
  host.setAttribute('role', filtering ? 'region' : 'tabpanel')
  host.setAttribute('aria-labelledby', filtering ? 'setting-search' : parent ? 'breadcrumb' : 'category-' + state.settingsTab)
  const fallback = terms.length ? 'setting-search' : filtering ? 'changed-filter' : 'category-' + state.settingsTab
  const selected = replaceSettingsRows(host, fragment, fallback)
  syncSettingsCounts()
  showRow(selected)
  const notes = el('inspector-notes')
  if (notes) notes.innerHTML = renderInspectorNotes(filtering, host)
  if (sameView) {
    if (prevScrollTop > 0 && selected && prevRowKey && selected.dataset.rowKey === prevRowKey && prevRowOffset !== null
        && typeof selected.getBoundingClientRect === 'function' && typeof scroller.getBoundingClientRect === 'function'
        && scroller.getBoundingClientRect().height > 0) {
      const delta = selected.getBoundingClientRect().top - scroller.getBoundingClientRect().top - prevRowOffset
      const targetScroll = Math.max(0, scroller.scrollTop + delta)
      if (Math.abs(scroller.scrollTop - targetScroll) > 0.5) scroller.scrollTop = targetScroll
    } else if (scroller.scrollTop !== prevScrollTop) {
      scroller.scrollTop = prevScrollTop
    }
  }
  scroller.onpointermove = focusRow
  scroller.addEventListener('focusin', focusRow)
  updateSyncPill()
  views.updateChrome()
  void watchPadLook()
}

export function selectSettingsSection(section: SettingsTab, selectTab: (tab: 'Settings') => void, path?: string): void {
  state.capturingBind = null
  state.search = ''
  state.changedOnly = false
  state.settingsTab = path ? 'launcher' : section
  el('settings-content')?.querySelector('.focused')?.classList.remove('focused')
  if (state.tab === 'Settings') {
    drawSettingsTabContent()
    if (state.settingsTab === 'display') void refreshDisplays()
  } else selectTab('Settings')
  const canvas = el('canvas')
  if (canvas) canvas.scrollTop = 0
  el('settings-scroll')?.scrollTo(0, 0)
  if (path) focusPath(path)
  else document.querySelector<HTMLElement>('.setting-row.focused')?.focus({ preventScroll: true })
}

export function handleSettingsShortcut(event: KeyboardEvent): boolean {
  if (state.tab !== 'Settings' || event.isComposing || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return false
  if (event.key === 'Escape' && state.search) {
    state.search = ''
    const input = el<HTMLInputElement>('setting-search')!
    input.value = ''
    input.focus()
    el('canvas')?.scrollTo(0, 0)
    drawSettingsTabContent()
  } else if (event.key === 'Escape' && parents[state.settingsTab]) {
    selectSettingsSection(parents[state.settingsTab]!, () => {})
  } else if (event.key === '/' && !(event.target instanceof Element && event.target.closest('input, textarea, select, [contenteditable]'))) {
    el<HTMLInputElement>('setting-search')?.focus()
  } else return rowShortcut(event)
  event.preventDefault()
  return true
}

const settingsPage: Page = {
  render: renderSettings, mounted: drawSettingsTabContent,
}

export {
  drawSettingsTabContent,
  handleLaunchInput,
  moveMemorySlider,
  refreshSettingsViewPreservingFocus,
  saveMemorySlider,
  saveSegmentedSetting,
  setLaunchOptionValue,
  settingsPage,
  syncSliderInPlace,
}
