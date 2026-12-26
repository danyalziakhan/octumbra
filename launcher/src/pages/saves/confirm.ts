import { confirmAction } from '../../confirm'
import type { CurrentSaves, ImportPreview, SaveBackup } from '../../api/saves'
import type { SaveSource } from '../../types'
import { esc } from '../../ui'

export function saveDate(seconds: number | null): string {
  return seconds ? new Date(seconds * 1000).toLocaleString('en', {
    dateStyle: 'medium', timeStyle: 'short',
  }) : 'unknown date'
}

export function slotCount(slots: number): string {
  return slots === 1 ? '1 slot' : `${slots} slots`
}

function confirmChange(heading: string, body: string, action: string): Promise<boolean> {
  return confirmAction(heading, body + `<p>Your current saves are backed up first.</p>`, action)
}

// First run and Saves must show the same comparison and submit the exact preview.
export function confirmSaveImport(preview: ImportPreview): Promise<boolean> {
  const slots = preview.replacedSlots.map(slot =>
    `<li><bdi dir="ltr">${esc(slot.profile)} / ${esc(slot.title)} / ${esc(slot.name)}</bdi></li>`,
  )
  return confirmChange('Import saves?', `
    <p><bdi dir="ltr" class="save-path">${esc(preview.source)}</bdi></p>
    <p>${esc(slotCount(preview.slots))} · Newest save ${esc(saveDate(preview.newest))}</p>
    ${preview.older ? `<p class="save-warning">These saves are older than yours. Your newest save is from ${esc(saveDate(preview.currentNewest))}.</p>` : ''}
    ${slots.length
      ? `<p>Slots that will be replaced</p><ul>${slots.join('')}</ul>`
      : `<p>No current slots will be replaced.</p>`}`, 'Import')
}

export function confirmUseFolder(dataDir: string, current: CurrentSaves | undefined, src: SaveSource): Promise<boolean> {
  const folder = (label: string, path: string, saves?: { slots: number; newest: number | null }) => `
    <p>${label}<br><bdi dir="ltr" class="save-path">${esc(path)}</bdi>${saves
      ? `<br>${esc(slotCount(saves.slots))}${saves.slots ? ` · Newest save ${esc(saveDate(saves.newest))}` : ''}` : ''}</p>`
  return confirmAction('Use this folder?', `
    ${folder('In use now', dataDir, current)}
    ${folder('After switching', src.dataDir, src)}
    <p>Nothing is copied or moved. From then on the game saves in the chosen folder, so keep it.</p>
    <p>Graphics settings and the game's own data also come from the chosen folder. Key bindings do too, unless they are in the game folder or in a file you selected.</p>`, 'Use this folder')
}

export function confirmSaveRestore(backup: SaveBackup): Promise<boolean> {
  return confirmChange('Restore this backup?', `
    <p>${esc(saveDate(backup.created))} · ${esc(slotCount(backup.slots))}</p>
    <p class="save-path"><bdi dir="ltr">${esc(backup.id)}</bdi></p>
    <p>This replaces all current saves with the contents of this backup.</p>`, 'Restore backup')
}
