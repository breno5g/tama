import assert from 'node:assert/strict'
import { test } from 'node:test'
import { queueAfter } from './queue.js'

const after = (...entries) => entries.reduce((queue, [operation, text]) => queueAfter(queue, { operation, text }), [])

test('knows what still waits for Claude', () => {
  assert.deepEqual(after(['enqueue', 'a'], ['enqueue', 'b'], ['dequeue']), ['b'])
  assert.deepEqual(after(['enqueue', 'a'], ['enqueue', 'b'], ['enqueue', 'b'], ['remove', 'b']), ['a', 'b'])
  assert.deepEqual(after(['enqueue', 'a'], ['remove', 'not there']), ['a'])
  assert.deepEqual(after(['enqueue', 'a'], ['popAll']), [])
  assert.deepEqual(after(['dequeue'], ['enqueue', 'a']), ['a'])
})
