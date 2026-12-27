import assert from 'node:assert/strict'
import { registerHooks } from 'node:module'
import test from 'node:test'

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.endsWith('.css')) return { url: 'data:text/javascript,', shortCircuit: true }
    return next(/^\.(?!.*\.(ts|js|json)$)/.test(specifier) ? specifier + '.ts' : specifier, context)
  },
})
const calls = []
globalThis.window = { __TAURI_INTERNALS__: { invoke: (command, args) =>
  new Promise(resolve => calls.push({ command, args, resolve })) } }
globalThis.document = { getElementById: () => null }
const { state } = await import('../src/state.ts')
const { connectViews } = await import('../src/views.ts')
const { renderFieldByKey } = await import('../src/render.ts')
const { checkExtraVariables } = await import('../src/extra-variables.ts')
let updates = 0
connectViews({ updateChrome() { updates++ } })

function setup(extraVariables) {
  state.boot = { defaultLaunch: { extraVariables: '' } }
  state.config = { paths: {}, launch: { extraVariables } }
  state.extraVariables = undefined
  updates = 0
  calls.length = 0
}

test('an answer for older text never replaces the one for what is typed now', async () => {
  setup('LARP_CORES')
  const first = checkExtraVariables()
  state.config.launch.extraVariables = 'LARP_CORES=free'
  const second = checkExtraVariables()
  assert.deepEqual(calls.map(call => [call.command, call.args]), [
    ['check_extra_variables', { text: 'LARP_CORES' }], ['check_extra_variables', { text: 'LARP_CORES=free' }],
  ])
  const good = { error: null, note: null, prepares: '' }
  calls[1].resolve(good)
  await second
  calls[0].resolve({ error: 'needs a value', note: null, prepares: '' })
  await first
  assert.deepEqual(state.extraVariables, good)
  assert.equal(updates, 1)
})

test('the row keeps a wrong text and says what is wrong with it', () => {
  setup('LARP_"X"')
  state.extraVariables = { error: 'Wrong <name>', note: null, prepares: '' }
  const wrong = renderFieldByKey('extraVariables')
  assert.match(wrong, /value="LARP_&quot;X&quot;"/)
  assert.match(wrong, /aria-invalid="true"/)
  assert.match(wrong, /class="path-state-inline warn"[^>]*>Wrong &lt;name&gt;</)
  state.extraVariables = { error: null, note: 'Every shader', prepares: 'LARP_X=1' }
  const noted = renderFieldByKey('extraVariables')
  assert.match(noted, /aria-invalid="false"/)
  assert.match(noted, />Every shader</)
  assert.doesNotMatch(noted, /inline warn/)
})
