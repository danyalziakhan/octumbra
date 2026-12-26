import { icons } from '../controls'
import { type PagefilePreview, type DxrPreview, type SetupCheck, type SetupOutcome, type SetupPreview } from '../types'
import { esc } from '../ui'

// Reviewed PC Setup changes: an exact preview first, then one Windows
// prompt, then a calm result. Nothing here builds the change itself; the
// backend computes it and accepts only the token of the preview shown.

/** Before/after entries with removed and added lines marked. */
function renderEntries(lines: string[] | null, other: string[] | null, mark: 'removed' | 'added'): string {
  if (lines === null) return `<p class="review-empty">(no value)</p>`
  if (!lines.length) return `<p class="review-empty">(no pagefile)</p>`
  const sign = mark === 'added' ? '+' : '−'
  return `<ul class="review-lines">${lines.map(line => {
    const changed = !(other ?? []).some(entry => entry.toLowerCase() === line.toLowerCase())
    const label = changed ? (mark === 'added' ? 'Added' : 'Removed') : ''
    return `<li${changed ? ` class="review-${mark}"` : ''}><span class="review-sign" aria-hidden="true">${changed ? sign : ''}</span><bdi dir="ltr">${esc(line)}</bdi>${changed ? `<span class="visually-hidden"> (${esc(label)})</span>` : ''}</li>`
  }).join('')}</ul>`
}

function renderFacts(points: string[]): string {
  return `<ul class="review-facts">${points.join('')}</ul>`
}

const fact = (icon: string, text: string): string => `<li>${icon}<span>${text}</span></li>`

function pagefileBody(preview: PagefilePreview): { heading: string, body: string, action: string } {
  const restore = preview.kind === 'restore'
  const heading = restore ? 'Restore your previous pagefile settings'
    : preview.kind === 'convert' ? `Let Windows manage the pagefile on ${preview.target}`
      : `Add a pagefile on ${preview.target}`
  const intro = restore ? 'This puts back the exact pagefile settings Octumbra saved before its change.'
    : preview.kind === 'convert' ? esc(`Windows will manage the size of the pagefile on ${preview.target} instead of keeping it fixed. Your other pagefile settings stay exactly as they are.`)
      : esc(`Windows will manage a new pagefile on ${preview.target} (${preview.targetFreeGb ?? '?'} GB free) and grow it when the game needs more memory. Your other pagefile settings stay exactly as they are.`)
  const notes: string[] = []
  if (preview.notes.includes('stillGrows')) notes.push(`<p class="review-note">The existing pagefile can still grow where it is. This adds room on another drive.</p>`)
  if (preview.notes.includes('windowsDrive')) notes.push(`<p class="review-note">Windows saves crash reports only with a pagefile on the Windows drive. Add one there too if you need them.</p>`)
  const body = `
    <p>${intro}</p>
    <div class="review-diff">
      <section aria-label="Before"><h3>Before</h3>${renderEntries(preview.before, preview.after, 'removed')}</section>
      <section aria-label="After"><h3>After</h3>${renderEntries(preview.after, preview.before, 'added')}</section>
    </div>
    <p class="review-caption">Windows pagefile entries (drive, starting size and maximum in MB; 0 0 means Windows manages the size).</p>
    ${notes.join('')}
    ${renderFacts([
      fact(icons.setup, 'Windows asks for administrator approval once.'),
      fact(icons.refresh, 'Restart Windows afterwards so the change takes effect.'),
      restore ? '' : fact(icons.revert, 'You can undo it here at any time with Restore previous.'),
    ])}`
  return { heading, body, action: restore ? 'Restore' : 'Apply change' }
}

function dxrBody(preview: DxrPreview): { heading: string, body: string, action: string } {
  const restore = preview.kind === 'restore'
  const off = preview.prior === 'localOff' ? 'Off (set on this profile)' : 'Off (inherited from the global profile)'
  const rows = [
    ['App', `<bdi dir="ltr">${esc(preview.app)}</bdi><small class="review-path"><bdi dir="ltr">${esc(preview.exe)}</bdi></small>`],
    ['NVIDIA profile', `<bdi dir="ltr">${esc(preview.profile)}</bdi>`],
    ['DXR now', esc(restore ? 'On (set by Octumbra)' : off)],
    ['DXR after', esc(restore ? off : 'On, for this profile only')],
  ]
  const body = `
    <p>${restore
      ? esc(`This puts the NVIDIA DXR setting for ${preview.app} back to how it was. The game will run without ray-traced lighting again.`)
      : esc(`Octumbra changes one NVIDIA driver setting, for ${preview.app} only. Other games and your global NVIDIA settings stay as they are.`)}</p>
    <dl class="review-table">${rows.map(([label, value]) => `<div><dt>${esc(label)}</dt><dd>${value}</dd></div>`).join('')}</dl>
    ${renderFacts([
      fact(icons.setup, 'Windows asks for administrator approval once.'),
      fact(icons.refresh, 'Close the game if it is running. The change applies the next time it starts.'),
      restore ? '' : fact(icons.revert, 'You can undo it here at any time with Restore previous.'),
    ])}`
  return {
    heading: restore ? 'Put DXR back as it was' : `Turn DXR back on for ${preview.app}`,
    body,
    action: restore ? 'Restore' : 'Turn on DXR',
  }
}

