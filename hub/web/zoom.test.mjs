import assert from 'node:assert/strict'
import { test } from 'node:test'
import { scrollFor, sizeAt } from './zoom.js'

const room = { width: 400, height: 800 }
const wide = { width: 800, height: 400 }

test('fits the picture, then grows only the side that needs more room', () => {
  assert.deepEqual(sizeAt(1, room, wide), { width: 400, height: 200, box: { width: 400, height: 800 } })
  assert.deepEqual(sizeAt(3, room, wide), { width: 1200, height: 600, box: { width: 1200, height: 800 } })
})

test('keeps under the fingers what was there, also while they move', () => {
  const [before, after] = [[400, 400], [1200, 1200]]
  assert.equal(scrollFor({ scroll: 0, from: 100, to: 100 }, before, after), 200)
  assert.equal(scrollFor({ scroll: 0, from: 100, to: 150 }, before, after), 150)
  // Along the side with room to spare the picture stays centred.
  assert.equal(scrollFor({ scroll: 0, from: 400, to: 400 }, [200, 800], [600, 800]), 0)
})
