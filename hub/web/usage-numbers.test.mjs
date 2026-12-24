import assert from 'node:assert/strict'
import test from 'node:test'
import { runsOutAt, totals } from './usage-numbers.js'

test('sums by day or model, and says when a price is missing', () => {
  const row = (days_ago, model, cost, is_priced = true) => ({ days_ago, model, cost, tokens: 10, is_priced })
  const rows = [row(0, 'a', 1), row(0, 'b', 2), row(1, 'a', 4), row(1, 'c', 0, false)]
  assert.deepEqual(totals(rows, 'days_ago').get(0), { cost: 3, tokens: 20, is_priced: true })
  assert.deepEqual(totals(rows, 'model').get('a'), { cost: 5, tokens: 20, is_priced: true })
  assert.equal(totals(rows, 'days_ago').get(1).is_priced, false)
})

test('tells when the limit ends before it is renewed', () => {
  const at = (used_percentage, elapsed) => runsOutAt({ used_percentage, resets_at: 1000 - elapsed + 5000 }, 1000, 5000)
  assert.equal(at(50, 250), 5250)
  assert.equal(at(50, 500), undefined)
  assert.equal(at(20, 500), undefined)
  assert.equal(at(30, 10), undefined, 'too early')
  assert.equal(at(100, 500), undefined, 'already over')
})
