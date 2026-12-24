import assert from 'node:assert/strict'
import { test } from 'node:test'
import { fixWords, parseWords } from './words.js'

test('changes only whole words, whatever is in them', () => {
  const words = parseWords('clode = Claude\n\nsem par\ncê mais mais = C++\ncusto = $&')
  assert.equal(words.length, 3)
  assert.equal(fixWords('O Clode usa cê mais mais, clodes não', words), 'O Claude usa C++, clodes não')
  assert.equal(fixWords('custo', words), '$&')
})
