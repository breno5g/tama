import assert from 'node:assert/strict'
import { test } from 'node:test'
import { parseDiff, quoteLine } from './diff.js'

const DIFF = `diff --git a/src/a b.rs b/src/a b.rs
index 1..2 100644
--- a/src/a b.rs
+++ b/src/a b.rs
@@ -4,3 +4,3 @@ fn main() {
 same
--- was a comment
+++ is a sum
 end
\\ No newline at end of file
diff --git a/x.png b/x.png
Binary files a/x.png and b/x.png differ
`

test('numbers the lines of each file', () => {
  const [code, image] = parseDiff(DIFF)
  assert.equal(code.path, 'src/a b.rs')
  assert.deepEqual(code.lines, [
    { kind: 'hunk', text: 'linha 4 · fn main() {' },
    { kind: 'same', text: 'same', number: 4 },
    { kind: 'removed', text: '-- was a comment', number: 5 },
    { kind: 'added', text: '++ is a sum', number: 5 },
    { kind: 'same', text: 'end', number: 6 },
  ])
  assert.deepEqual([image.path, image.lines[0].text], ['x.png', 'Arquivo binário'])
})

test('quotes the line that a comment is about', () => {
  const [, , removed, added] = parseDiff(DIFF)[0].lines
  assert.equal(quoteLine('a.rs', added, 'why?'), 'a.rs:5\n> +++ is a sum\nwhy?')
  assert.equal(quoteLine('a.rs', removed, 'keep'), 'a.rs:5 (linha removida)\n> --- was a comment\nkeep')
})
