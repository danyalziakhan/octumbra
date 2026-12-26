import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'

const css = file => readFileSync(new URL('../src/' + file, import.meta.url), 'utf8')
const rgb = hex => hex.match(/[a-f0-9]{2}/gi).map(pair => parseInt(pair, 16) / 255)
const mix = (a, b, weight) => a.map((channel, i) => channel * weight + b[i] * (1 - weight))

function luminance(rgb) {
  const [r, g, b] = rgb.map(c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function readable(label, foreground, background) {
  const a = luminance(foreground)
  const b = luminance(background)
  const contrast = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
  assert.ok(contrast >= 4.5, label + ' contrast ' + contrast.toFixed(2))
}

test('Dark and Light keep descriptions and warnings readable on their actual surfaces', () => {
  const themes = css('theme.css')
  assert.deepEqual([...themes.matchAll(/data-theme="(\w+)"/g)].map(m => m[1]), ['dark', 'light'])
  const names = {}
  for (const id of ['dark', 'light']) {
    const rules = themes.split(`[data-theme="${id}"] {`)[1].split('}')[0]
    assert.ok(rules.includes(`color-scheme: ${id};`), id)
    const tokens = Object.fromEntries([...rules.matchAll(/--([\w-]+): (#[0-9a-f]{6});/g)].map(m => [m[1], m[2]]))
    names[id] = Object.keys(tokens).sort()
    readable(id + ' accent text', rgb(tokens['accent-fg']), rgb(tokens.accent))
    for (const surface of ['bg', 'bg-elevated', 'surface', 'surface-hover']) {
      for (const text of ['fg', 'fg-muted']) {
        readable(id + ' ' + text + ' on ' + surface, rgb(tokens[text]), rgb(tokens[surface]))
      }
    }
    const page = mix(rgb(tokens['bg-elevated']), rgb(tokens.surface), 0.82)
    const warn = rgb(tokens.warn)
    readable(id + ' page', rgb(tokens['fg-muted']), page)
    readable(id + ' experimental', warn, mix(warn, page, 0.09))
    // Log rows sit on the background, and on the surface under the pointer.
    for (const surface of ['bg', 'surface']) {
      readable(id + ' log warning on ' + surface, warn, rgb(tokens[surface]))
      readable(id + ' log error on ' + surface, rgb(tokens.danger), rgb(tokens[surface]))
    }
  }
  assert.ok(names.dark.length > 10)
  assert.deepEqual(names.dark, names.light)
})
