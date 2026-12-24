import assert from 'node:assert/strict'
import { test } from 'node:test'
import { changedLines, did, doing, proposal, shortPath, sumUp } from './describe.js'

const ask = (tool_name, tool_input) => proposal({ tool_name, tool_input, cwd: '/work/shop' })
const signed = lines => lines.map(({ sign, text }) => sign + text)

test('shows an edit as its changed lines, with the path seen from the project', () => {
  const edit = ask('Edit', { file_path: '/work/shop/src/total.js', old_string: 'a\nb\nc', new_string: 'a\nB\nB2\nc', replace_all: false })
  assert.deepEqual(edit.title, ['Editar ', 'src/total.js', '?'])
  assert.deepEqual(signed(edit.lines), [' a', '-b', '+B', '+B2', ' c'])
  assert.deepEqual(edit.rest, [])
})

test('keeps every line of what changes', () => {
  assert.deepEqual(signed(changedLines('a\na', 'a')), [' a', '-a'])
  assert.deepEqual(signed(changedLines('', 'x\ny\n')), ['+x', '+y', '+'])
  assert.deepEqual(signed(changedLines('x', '')), ['-x'])
  assert.deepEqual(signed(changedLines('a\n', 'a')), [' a', '-'])
})

test('never leaves out part of a request', () => {
  const bash = ask('Bash', { command: 'ls', description: 'List', dangerouslyDisableSandbox: true })
  assert.equal(bash.text, 'ls')
  assert.deepEqual(bash.rest, [['dangerouslyDisableSandbox', 'true']])
  assert.deepEqual(ask('mcp__jira__search', { query: 'x', limit: 5 }).rest, [['query', 'x'], ['limit', '5']])
  // Not in the shape expected: listed as it came.
  assert.deepEqual(ask('Edit', { file_path: '/a', new_string: 1 }).rest, [['file path', '/a'], ['new string', '1']])
  assert.deepEqual(ask('Read', { file_path: '/work/shop/a', offset: 2 }).rest, [['offset', '2']])
})

test('shows the whole path of what is outside the project', () => {
  assert.equal(shortPath('/work/shop-old/a', '/work/shop'), '/work/shop-old/a')
  assert.equal(shortPath('/work/shop/../../etc/passwd', '/work/shop'), '/work/shop/../../etc/passwd')
})

test('sums up what was done', () => {
  assert.equal(sumUp(['Read', 'Read', 'Bash', 'Glob']), 'Leu 2 arquivos, rodou 1 comando e fez 1 busca')
  assert.equal(sumUp(['mcp__jira__search', 'mcp__jira__search']), 'Usou search (jira) 2 vezes')
  assert.equal(doing('Write', 'a.js'), 'Editando a.js')
  assert.equal(did('Bash', 'npm test'), 'Rodou npm test')
  assert.equal(did('Bash', 'cd ~/shop && npm test'), 'Rodou npm test')
  assert.equal(did('Bash', 'cd ~/shop'), 'Rodou cd ~/shop')
})
