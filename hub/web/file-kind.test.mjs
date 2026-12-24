import assert from 'node:assert/strict'
import { test } from 'node:test'
import { kindOf } from './file-kind.js'

test('tells what a file is for by its extension', () => {
  assert.deepEqual(kindOf('total.test.JS'), { letters: 'JS', kind: 'code' })
  assert.deepEqual(kindOf('App.svelte'), { letters: 'SVEL', kind: 'code' })
  assert.deepEqual(kindOf('backup.zip'), { letters: 'ZIP', kind: 'other' })
  for (const name of ['Makefile', '.gitignore', 'fim.', 'a.b c']) assert.deepEqual(kindOf(name), { letters: '', kind: 'other' }, name)
})
