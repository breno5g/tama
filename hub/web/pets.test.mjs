import assert from 'node:assert/strict'
import { test } from 'node:test'
import { PETS } from './pets.js'

test('every frame of every pet fits the grid', () => {
  for (const [name, pet] of Object.entries(PETS)) {
    for (const mood of ['idle', 'busy', 'nap']) {
      for (const [rows, ms] of pet[mood]) {
        assert.ok(ms > 0)
        assert.equal(rows.length, 16, `${name}, ${mood}`)
        for (const row of rows) assert.match(row, /^[#.:]{16}$/, `${name}, ${mood}`)
      }
    }
  }
})
