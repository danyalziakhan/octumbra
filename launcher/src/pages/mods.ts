import { esc } from '../ui'
import type { ModChecks, ModSource, ModUpdate } from '../mods'
import { setNotice } from '../feedback'
import { renderMods, type ModChange, type ModList } from '../mods'
import { saveConfig } from '../persistence'
import { changesBlocked, el } from '../render'
import { state } from '../state'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'

async function refreshMods(): Promise<void> {
  const id = ++state.modsRequest
  const root = state.config.paths.larpExe
  const extra = state.config.paths.modsDir
  try {
    const next = await invoke<ModList>('list_mods', { config: state.config })
    if (id !== state.modsRequest || root !== state.config.paths.larpExe || extra !== state.config.paths.modsDir) return
    state.mods = next
    if (state.tab === 'Mods') views.renderPane()
  } catch (error) {
    if (id === state.modsRequest && state.tab === 'Mods') setNotice(error, true)
  }
}

async function changeMods(action: () => Promise<unknown>, status = ''): Promise<void> {
  if (changesBlocked()) { views.renderPane(); return }
  state.modsBusy = true
  if (action !== checkUpdates) checks.clear()
  progress = status
  ++state.modsRequest
  const focusId = document.activeElement?.id
  if (state.tab === 'Mods') views.renderPane()
  try {
    await action()
  } catch (error) {
    setNotice(error, true)
  } finally {
    progress = ''
    state.modsBusy = false
    state.runtimeAuto?.settled()
    await refreshMods()
    if (state.tab === 'Mods' && focusId && document.activeElement === document.body) el(focusId)?.focus({ preventScroll: true })
  }
}

async function setMod(change: ModChange, enabled: boolean): Promise<void> {
  switch (change.kind) {
    case 'native': {
      const previous = state.config.launch.disableNativeMods
      state.config.launch.disableNativeMods = !enabled
      try { await saveConfig('Native mods') }
      catch (error) { state.config.launch.disableNativeMods = previous; throw error }
      break
    }
    case 'file':
      await invoke('toggle_mod', { config: state.config, path: change.path, enabled })
      break
    case 'vise':
      await invoke('toggle_vise', { config: state.config, enabled })
      break
    case 'plugin':
    case 'script':
      await invoke('toggle_vise_item', { config: state.config, kind: change.kind, name: change.name, enabled })
  }
}

async function chooseModFolder(clear: boolean): Promise<void> {
  const old = state.config.paths.modsDir
  const selected = clear ? '' : await open({ directory: true, multiple: false, defaultPath: old || undefined })
  if (typeof selected !== 'string') return
  state.config.paths.modsDir = selected ? await invoke<string>('check_mods_dir', { config: state.config, path: selected }) : ''
  try { await saveConfig('Extra mods folder') }
  catch (error) { state.config.paths.modsDir = old; throw error }
}

const checks: ModChecks = new Map()
let progress = ''

function renderModsPage(): string {
  return renderMods(state.mods, state.config.paths.modsDir, state.config.launch.disableNativeMods, changesBlocked(), { checks, progress })
}

