import { invoke } from '@tauri-apps/api/core'
import { el } from './render'
import { state } from './state'
import type { ExtraVariablesCheck } from './types'
import { views } from './views'

let latest = 0

/** Shows at once what is wrong with the variables in the field, or what they cost. */
export async function checkExtraVariables(): Promise<void> {
  const request = ++latest
  const check = await invoke<ExtraVariablesCheck>('check_extra_variables', { text: state.config.launch.extraVariables })
  // A later edit has its own answer.
  if (request !== latest) return
  state.extraVariables = check
  const line = el('extra-variables-state')
  if (line) {
    line.textContent = check.error ?? check.note ?? ''
    line.classList.toggle('warn', !!check.error)
    el('option-extraVariables')?.setAttribute('aria-invalid', String(!!check.error))
  }
  views.updateChrome()
}
