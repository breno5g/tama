import assert from 'node:assert/strict'
import test from 'node:test'
import { swipe } from './gestures.js'
import { keyFrom, parseKeys } from './shortcut.js'

test('reads a sequence of keys, in the ways people write them', () => {
  assert.deepEqual(parseKeys('C-x, Ctrl+S ^c'), [{ key: 'C-x' }, { key: 'C-s' }, { key: 'C-c' }])
  assert.deepEqual(parseKeys('Esc g G Shift+a'), [{ key: 'Escape' }, { text: 'g' }, { text: 'G' }, { text: 'A' }])
  assert.deepEqual(parseKeys('shift+alt+ctrl+up s-tab'), [{ key: 'C-M-S-Up' }, { key: 'BTab' }])
  for (const wrong of ['', ' , ', 'Ctrl+', 'nada', 'C-;', 'é']) assert.equal(parseKeys(wrong), undefined, wrong)
})

test('takes only a clear sideways movement as a swipe', () => {
  assert.equal(swipe({ x: 200, y: 50 }, { x: 80, y: 70 }), 1)
  assert.equal(swipe({ x: 80, y: 50 }, { x: 200, y: 50 }), -1)
  assert.equal(swipe({ x: 80, y: 50 }, { x: 120, y: 50 }), 0)
  assert.equal(swipe({ x: 80, y: 50 }, { x: 200, y: 160 }), 0)
})

test('sends a real keyboard to the terminal, with Alt as Meta', () => {
  const key = (name, held = {}) => keyFrom({ key: name, ...held })
  assert.deepEqual(key('a'), { text: 'a' })
  assert.deepEqual(key('C', { ctrlKey: true }), { key: 'C-c' })
  assert.deepEqual(key('x', { altKey: true }), { key: 'M-x' })
  assert.deepEqual(key('Tab', { shiftKey: true }), { key: 'BTab' })
  assert.deepEqual(key('ArrowUp', { ctrlKey: true, shiftKey: true }), { key: 'C-S-Up' })
  assert.deepEqual(key('@', { ctrlKey: true, altKey: true, isAltGraph: true }), { text: '@' })
  for (const other of ['Shift', 'Unidentified', 'F13']) assert.equal(key(other), undefined)
})