function repositoryDialog(path: string, source?: ModSource | null): Promise<{ repo: string | null; version: string } | undefined> {
  const dialog = document.createElement('dialog')
  dialog.className = 'save-confirm mod-dialog'
  dialog.setAttribute('aria-labelledby', 'mod-dialog-title')
  dialog.innerHTML = `<form method="dialog">
    <h2 id="mod-dialog-title">Link a repository</h2>
    <bdi class="mod-path" dir="ltr">${esc(path)}</bdi>
    <label><bdi>GitHub / Forgejo</bdi>
      <input name="repo" dir="ltr" required maxlength="240" autocomplete="off" autofocus spellcheck="false"
        placeholder="https://github.com/owner/repo" value="${esc(source?.repo ?? '')}"></label>
    <p>Use owner/repo or an HTTPS repository URL on github.com or codeberg.org.</p>
    <label>Installed version (optional)
      <input name="version" dir="ltr" maxlength="255" placeholder="v1.0.0" value="${esc(source?.version ?? '')}"></label>
    <p>Links follow file paths. Review the link and version after replacing a file.</p>
    <p>Only use repositories you trust. Leave the version blank if you don’t know it.</p>
    <div class="version-actions">
      <button class="btn sm primary" value="save">Save link</button>
      ${source ? `<button class="btn sm" formnovalidate value="unlink">Unlink</button>` : ''}
      <button class="btn sm" formnovalidate value="cancel">Cancel</button>
    </div></form>`
  document.body.append(dialog)
  return new Promise(resolve => {
    dialog.onclose = () => {
      const data = new FormData(dialog.querySelector('form')!)
      dialog.remove()
      resolve(dialog.returnValue === 'unlink' ? { repo: null, version: '' }
        : dialog.returnValue === 'save' ? { repo: String(data.get('repo')).trim(), version: String(data.get('version') ?? '').trim() }
          : undefined)
    }
    dialog.showModal()
  })
}

async function checkUpdates(): Promise<void> {
  const paths = Object.entries(state.mods?.updates ?? {}).filter(([, source]) => source).map(([path]) => path)
  checks.clear()
  const config = structuredClone(state.config)
  const request = state.modsRequest
  // Keep the number of simultaneous metadata requests bounded. A broken
  // repository must not hide updates from other authors.
  const pending = paths.values()
  async function worker() {
    for (const path of pending) {
      if (request !== state.modsRequest) return
      const source = state.mods?.updates?.[path]
      const result = await invoke<ModUpdate>('check_mod_update', { config, path }).catch(error => String(error))
      if (request !== state.modsRequest) return
      if (source && (typeof result === 'string' ||
        (source.repo === result.source.repo && source.version === result.source.version))) {
        checks.set(path, { source, result })
      }
      progress = `Checking… ${checks.size}/${paths.length}`
      if (state.tab === 'Mods') views.renderPane()
    }
  }
  await Promise.all([worker(), worker(), worker()])
}

function wireModKeys(): void {
  for (const row of document.querySelectorAll<HTMLElement>('.mods-page .mod-row')) {
    row.onkeydown = event => {
      if (event.key === 'ArrowLeft' || event.key === 'ArrowRight' || event.key === 'Enter') {
        event.preventDefault()
        row.querySelector('input')?.click()
      } else if (event.key === 'ArrowUp' || event.key === 'ArrowDown') {
        event.preventDefault()
        const controls = [...document.querySelectorAll<HTMLInputElement>('.mods-page [data-mod]:enabled')]
        const index = controls.indexOf(event.target as HTMLInputElement)
        controls[(index + (event.key === 'ArrowUp' ? -1 : 1) + controls.length) % controls.length]?.focus()
      }
    }
  }
}

const modsPage: Page = {
  render: renderModsPage, restoreFocus: true, mounted: wireModKeys,
}

async function runModAction(name: string, triggerBtn?: HTMLButtonElement): Promise<void> {
  const path = triggerBtn?.dataset.path
  switch (name) {
    case 'mods-link': {
      if (!path || changesBlocked()) return
      const input = await repositoryDialog(path, state.mods?.updates[path])
      if (input) await changeMods(async () => {
        await invoke('link_mod', { config: state.config, path, ...input })
      }, 'Saving…')
      break
    }
    case 'mods-check':
      await changeMods(checkUpdates, 'Checking…')
      break
    case 'mods-refresh':
      checks.clear()
      await refreshMods()
      break
    case 'mods-open':
      await invoke('open_mods_folder', { config: state.config, kind: triggerBtn?.dataset.folder })
      break
    case 'mods-clear':
    case 'mods-browse':
      await changeMods(() => chooseModFolder(name === 'mods-clear'))
      break
  }
}

export { changeMods, modsPage, refreshMods, runModAction, setMod }
