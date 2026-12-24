import assert from 'node:assert/strict'
import { test } from 'node:test'
import { highlight, highlightDiff } from './highlight.js'

test('colours by language, and keeps every character', () => {
  assert.deepEqual(highlight('let a = "x // y" // b', 'js'), [[['keyword', 'let'], ' a = ', ['text', '"x // y"'], ' ', ['comment', '// b']]])
  assert.deepEqual(highlight("fn a<'b>(c: 'x')", 'rs'), [[['keyword', 'fn'], " a<'b>(c: ", ['text', "'x'"], ')']])
  assert.deepEqual(highlight('echo $# 1 # c', 'sh'), [['echo $# ', ['number', '1'], ' ', ['comment', '# c']]])
  assert.deepEqual(highlight('/* a\nb */', 'css'), [[['comment', '/* a']], [['comment', 'b */']]])
  assert.deepEqual(highlight('if x', 'txt'), [['if x']])
  const code = 'const a = `\n${b}`\n\n/* c'
  assert.equal(highlight(code, 'ts').map(line => line.map(part => typeof part === 'string' ? part : part[1]).join('')).join('\n'), code)
})

test('colours both sides of a diff, each as a whole', () => {
  const line = (sign, text) => ({ sign, text })
  const lines = [line('@', 'if 1'), line(' ', '/* a'), line('-', 'old */'), line('+', 'new'), line(' ', 'let b */'), line('@', 'x'), line('+', 'let')]
  assert.deepEqual(highlightDiff(lines, 'src/a.js'), [
    ['if 1'], [['comment', '/* a']], [['comment', 'old */']], [['comment', 'new']], [['comment', 'let b */']], ['x'], [['keyword', 'let']],
  ])
  assert.deepEqual(highlightDiff([line('+', 'let')], 'notas'), [['let']])
  assert.deepEqual(highlightDiff([], 'a.js'), [])
})