/** Shows the preview and resolves true only on an explicit Apply. */
export function confirmSetupPreview(id: string, preview: SetupPreview): Promise<boolean> {
  const { heading, body, action } = id === 'dxr' ? dxrBody(preview as DxrPreview) : pagefileBody(preview as PagefilePreview)
  const dialog = document.createElement('dialog')
  dialog.className = 'setup-review'
  dialog.setAttribute('aria-labelledby', 'setup-review-heading')
  dialog.setAttribute('aria-describedby', 'setup-review-body')
  dialog.innerHTML = `
    <h2 id="setup-review-heading">${esc(heading)}</h2>
    <div id="setup-review-body">${body}</div>
    <form method="dialog" class="version-actions">
      <button class="btn sm" value="cancel" autofocus>Cancel</button>
      <button class="btn sm primary" value="confirm">${esc(action)}</button>
    </form>`
  // Ignore a held Enter so one key press can never confirm twice.
  dialog.onkeydown = event => {
    if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault()
  }
  document.body.append(dialog)
  return new Promise(resolve => {
    dialog.addEventListener('close', () => {
      dialog.remove()
      resolve(dialog.returnValue === 'confirm')
    }, { once: true })
    dialog.showModal()
  })
}

/** The message for an outcome, and whether it is an error. Cancel is neutral. */
export function setupOutcomeText(id: string, restore: boolean, result: SetupOutcome): { text: string, error: boolean } {
  const code = result.code == null ? '' : String(result.code)
  const pagefile = id === 'pagefile'
  switch (result.outcome) {
    case 'configured':
      return { text: pagefile ? 'Pagefile configured. Restart Windows to apply it.' : 'DXR turned on for this app. It applies the next time the game starts.', error: false }
    case 'restored':
      return { text: pagefile ? 'Previous pagefile settings restored. Restart Windows to apply them.' : 'DXR setting restored. It applies the next time the game starts.', error: false }
    case 'cancelled':
      return { text: 'Nothing was changed. The Windows prompt was canceled.', error: false }
    case 'stale':
    // The helper found no valid single-use approval for this preview.
    case 'notApproved':
      return { text: 'Something changed since the preview, so nothing was changed. Review it again.', error: true }
    // Another administrator step held the PC Setup lock for too long.
    case 'busy':
      return { text: 'Another launcher operation is in progress', error: true }
    case 'conflict':
      return { text: 'The setting was changed outside Octumbra, so nothing was changed. Check it by hand.', error: true }
    case 'outstanding':
      return { text: 'An earlier Octumbra change is still in place. Restore it first.', error: true }
    case 'nothingToRestore':
      return { text: 'There is nothing to restore.', error: false }
    case 'backupFailed':
      return { text: 'Could not save a restore point, so nothing was changed.', error: true }
    case 'denied':
      return { text: 'Windows denied administrator access. Nothing was changed.', error: true }
    case 'writeFailed':
      return { text: 'Windows refused the change. Nothing was changed.', error: true }
    case 'readFailed':
      return { text: 'The current setting could not be read, so nothing was changed.', error: true }
    case 'verifyFailed':
    case 'verifyUnknown':
      return { text: restore ? 'The restore could not be confirmed. Check the setting by hand before playing.'
        : 'The change was saved but could not be confirmed. Recheck, or use Restore previous.', error: true }
    case 'timeout':
      return { text: 'The administrator step did not answer in time. Recheck before trying again.', error: true }
    default:
      return { text: `The change could not be started (error ${code || '?'}). Nothing was changed.`, error: true }
  }
}

/** Manual steps for rows VODKA does not change itself. */
const guides: Record<string, { intro?: string, steps: string[] }> = {
  'pagefile-manual': {
    steps: [
      'Press Windows + R, type SystemPropertiesPerformance and press Enter.',
      'Open the Advanced tab and click Change under Virtual memory.',
      'Choose a drive with plenty of free space, select System managed size, then click Set and OK.',
      'Restart Windows, then press Recheck all.',
    ],
  },
  'pagefile-no-drive': {
    intro: 'No drive has enough free space for Octumbra to add a pagefile safely (about 30 GB). Free up space and press Recheck all, or set it by hand:',
    steps: [
      'Press Windows + R, type SystemPropertiesPerformance and press Enter.',
      'Open the Advanced tab and click Change under Virtual memory.',
      'Choose a drive with plenty of free space, select System managed size, then click Set and OK.',
      'Restart Windows, then press Recheck all.',
    ],
  },
  'dxr-recheck': {
    steps: [
      'Install the latest graphics driver and restart Windows.',
      'Press Recheck all.',
      'If it still cannot be checked, include launcher.log when you report the problem.',
    ],
  },
  'dxr-driver': {
    steps: [
      'Install the latest graphics driver.',
      'In Windows Settings, open System, Display, Graphics and set octumbra.exe to High performance.',
      'Restart Octumbra and press Recheck all.',
    ],
  },
  'dxr-nvidia-manual': {
    intro: 'Octumbra only changes this itself when octumbra.exe has an NVIDIA profile of its own. To change it by hand:',
    steps: [
      'Open NVIDIA Profile Inspector and select the profile that contains octumbra.exe.',
      'Find the setting DXR (ID 0x00DE429A) and note its current value so you can put it back later.',
      'Set it to enabled (1) for that profile only and click Apply changes.',
      'Close Octumbra completely, start it again and press Recheck all.',
    ],
  },
}

export function renderSetupGuide(check: SetupCheck): string {
  const guide = check.guide ? guides[check.guide] : undefined
  if (!guide) return ''
  return `<details class="setup-guide">
    <summary>${icons.info}<span>How to fix it yourself</span></summary>
    ${guide.intro ? `<p>${esc(guide.intro)}</p>` : ''}
    <ol>${guide.steps.map(step => `<li>${esc(step)}</li>`).join('')}</ol>
  </details>`
}

export const SETUP_GUIDE_KEYS = Object.keys(guides)
export const SETUP_GUIDE_STRINGS = Object.values(guides).flatMap(guide => [...(guide.intro ? [guide.intro] : []), ...guide.steps])
