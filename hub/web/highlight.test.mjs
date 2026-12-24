import assert from 'node:assert/strict'
import { test } from 'node:test'
import { highlight } from './highlight.js'

test('colours by language, and keeps every character', () => {
  assert.deepEqual(highlight('let a = "x // y" // b', 'js'), [[['keyword', 'let'], ' a = ', ['text', '"x // y"'], ' ', ['comment', '// b']]])
  assert.deepEqual(highlight("fn a<'b>(c: 'x')", 'rs'), [[['keyword', 'fn'], " a<'b>(c: ", ['text', "'x'"], ')']])
  assert.deepEqual(highlight('echo $# 1 # c', 'sh'), [['echo $# ', ['number', '1'], ' ', ['comment', '# c']]])
  assert.deepEqual(highlight('/* a\nb */', 'css'), [[['comment', '/* a']], [['comment', 'b */']]])
  assert.deepEqual(highlight('if x', 'txt'), [['if x']])
  const code = 'const a = `\n${b}`\n\n/* c'
  assert.equal(highlight(code, 'ts').map(line => line.map(part => typeof part === 'string' ? part : part[1]).join('')).join('\n'), code)
})
