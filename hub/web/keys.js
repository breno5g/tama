import { icon } from './graphics.js'
import { byId, element } from './hub.js'
import { forgetPrefs } from './prefs.js'
import { parseKeys } from './shortcut.js'

/** What a button does: presses `keys`, types `text` (and Enter, if `enter`), or runs one of the page's own actions. */
const DEFAULTS = [
  ['Esc', 'Esc'], ['Tab', 'Tab'], ['↑', 'Up', 'Seta para cima'], ['↓', 'Down', 'Seta para baixo'],
  ['←', 'Left', 'Seta para a esquerda'], ['→', 'Right', 'Seta para a direita'], ['⏎', 'Enter', 'Enter'], ['⌫', 'Backspace', 'Apagar'],
].map(([label, keys, name]) => ({ label, keys, name })).concat(
  { label: 'Colar', action: 'paste' },
  [['PgUp', 'PgUp', 'Página acima'], ['PgDn', 'PgDn', 'Página abaixo'], ['Home', 'Home'], ['End', 'End'], ['Del', 'Del', 'Apagar à frente']]
    .map(([label, keys, name]) => ({ label, keys, name })),
)
/** These labels are drawn, so that they match whatever the font has. */
const DRAWN = { '↑': 'up', '↓': 'down', '←': 'back', '→': 'next', '⏎': 'enter', '⌫': 'erase', Colar: 'paste' }
export const face = label => DRAWN[label] ? icon(DRAWN[label]) : label
const STORED = 'terminalButtons'

const dialog = byId('edit-keys')
const form = byId('new-key')
const status = byId('edit-keys-status')
let buttons = stored()
let onChange

function stored() {
  try {
    return JSON.parse(localStorage.getItem(STORED)) ?? DEFAULTS
  } catch {
    return DEFAULTS
  }
}

function change(latest) {
  buttons = latest
  if (latest === DEFAULTS) localStorage.removeItem(STORED)
  else localStorage.setItem(STORED, JSON.stringify(latest))
  onChange()
  showList()
}

function without(index) {
  return buttons.filter((_, each) => each !== index)
}

function describe({ keys, text, enter, name }) {
  if (text) return `escreve “${text}”${enter ? ' e Enter' : ''}`
  return name ?? keys ?? 'Colar'
}

function showList() {
  byId('key-list').replaceChildren(...buttons.map((button, index) => {
    const what = button.name ?? button.label
    const up = element('button', { type: 'button', className: 'icon-btn touch', disabled: index === 0, onclick: () => change(without(index).toSpliced(index - 1, 0, button)) }, icon('up'))
    up.setAttribute('aria-label', `Mover ${what} para antes`)
    const remove = element('button', { type: 'button', className: 'icon-btn touch', onclick: () => change(without(index)) }, icon('close'))
    remove.setAttribute('aria-label', `Tirar ${what}`)
    return element('li', {}, element('span', {}, element('strong', { className: 'key' }, face(button.label)), ' ', element('small', {}, describe(button))), up, remove)
  }))
}

form.kind.onchange = () => {
  const isText = form.kind.value === 'text'
  byId('key-enter').hidden = !isText
  form.value.placeholder = isText ? 'git status' : 'Ctrl+X, Esc, g'
}
form.onsubmit = event => {
  event.preventDefault()
  const [label, value] = [form.label.value.trim(), form.value.value]
  const isText = form.kind.value === 'text'
  if (!isText && !parseKeys(value)) {
    status.textContent = 'Não conheço essas teclas. Exemplos: Ctrl+C · Alt+Enter · Esc, Esc'
    return
  }
  status.textContent = `${label} adicionado.`
  change([...buttons, isText ? { label, text: value, enter: form.enter.checked } : { label, keys: value }])
  form.reset()
  form.kind.onchange()
}
byId('keys-default').onclick = () => {
  status.textContent = ''
  change(DEFAULTS)
  forgetPrefs(dialog)
}
byId('edit-keys-close').onclick = () => dialog.close()

export function editButtons() {
  status.textContent = ''
  showList()
  dialog.showModal()
}

/** Calls `changed` now and whenever the user changes the buttons. */
export function followButtons(changed) {
  onChange = () => changed(buttons)
  onChange()
}
