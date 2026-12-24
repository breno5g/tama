import { byId, element, follow, send } from './hub.js'

const NEAR_END_PX = 40
const KEYS = [
  ['Esc', 'Escape'], ['Tab', 'Tab'], ['⇧Tab', 'BTab', 'Shift Tab'], ['↑', 'Up', 'Seta para cima'], ['↓', 'Down', 'Seta para baixo'],
  ['←', 'Left', 'Seta para a esquerda'], ['→', 'Right', 'Seta para a direita'], ['⏎', 'Enter', 'Enter'], ['⌫', 'BSpace', 'Apagar'],
]

const direct = byId('direct')
let current
let close
let typed = ''
let queue = Promise.resolve()

const ctrl = element('button', { type: 'button', onclick: () => armCtrl(ctrl.getAttribute('aria-pressed') !== 'true') }, 'Ctrl')
const armCtrl = isArmed => ctrl.setAttribute('aria-pressed', isArmed)
armCtrl(false)

function show(text) {
  const screen = byId('screen')
  // The input box is at the bottom: stay there unless the user scrolled up.
  const follows = !screen.textContent || screen.scrollHeight - screen.scrollTop - screen.clientHeight < NEAR_END_PX
  screen.textContent = text
  if (follows) screen.scrollTop = screen.scrollHeight
}

// One at a time, so letters arrive in the order they were typed.
function press(keys) {
  const id = current
  queue = queue.then(async () => {
    const failure = await send(`/api/sessions/${id}/keys`, keys)
    if (current !== id) return
    byId('keyboard-status').textContent = failure ?? ''
  })
}

function pressKey(key) {
  press({ key })
  direct.value = typed = ''
}

// Phone keyboards rewrite whole words instead of reporting keys, so what
// changed in the field is what gets typed.
direct.oninput = () => {
  const [before, after] = [[...typed], [...direct.value]]
  const firstChange = before.findIndex((char, index) => char !== after[index])
  const kept = firstChange === -1 ? before.length : firstChange
  const added = after.slice(kept).join('')
  if (ctrl.getAttribute('aria-pressed') === 'true' && /^[a-z]$/i.test(added)) {
    armCtrl(false)
    pressKey(`C-${added.toLowerCase()}`)
    return
  }
  before.slice(kept).forEach(() => press({ key: 'BSpace' }))
  if (added) press({ text: added })
  typed = direct.value
}

direct.onkeydown = event => {
  const isErasingNothing = event.key === 'Backspace' && !direct.value
  if (event.isComposing || (event.key !== 'Enter' && !isErasingNothing)) return
  event.preventDefault()
  pressKey(isErasingNothing ? 'BSpace' : 'Enter')
}

byId('keys').append(ctrl, ...KEYS.map(([label, key, name]) => {
  const button = element('button', { type: 'button', onclick: () => pressKey(key) }, label)
  if (name) button.setAttribute('aria-label', name)
  return button
}))

/** Mirrors the terminal of a session until another one, or none, is opened. */
export function openTerminal(id) {
  if (current === id) return
  close?.()
  current = id
  typed = direct.value = ''
  armCtrl(false)
  byId('screen').textContent = ''
  byId('keyboard-status').textContent = ''
  if (id) close = follow(() => `/api/sessions/${id}/screen`, show, show)
}
