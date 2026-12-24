import assert from 'node:assert/strict'
import { test } from 'node:test'
import { picturesOf } from './pictures.js'

const linkedIn = text => [...text.matchAll(/!\[(.*?)\]\((.*?)\)/g)].map(([, text, path]) => ({ path, text }))
const isPicture = show => show.endsWith('.png')

test('lists the pictures of a conversation, the latest first, and tells the repeated ones apart', () => {
  const found = picturesOf([
    { from: 0, entry: { kind: 'user', text: 'look\n@/up/shot.jpg and @/up/notes.txt' } },
    { from: 0, entry: { kind: 'assistant', text: '![One](/a.png) ![](/b.png)' } },
    { from: 9, entry: { kind: 'result', shown: [{ show: '/c.png', text: 'Shown' }, { show: 'http://localhost:1', text: 'Page' }] } },
    { from: 9, entry: { kind: 'image', at: 12, index: 1, tool_id: 't' } },
    { from: 9, entry: { kind: 'assistant', text: '![Again](/a.png)' } },
  ], linkedIn, isPicture)
  assert.deepEqual(found.map(({ kind, key, title, from, later }) => [kind, key, title, from, later]), [
    ['claude', '/a.png', 'Again', 9, 0],
    ['tool', '12-1', 'Imagem da ferramenta', 9, 0],
    ['claude', '/c.png', 'Shown', 9, 0],
    ['claude', '/b.png', 'b.png', 0, 0],
    ['claude', '/a.png', 'One', 0, 1],
    ['sent', '/up/shot.jpg', 'shot.jpg', 0, 0],
  ])
})
