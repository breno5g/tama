import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parse, parseInline } from './markdown.js'

test('separates the blocks of a message', () => {
  assert.deepEqual(parse('# T\nintro\nmore\n```js\n# not a title\n\n- x\n```\n---\n> quoted'), [
    { type: 'heading', level: 1, text: 'T' },
    { type: 'paragraph', text: 'intro\nmore' },
    { type: 'code', language: 'js', text: '# not a title\n\n- x' },
    { type: 'rule' },
    { type: 'quote', blocks: [{ type: 'paragraph', text: 'quoted' }] },
  ])
})

test('nests lists and keeps their numbering', () => {
  const [list, after] = parse('3. a\n   - b\n\n   c\n4. d\n\nend')
  assert.equal(list.start, 3)
  assert.deepEqual(list.items[0], [
    { type: 'paragraph', text: 'a' },
    { type: 'list', start: undefined, items: [[{ type: 'paragraph', text: 'b' }]] },
    { type: 'paragraph', text: 'c' },
  ])
  assert.equal(list.items.length, 2)
  assert.deepEqual(after, { type: 'paragraph', text: 'end' })
})

test('reads tables', () => {
  assert.deepEqual(parse('| a | b |\n|---|:-:|\n| 1 | x \\| y |'), [{ type: 'table', head: ['a', 'b'], rows: [['1', 'x | y']] }])
})

test('links only to web addresses', () => {
  assert.deepEqual(parseInline('[x](https://a.b/c) [y](javascript:alert) https://d.e.'), [
    { type: 'link', href: 'https://a.b/c', text: 'x' },
    ' [y](javascript:alert) ',
    { type: 'link', href: 'https://d.e', text: 'https://d.e' },
    '.',
  ])
})

test('leaves symbols that are not marks alone', () => {
  assert.deepEqual(parseInline('2 * 3 * 4, snake_case, `**x**`'), ['2 * 3 * 4, snake_case, ', { type: 'code', text: '**x**' }])
  assert.deepEqual(parseInline('a **b `c`**'), ['a ', { type: 'strong', parts: ['b ', { type: 'code', text: 'c' }] }])
})

test('ends on unfinished input', () => {
  for (const text of ['```', '- ', '|', '| a\n|-', '**', '>', '#', '  x', '- a\n\n']) parse(text)
})

test('shows images of the computer, and only links to those of the web', () => {
  assert.deepEqual(parseInline('![Tela](out/a.png)'), [{ type: 'picture', path: 'out/a.png', text: 'Tela' }])
  assert.equal(parseInline('![Tela](https://a.b/c.png)')[0].type, 'link')
  assert.equal(parseInline('[Tela](out/a.png)')[0].type, 'file')
})

test('opens files, not code that looks like one', () => {
  const file = (path, text = path) => ({ type: 'file', path, text })
  assert.deepEqual(parseInline('see `hub/src/a.rs:12` or [the page](web/app.js) ![shot](/tmp/x.png)'),
    ['see ', file('hub/src/a.rs:12'), ' or ', file('web/app.js', 'the page'), ' ', { type: 'picture', path: '/tmp/x.png', text: 'shot' }])
  for (const code of ['state.writing', 'a.rs()', 'npm test', '//a.rs', 'v1.2', '/etc/hosts']) {
    assert.deepEqual(parseInline(`\`${code}\``), [{ type: 'code', text: code }])
  }
})
