// Turns the output of `tmux capture-pane -e` into styled pieces of text.

const BASIC = ['#3b3b3b', '#f0716b', '#7bc275', '#e0b35c', '#6ca9f0', '#c98be0', '#5cc4c4', '#d4d4d4',
  '#7a7a7a', '#ff948f', '#9ee097', '#ffd280', '#92c4ff', '#e3adf5', '#86e5e5', '#ffffff']
const CUBE = [0, 95, 135, 175, 215, 255]
// Boxes that programs draw with the old line-drawing character set.
const LINES = { l: '┌', q: '─', k: '┐', x: '│', j: '┘', m: '└', n: '┼', t: '├', u: '┤', v: '┴', w: '┬', a: '▒', '~': '·', '`': '◆' }
const TOKEN = /\x1b\[([\d;:]*)m|\x1b\]8;[^;]*;(.*?)(?:\x1b\\|\x07)|([\x0e\x0f])|([^\x1b\x0e\x0f]+)|[^]/g

function palette(index) {
  if (index < 16) return BASIC[index]
  if (index >= 232) return `rgb(${Array(3).fill(8 + (index - 232) * 10).join()})`
  const cube = index - 16
  return `rgb(${[Math.floor(cube / 36), Math.floor(cube / 6) % 6, cube % 6].map(level => CUBE[level]).join()})`
}

const FLAGS = { 1: 'bold', 2: 'dim', 3: 'italic', 4: 'underline', 7: 'inverse', 9: 'strike' }

function applyCodes(style, codes) {
  let next = { ...style }
  const queue = (codes || '0').split(/[;:]/).map(Number)
  while (queue.length) {
    const code = queue.shift()
    if (code === 0) next = {}
    else if (code === 22) next = { ...next, bold: false, dim: false }
    else if (FLAGS[code]) next[FLAGS[code]] = true
    else if (FLAGS[code - 20]) next[FLAGS[code - 20]] = false
    else if (code === 38 || code === 48) {
      const color = queue.shift() === 5 ? palette(queue.shift()) : `rgb(${queue.splice(0, 3).join()})`
      next[code === 38 ? 'color' : 'background'] = color
    }
    else if (code === 39) next.color = undefined
    else if (code === 49) next.background = undefined
    else if (code >= 30 && code <= 37) next.color = palette(code - 30)
    else if (code >= 40 && code <= 47) next.background = palette(code - 40)
    else if (code >= 90 && code <= 97) next.color = palette(code - 82)
    else if (code >= 100 && code <= 107) next.background = palette(code - 92)
  }
  return next
}

/** Returns, for each line, its pieces `{ text, style, link }`. */
export function parseLines(lines) {
  let style = {}
  let link
  let isDrawing = false
  return lines.map(line => {
    const pieces = []
    for (const [, codes, url, charset, text] of line.matchAll(TOKEN)) {
      if (codes !== undefined) style = applyCodes(style, codes)
      else if (url !== undefined) link = url || undefined
      else if (charset) isDrawing = charset === '\x0e'
      else if (text) pieces.push({ text: isDrawing ? text.replace(/[a-z~`]/g, char => LINES[char] ?? char) : text, style, link })
    }
    return pieces
  })
}

const WIDE = /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1faff}]/u
const MARK = /\p{Mark}|\u200d/u
const cells = char => MARK.test(char) ? 0 : WIDE.test(char) ? 2 : 1

/** Splits the pieces of a line so that the cell under the cursor is one of its own. */
export function withCursor(pieces, column) {
  let at = 0
  let isPlaced = false
  const split = pieces.flatMap(piece => {
    if (isPlaced) return [piece]
    const chars = [...piece.text]
    const index = chars.findIndex(char => (at += cells(char)) > column)
    if (index === -1) return [piece]
    isPlaced = true
    return [
      { ...piece, text: chars.slice(0, index).join('') },
      { ...piece, text: chars[index], isCursor: true },
      { ...piece, text: chars.slice(index + 1).join('') },
    ].filter(part => part.text)
  })
  if (isPlaced) return split
  // The cursor is past the end of what is written.
  const gap = ' '.repeat(column - at)
  return [...split, ...(gap ? [{ text: gap, style: {} }] : []), { text: ' ', style: {}, isCursor: true }]
}
