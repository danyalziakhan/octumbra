import { invoke } from '@tauri-apps/api/core'
import { state } from './state'
import { views } from './views'

// A completed, non-legacy preparation for these inputs establishes readiness. So does a game start that
// found nearly everything in the cache.
function preparationPaths(): string {
  const { gameDir, larpExe, dataDir, cacheDir, shaderReplace } = state.config.paths
  return JSON.stringify([gameDir, larpExe, dataDir, cacheDir, shaderReplace])
}

function preparationInputs(profile = state.config.launch.console): string {
  // Both change which pipelines a preparation makes.
  const settings = ['depth_of_field', 'anisotropic_filtering']
  const { launch } = state.config
  // Balanced and Full prepare pipelines for one console (`--console`). Fast has none.
  return JSON.stringify([preparationPaths(), launch.prepareMode, launch.prepareMode === 'fast' ? null : profile,
    ...settings.map(key => state.values[key] ?? state.definitions.get(key)?.startChoice ?? null),
    ...(state.extraVariables?.prepares ? [state.extraVariables.prepares] : [])])
}

let activeInputs: { paths: string; settings: string } | undefined
// Every set of inputs that was prepared. Benchmark variants can use a different console from the current one.
let prepared = new Set<string>()
let launchAfter = false
// The inputs of the running game, taken before anything can be changed.
let gameInputs: string | undefined

function shadersReady(profile?: string): boolean {
  return prepared.has(preparationInputs(profile))
}

function playWhenDone(): boolean {
  return launchAfter
}

function setPlayWhenDone(value: boolean): void {
  launchAfter = value
}

function beginPreparation(): void {
  activeInputs = { paths: preparationPaths(), settings: preparationInputs() }
  prepared.delete(activeInputs.settings)
}

function beginGame(): void {
  gameInputs = preparationInputs()
}

// The program logs this once all pipelines of its startup list are made. What was missing is in the
// cache by then. A first start on an empty cache makes nearly everything itself and does not count.
function noteGameStart(text: string): void {
  if (!gameInputs || !text.includes('pipelines: startup cache reuse')) return
  const inputs = gameInputs
  gameInputs = undefined
  const count = (name: string) => Number(text.match(new RegExp(` ${name}=(\\d+)`))?.[1] ?? NaN)
  const few = (missing: number, found: number) => missing <= found / 100
  const complete = count('loaded_with_blob') >= 10_000 && few(count('made_without'), count('loaded_with_blob')) &&
    few(count('shader_misses'), count('shader_hits')) && count('shader_store_failures') === 0 && count('write_failed') === 0
  if (!complete) return
  markPrepared(inputs)
  views.updateChrome()
}

function markPrepared(inputs: string): void {
  prepared.add(inputs)
  // A failed write only means that the next start does not know about this run.
  if (!state.hardwarePending) {
    void invoke('save_preparation', { config: state.config, driver: driver(), inputs }).catch(() => undefined)
  }
}

// The record lies in the cache folder and names the build and driver, so it goes stale with any of them.
async function loadPreparation(): Promise<void> {
  const paths = preparationPaths()
  const saved = await invoke<string[]>('load_preparation', { config: state.config, driver: driver() }).catch(() => [])
  if (paths !== preparationPaths()) return
  for (const inputs of saved) prepared.add(inputs)
  views.updateChrome()
}

function driver(): string {
  return [state.hardware?.gpu, state.hardware?.driverVersion].join(' ')
}

// Consume the one-shot request even on cancellation, failure or a path change.
function finishPreparation(): boolean {
  const inputs = activeInputs
  activeInputs = undefined
  const requested = launchAfter
  launchAfter = false
  const status = state.process
  if (!inputs || !status || status.active || status.kind !== 'shaders' || status.cancelled ||
      status.failed || state.stopping || state.shaderStats.compatibility ||
      status.message === 'Shader translation finished in compatibility mode') return false
  const { done, total } = state.shaderStats
  if (total != null && (!total || done == null || done < total)) return false
  if (inputs.paths !== preparationPaths()) return false
  if (state.shaderStats.newlyTranslated != null) markPrepared(inputs.settings)
  return requested && state.ready && !state.cacheWrite && (!state.cacheEdit || state.cacheEdit.value === state.config.paths.cacheDir)
}

export { beginGame, beginPreparation, finishPreparation, loadPreparation, noteGameStart, playWhenDone, setPlayWhenDone, shadersReady }
