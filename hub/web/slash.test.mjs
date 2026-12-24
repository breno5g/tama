import assert from 'node:assert/strict'
import { test } from 'node:test'
import { matching, typedCommand } from './slash.js'

test('sees a command only while it is the whole message', () => {
  assert.equal(typedCommand('/'), '')
  assert.equal(typedCommand('/com'), 'com')
  for (const message of ['', 'a /com', '/compact now', '/home/me', '/com\n']) assert.equal(typedCommand(message), undefined, message)
})

test('puts first the names that start with what was typed', () => {
  const named = (...names) => names.map(name => ({ name }))
  const names = (commands, typed) => matching(commands, typed).map(({ name }) => name)
  assert.deepEqual(names(named('recraft', 'craft:craft-states', 'craft'), 'Craft'), ['craft:craft-states', 'craft', 'recraft'])
  assert.deepEqual(names(named('security-review', 'preview', 'review'), 'review'), ['review', 'security-review', 'preview'])
  assert.deepEqual(names(named('a', 'b'), ''), ['a', 'b'])
  assert.deepEqual(matching([{ name: 'init', description: 'x' }, { name: 'init', description: 'mine' }], 'in'), [{ name: 'init', description: 'mine' }])
})
