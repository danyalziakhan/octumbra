import assert from 'node:assert/strict'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'

function fixture(names, app) {
  const handlers = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
  assert.equal(handlers.length, names.length)
  runInNewContext(launcherScript(handlers.map(node => node.getText().replace(/^export /, '')).join('\n')), app)
  return app
}

test('Ctrl/Cmd+F and K switch from System and focus search before ordinary row shortcuts', () => {
  const events = {}
  const search = { focus() { app.focused = true } }
  const app = fixture(['wireEvents'], {
    app: { addEventListener() {} }, document: { addEventListener(key, handler) { events[key] = handler } },
    window: { addEventListener() {}, setInterval() {} }, Element: class {},
    navigate: () => false, handleSettingsShortcut: () => false,
    selectTab(tab) { app.tab = tab }, drawSettingsTabContent() {},
    el: id => id === 'setting-search' && app.tab === 'Settings' ? search : null,
  })
  app.wireEvents()
  for (const modifier of ['ctrlKey', 'metaKey']) {
    for (const key of ['f', 'F', 'k']) {
      app.focused = false
      app.tab = 'System'
      let prevented = false
      events.keydown({ key, [modifier]: true, preventDefault() { prevented = true } })
      assert.ok(prevented && app.focused)
    }
  }
})

test('changing or clearing a filter resets both scroll containers after redraw', async () => {
  const elements = { canvas: {}, 'settings-scroll': {} }
  const app = fixture(['runAction', 'redrawFilteredSettings'], {
    el: id => elements[id],
    drawSettingsTabContent() {
      elements.canvas.scrollTop = 14
      elements['settings-scroll'].scrollTop = 620
    },
  })
  for (const action of ['changed-filter', 'clear-search']) {
    await app.runAction(action)
    assert.equal(elements.canvas.scrollTop, 0)
    assert.equal(elements['settings-scroll'].scrollTop, 0)
  }
})
