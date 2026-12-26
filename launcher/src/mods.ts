import { icons } from './controls'
import { esc, renderSwitch } from './ui'

type ModFile = { name: string; path: string; enabled: boolean; conflict: boolean }
export type ModSource = { repo: string; version: string }
export type ModUpdate = { source: ModSource; tag: string; available: boolean | null }
export type ModChecks = Map<string, { source: ModSource; result: ModUpdate | string }>
type NativeMod = ModFile & { folder: string; shadowed: boolean; viaViceHook: boolean }
type Vise = {
  enabled: boolean; canToggle: boolean; pluginsDir: string; scriptsDir: string
  watch: boolean; plugins: ModFile[]; scripts: ModFile[]
}
export interface ModList {
  folders: { path: string; exists: boolean; default: boolean; fromEnv: boolean }[]
  mods: NativeMod[]
  noMods: boolean
  warnings: string[]
  vise: Vise | null
  updates: Record<string, ModSource | null>
}

// Each row is bound to the exact file shown. A rescan or reordering never
// retargets a click to another file at the same position.
export type ModChange =
  | { kind: 'native' | 'vise' }
  | { kind: 'file'; path: string }
  | { kind: 'plugin' | 'script'; name: string }

export function renderMods(list: ModList | undefined, extra: string, nativeOff: boolean, busy: boolean,
  { checks, progress }: { checks?: ModChecks; progress?: string } = {}) {
  const refresh = `<button type="button" class="btn" id="mods-refresh" data-action="mods-refresh">${icons.refresh}Refresh</button>`
  if (!list) return refresh
  const openButton = (kind: string, label: string, style = '') =>
    `<button type="button" class="btn ${style}" data-action="mods-open" data-folder="${kind}" id="mods-open-${kind}">${icons.folder}${esc(label)}</button>`
  function folder(kind: string, path: string, title: string) {
    return `<div class="mod-folder">
      <div><strong>${esc(title)}</strong><bdi class="mod-path" dir="ltr">${esc(path)}</bdi></div>
      ${openButton(kind, 'Open folder', 'ghost')}
    </div>`
  }
  function row(label: string, change: ModChange, checked: boolean, note = '', locked = false) {
    const key = encodeURIComponent(JSON.stringify(change))
    const path = change.kind === 'file' ? change.path : ''
    return `<label class="mod-row"${path ? ` title="${esc(path)}"` : ''}><span><bdi>${esc(label)}</bdi>${note ? `<small>${esc(note)}</small>` : ''}</span>
      ${renderSwitch('mod', key, label, checked, busy || locked)}</label>`
  }
  const disabled = nativeOff || list.noMods
  const sources = list.updates ?? {}
  const linked = Object.values(sources).some(Boolean)
  function entry(file: ModFile, toggle: string) {
    const path = file.path
    if (!Object.hasOwn(sources, path)) return toggle
    const source = sources[path]
    const check = checks?.get(path)
    const result = source && check && check.source.repo === source.repo && check.source.version === source.version
      ? check.result : undefined
    const action = (kind: string, text: string, style: string) =>
      `<button type="button" class="btn sm ${style}" data-action="mods-${kind}" id="mods-${kind}-${encodeURIComponent(path)}"
        data-path="${esc(path)}" aria-label="${esc(text + ' · ' + file.name)}" ${busy ? 'disabled' : ''}>${esc(text)}</button>`
    const label = source ? [source.repo, source.version].filter(Boolean).join(' · ') : 'Link a repository'
    const status = !source || !result ? '' : typeof result === 'string'
      ? `<small class="mod-failure">Check failed · ${esc(result)}</small>`
      : result.available === true
        ? `<small>${esc(`Update available: ${result.tag}`)}</small>`
        : result.available === null
          ? `<small>${esc(`Latest release: ${result.tag}`)}</small>`
          : `<small class="mod-current">Up to date</small>`
    return `<div class="mod-entry">${toggle}<div class="mod-source">${action('link', label, 'ghost')}${status}</div></div>`
  }
  const paused = 'Inactive'
  const conflict = 'File conflict'
  const native = list.folders.map(dir => {
    const kind = dir.default ? 'default' : 'extra'
    const title = dir.fromEnv ? 'LARP_MODS_DIR' : dir.default ? 'Mods folder' : 'Extra mods folder'
    const files = list.mods.filter(file => file.folder === dir.path)
    // The side panel opens the default folder, so its files need no heading.
    return (dir.default ? '' : folder(kind, dir.path, title)) + files.map(file => {
      const note = file.conflict ? conflict : file.shadowed ? 'Duplicate name' : disabled ? paused : file.viaViceHook ? 'ViceHook' : ''
      return entry(file, row(file.name, { kind: 'file', path: file.path }, file.enabled, note, file.conflict))
    }).join('')
  }).join('')
  const vise = list.vise
  function group(kind: 'plugin' | 'script', path: string, files: ModFile[]) {
    const title = kind === 'plugin' ? 'Plugins' : 'Scripts'
    const inactive = !vise?.enabled || (kind === 'script' &&
      !vise.plugins.some(file => file.enabled && file.name.toLowerCase() === 'vise-luau.asi'))
    return folder(kind + 's', path, title) + files.map(file =>
      entry(file, row(file.name, { kind, name: file.name }, file.enabled, file.conflict ? conflict : inactive ? paused : '', file.conflict)),
    ).join('')
  }
  const visePanel = vise ? `
    <section class="mod-group">
      ${row('VISE', { kind: 'vise' }, vise.enabled, vise.canToggle ? '' : 'Check the VISE installation.', !vise.canToggle)}
      ${group('plugin', vise.pluginsDir, vise.plugins)}
      ${group('script', vise.scriptsDir, vise.scripts)}
      ${vise.scripts.length ? `<p class="mod-note">Scripts require vise-luau.asi. ${vise.watch ? '' : 'Live reload is off.'}</p>` : ''}
    </section>` : ''
  const on = list.mods.filter(file => file.enabled && !file.conflict && !file.shadowed).length
  return `<div class="mods-page">
    <div class="page-head">
      <p>${esc(!list.mods.length ? 'No native mods found.' : disabled ? 'Mods are off' : `${on} of ${list.mods.length} mods are on`)}</p>
      ${row('Native mods', { kind: 'native' }, !disabled, list.noMods ? 'LARP_NO_MODS=1' : '', list.noMods)}
    </div>
    <div class="page-cols"><div class="page-main mod-list">
    ${busy ? `<p class="callout" role="status">${esc(progress || 'Stop the current operation before changing mods.')}</p>` : ''}
    ${list.warnings.length ? `<details class="mod-warning"><summary>Check your mod folders.</summary>
      ${list.warnings.map(warning => `<bdi class="mod-path">${esc(warning)}</bdi>`).join('')}</details>` : ''}
    <section class="mod-group${disabled ? ' is-off' : ''}">
      ${list.folders.length ? native : `<p class="mod-note">Check the game folder and Octumbra core in Settings → Launcher → Folders.</p>`}
    </section>
    ${visePanel}
    <div class="mod-folder extra-folder">
      <div><strong>Extra mods folder</strong>
        <p>Optional. Mods here load first.</p>
        ${extra && !list.folders.some(f => f.path === extra) ? `<bdi class="mod-path" dir="ltr">${esc(extra)}</bdi>` : ''}
      </div>
      <div class="mod-buttons">
        ${extra ? `<button type="button" id="mods-clear" class="btn ghost" data-action="mods-clear" ${busy ? 'disabled' : ''}>Clear</button>` : ''}
        <button type="button" id="mods-browse" class="btn" data-action="mods-browse" ${busy ? 'disabled' : ''}>Browse</button>
      </div>
    </div>
    <div class="mod-folder"><p>Check Logs for mods that failed to load.</p>
      <button type="button" class="btn" data-tab="Logs">Logs</button></div>
    </div>
    <aside class="side-card">
      <h2>Mod updates</h2>
      <button type="button" class="btn" data-action="mods-check" id="mods-check" ${busy || !linked ? 'disabled' : ''}>${icons.refresh}Check for updates</button>
      ${linked ? '' : `<p>Link a public repository to check for stable releases.</p>`}
      <div class="mod-buttons">
        ${list.folders.some(dir => dir.default) ? openButton('default', 'Open mods folder') : ''}
        ${refresh}
      </div>
      <details class="mod-manual"><summary>Add a mod</summary>
        <p>Only add mods you trust. Copy .dll or .asi files directly into the mods folder.</p>
      </details>
    </aside></div>
  </div>`
}
