import assert from 'node:assert/strict'
import { test } from 'node:test'
import { watchGestures } from './gestures.js'

globalThis.document = { hasFocus: () => true }

/** A box with fingers on it. `touch` puts them at the first places, moves them to the last ones and lifts them. */
function touched(t, most) {
  t.mock.timers.enable({ apis: ['setTimeout'] })
  const box = Object.assign(new EventTarget(), { scrollTop: 0, scrollLeft: 0, scrollWidth: 100, clientWidth: 100 })
  const heard = []
  let now = 0
  const isTapHere = () => true
  watchGestures(box, {
    most: () => most, isTapHere, onTaps: count => heard.push(count), onSwipeDown: () => heard.push('down'),
    onSwipe: (fingers, step) => heard.push([fingers, step]), onPinch() {}, onPinchEnd: () => heard.push('pinch'),
  })
  const pass = ms => { now += ms; t.mock.timers.tick(ms) }
  const send = (type, touches) => {
    const event = Object.assign(new Event(type, { cancelable: true }), { touches: touches.map(([clientX, clientY]) => ({ clientX, clientY })) })
    Object.defineProperty(event, 'timeStamp', { value: now })
    box.dispatchEvent(event)
  }
  const touch = (from, to = from, { ms = 50, during } = {}) => {
    send('touchstart', from)
    send('touchmove', to)
    during?.()
    pass(ms)
    send('touchend', [])
  }
  return { box, heard, pass, touch }
}

test('a tap waits for the next only while more would mean something', t => {
  const { heard, pass, touch } = touched(t, 2)
  touch([[5, 5]])
  assert.deepEqual(heard, [])
  pass(300)
  assert.deepEqual(heard, [1])
  touch([[5, 5]])
  touch([[6, 6]])
  assert.deepEqual(heard, [1, 2])
  pass(300)
  assert.deepEqual(heard, [1, 2])
})

test('counts three, and tells one at once when it is all there is', t => {
  const three = touched(t, 3)
  for (let i = 0; i < 3; i++) three.touch([[5, 5]])
  assert.deepEqual(three.heard, [3])
  t.mock.timers.reset()
  const one = touched(t, 1)
  one.touch([[5, 5]])
  assert.deepEqual(one.heard, [1])
})

test('holding, scrolling and stopping a scroll are not taps', t => {
  const { box, heard, pass, touch } = touched(t, 1)
  touch([[5, 5]], undefined, { ms: 600 })
  touch([[5, 200]], [[5, 20]], { during: () => { box.scrollTop = 180 } })
  touch([[5, 5]])
  pass(300)
  assert.deepEqual(heard, [])
  touch([[5, 5]])
  assert.deepEqual(heard, [1])
})

test('two fingers down are not a swipe, a pinch nor a tap', t => {
  const { heard, pass, touch } = touched(t, 1)
  touch([[20, 10], [80, 10]], [[22, 130], [82, 130]])
  touch([[10, 10], [60, 10]], [[150, 15], [200, 15]])
  touch([[20, 200], [80, 200]], [[20, 20], [80, 20]])
  pass(300)
  assert.deepEqual(heard, ['down', [2, -1]])
})
