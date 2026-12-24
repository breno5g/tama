import assert from 'node:assert/strict'
import { test } from 'node:test'

const went = []
globalThis.document = Object.assign(new EventTarget(), { querySelector: () => null, getElementById: () => ({ getAttribute: () => '#/' }) })
globalThis.location = { hash: '#/s/1', replace: place => { location.hash = place } }
globalThis.history = { back: () => went.push('back') }
const { stepBack } = await import('./back.js')

function toggle(dialog, newState) {
  const event = Object.assign(new Event('beforetoggle'), { newState })
  Object.defineProperty(event, 'target', { value: dialog })
  document.dispatchEvent(event)
}
function opens(id) {
  const dialog = { id, localName: 'dialog', requestClose() { went.push(id); toggle(dialog, 'closed') } }
  toggle(dialog, 'open')
}

test('back closes the dialogs from the top, then goes to the list, then leaves the app', () => {
  opens('menu')
  opens('confirm')
  assert.deepEqual([stepBack(false), stepBack(false), went.splice(0)], [true, true, ['confirm', 'menu']])
  assert.equal(stepBack(false), true)
  assert.equal(location.hash, '#/')
  assert.equal(stepBack(true), false)
})

test('back walks the previewed page while there is where to go', () => {
  opens('preview')
  assert.equal(stepBack(true), true)
  stepBack(false)
  assert.deepEqual(went.splice(0), ['back', 'preview'])
})
