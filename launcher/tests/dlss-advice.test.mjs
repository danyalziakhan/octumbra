import assert from 'node:assert/strict'
import test from 'node:test'
import { demandingPreset, suggestInt8 } from '../src/dlss-advice.ts'

const launch = (dlssPreset, dlssInt8 = 'off') => ({ dlssPreset, dlssInt8 })

test('RR INT8 is suggested only for Ray Reconstruction on an RTX 20 or 30 that has it off', () => {
  const off = { rrInt8: 'off' }
  assert.ok(suggestInt8(off, { arch: 'ampere' }, 'on'))
  assert.ok(suggestInt8(off, { arch: 'turing' }, 'on'))
  assert.ok(!suggestInt8({ rrInt8: 'auto' }, { arch: 'ampere' }, 'on'))
  assert.ok(!suggestInt8(off, { arch: 'ada' }, 'on'))
  assert.ok(!suggestInt8(off, { arch: 'ampere' }, 'default'))
  assert.ok(!suggestInt8(off, undefined, 'on'))
})

test('a demanding DLSS model is named at the setting that chose it, on older RTX cards only', () => {
  const hw = { arch: 'ampere' }
  assert.deepEqual(demandingPreset(launch('M'), hw, 'dlss', 'off'), { key: 'dlssPreset', preset: 'M' })
  assert.deepEqual(demandingPreset(launch('K', 'l-perf'), hw, 'default', 'off'), { key: 'dlssInt8', preset: 'L' })
  assert.equal(demandingPreset(launch('K'), hw, 'dlss', 'off'), undefined)
  assert.equal(demandingPreset(launch('M'), hw, 'dlss', 'on'), undefined)
  assert.equal(demandingPreset(launch('M'), hw, 'fsr', 'off'), undefined)
  assert.equal(demandingPreset(launch('M'), { arch: 'ada' }, 'dlss', 'off'), undefined)
})
