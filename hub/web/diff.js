const KIND = { '+': 'added', '-': 'removed', ' ': 'same' }

/**
 * Reads the output of `git diff`: one `{ path, lines }` per file, where each
 * line has the number it has in the new file or, when removed, in the old one.
 */
export function parseDiff(text) {
  const files = []
  let file
  let [old, now] = [0, 0]
  // Inside a hunk, "--- x" and "+++ x" are lines of the file, not headers.
  let [oldLeft, nowLeft] = [0, 0]
  for (const line of text.split('\n')) {
    const isInHunk = oldLeft > 0 || nowLeft > 0
    if (!isInHunk && line.startsWith('diff --git ')) {
      file = { path: line.slice(line.lastIndexOf(' b/') + 3).replace(/"$/, ''), lines: [] }
      files.push(file)
      continue
    }
    if (!file) continue
    const hunk = !isInHunk && line.match(/^@@+ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@+(.*)/)
    if (hunk) {
      const [, oldStart, oldCount = 1, start, count = 1, context] = hunk
      ;[old, now, oldLeft, nowLeft] = [oldStart, start, oldCount, count].map(Number)
      file.lines.push({ kind: 'hunk', text: `linha ${Number(start) || oldStart}${context && ` ·${context}`}` })
    } else if (isInHunk && KIND[line[0]]) {
      const kind = KIND[line[0]]
      file.lines.push({ kind, text: line.slice(1), number: kind === 'removed' ? old : now })
      if (kind !== 'added') [old, oldLeft] = [old + 1, oldLeft - 1]
      if (kind !== 'removed') [now, nowLeft] = [now + 1, nowLeft - 1]
    } else if (line.startsWith('Binary files')) {
      file.lines.push({ kind: 'hunk', text: 'Arquivo binário' })
    }
  }
  return files
}

/** The comment as it goes in the message to Claude. */
export function quoteLine(path, { kind, text, number }, comment) {
  const sign = { added: '+', removed: '-' }[kind] ?? ' '
  return `${path}:${number}${kind === 'removed' ? ' (linha removida)' : ''}\n> ${sign}${text}\n${comment}`
}
