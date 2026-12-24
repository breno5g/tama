import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parseLines, withCursor } from './ansi.js'

test('keeps a style until it is changed, also on the next line', () => {
  const [first, second] = parseLines(['a\x1b[1;38;5;196mb', 'c\x1b[22;39md\x1b[0m'])
  assert.deepEqual(first, [{ text: 'a', style: {}, link: undefined }, { text: 'b', style: { bold: true, color: 'rgb(255,0,0)' }, link: undefined }])
  assert.equal(second[0].style.bold, true)
  assert.deepEqual([second[1].style.bold, second[1].style.color], [false, undefined])
})

test('reads every kind of colour', () => {
  const styleOf = codes => parseLines([`\x1b[${codes}mx`])[0][0].style
  assert.equal(styleOf('38;2;1;2;3').color, 'rgb(1,2,3)')
  assert.equal(styleOf('48;5;232').background, 'rgb(8,8,8)')
  assert.equal(styleOf('91').color, styleOf('38;5;9').color)
  assert.equal(styleOf('7').inverse, true)
})

test('reads links and drawn boxes, and hides other codes', () => {
  assert.deepEqual(parseLines(['\x1b]8;;https://a.b\x1b\\hi\x1b]8;;\x1b\\ \x0elqk\x0f q'])[0].map(({ text, link }) => [text, link]),
    [['hi', 'https://a.b'], [' ', undefined], ['┌─┐', undefined], [' q', undefined]])
})

test('puts the cursor on its cell, counting wide characters', () => {
  const at = (text, column) => withCursor([{ text, style: {} }], column).map(({ text, isCursor }) => isCursor ? `[${text}]` : text).join('')
  assert.equal(at('abc', 1), 'a[b]c')
  assert.equal(at('日本x', 4), '日本[x]')
  assert.equal(at('ab', 4), 'ab  [ ]')
  assert.equal(at('', 0), '[ ]')
})
