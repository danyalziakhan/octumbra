import type { Hardware, LaunchOptions } from './types'

export function olderRtx(hw: Hardware | undefined): boolean {
  return hw?.arch === 'turing' || hw?.arch === 'ampere'
}

// RTX 20 and 30 cards run the standard Ray Reconstruction model slowly.
export function suggestInt8(launch: LaunchOptions, hw: Hardware | undefined, rayReconstruction: string): boolean {
  return launch.rrInt8 === 'off' && rayReconstruction === 'on' && olderRtx(hw)
}

// Ray Reconstruction uses its own model. A forced INT8 model takes precedence over the preset.
export function demandingPreset(launch: LaunchOptions, hw: Hardware | undefined, upscaler: string, rayReconstruction: string) {
  if (!olderRtx(hw) || !['default', 'dlss'].includes(upscaler) || rayReconstruction === 'on') return
  const int8 = /^([ml])-/.exec(launch.dlssInt8)?.[1].toUpperCase()
  const preset = int8 ?? launch.dlssPreset
  if (preset === 'M' || preset === 'L') return { key: int8 ? 'dlssInt8' : 'dlssPreset', preset }
}
