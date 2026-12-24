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

const HARDWARE = {
  ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', Escape: 'Escape', Tab: 'Tab', Enter: 'Enter', Backspace: 'BSpace',
  Home: 'Home', End: 'End', PageUp: 'PPage', PageDown: 'NPage', Delete: 'DC',
}

/** What a key of a real keyboard presses, with Alt as Meta. Undefined for what is not for the terminal. */
export function keyFrom({ key, ctrlKey, altKey, shiftKey, metaKey, isAltGraph }) {
  if (metaKey) return undefined
  const isHeld = (ctrlKey || altKey) && !isAltGraph
  const name = HARDWARE[key] ?? (/^F([1-9]|1[0-2])$/.test(key) ? key : undefined)
  if (!name && [...key].length !== 1) return undefined
  if (!name && !isHeld) return { text: key }
  const prefix = `${ctrlKey ? 'C-' : ''}${altKey ? 'M-' : ''}${name && shiftKey ? 'S-' : ''}`
  if (name) return { key: prefix + name === 'S-Tab' ? 'BTab' : prefix + name }
  if (key === ' ') return { key: `${prefix}Space` }
  return /^[!-~]$/.test(key) && key !== ';' ? { key: prefix + (ctrlKey ? key.toLowerCase() : key) } : undefined
}

/** Reads "Ctrl+X, Esc, g" into what the hub presses, one after the other. Undefined when a key is unknown. */
export function parseKeys(typed) {
  const keys = typed.split(/[,\s]+/).filter(Boolean).map(parseKey)
  return keys.length && keys.every(Boolean) ? keys : undefined
}
