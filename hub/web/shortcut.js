const NAMES = {
  esc: 'Escape', escape: 'Escape', enter: 'Enter', tab: 'Tab', espaço: 'Space', espaco: 'Space', space: 'Space',
  backspace: 'BSpace', apagar: 'BSpace', del: 'DC', delete: 'DC', home: 'Home', end: 'End',
  pgup: 'PPage', pgdn: 'NPage', up: 'Up', down: 'Down', left: 'Left', right: 'Right', '↑': 'Up', '↓': 'Down', '←': 'Left', '→': 'Right',
}
const MODIFIERS = [['C-', /^(?:c-|ctrl[+-]|\^(?=.))/i], ['M-', /^(?:m-|alt[+-])/i], ['S-', /^(?:s-|shift[+-])/i]]

function parseKey(typed) {
  let rest = typed
  const held = new Set()
  for (let found = true; found;) {
    found = MODIFIERS.find(([prefix, pattern]) => !held.has(prefix) && pattern.test(rest))
    if (found) {
      held.add(found[0])
      rest = rest.replace(found[1], '')
    }
  }
  const prefix = MODIFIERS.map(([name]) => name).filter(name => held.has(name)).join('')
  const name = NAMES[rest.toLowerCase()]
  if (name) return { key: prefix + name === 'S-Tab' ? 'BTab' : prefix + name }
  if (!/^[!-~]$/.test(rest)) return undefined
  if (!prefix) return { text: rest }
  if (prefix === 'S-') return { text: rest.toUpperCase() }
  // tmux cannot press it.
  if (rest === ';') return undefined
  return { key: prefix + (held.has('C-') ? rest.toLowerCase() : rest) }
}

/** Reads "Ctrl+X, Esc, g" into what the hub presses, one after the other. Undefined when a key is unknown. */
export function parseKeys(typed) {
  const keys = typed.split(/[,\s]+/).filter(Boolean).map(parseKey)
  return keys.length && keys.every(Boolean) ? keys : undefined
}
