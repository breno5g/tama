import { parseLines, withCursor } from './ansi.js'
import { watchGestures } from './gestures.js'
import { byId, element, follow, request, send } from './hub.js'
import { editButtons, followButtons } from './keys.js'
import { goToNeighbour } from './panes.js'
import { paste } from './paste.js'
import { parseKeys } from './shortcut.js'

const NEAR_END_PX = 40
const FONT_PX = { smallest: 7, usual: 12, biggest: 28 }
const LINK = /https?:\/\/[^\s"'<>)\]]+/g

const direct = byId('direct')
const screen = byId('screen')
const live = byId('live')
const past = byId('past')
const fit = byId('fit')
let current
let close
let typed = ''
let queue = Promise.resolve()
let lines = []
let latest
/** What is in `past`: its first line number, and up to which line it goes. */
let loaded

// In the order tmux wants them. A tap arms one for the next key, a second tap locks it.
const MODIFIERS = [['Ctrl', 'C-'], ['Alt', 'M-'], ['Shift', 'S-']]
const modifiers = MODIFIERS.map(([label, prefix]) => {
  const button = element('button', { type: 'button', onclick: () => setModifier(modifier, { off: 'armed', armed: 'locked', locked: 'off' }[modifier.state]) }, label)
  const modifier = { button, prefix, label, state: 'off' }
  setModifier(modifier, 'off')
  return modifier
})

function setModifier(modifier, state) {
  modifier.state = state
  modifier.button.setAttribute('aria-pressed', state !== 'off')
  modifier.button.textContent = state === 'locked' ? `${modifier.label} 🔒` : modifier.label
}

function takeModifiers() {
  const active = modifiers.filter(({ state }) => state !== 'off')
  active.filter(({ state }) => state === 'armed').forEach(modifier => setModifier(modifier, 'off'))
  return active.map(({ prefix }) => prefix).join('')
}

function piece({ text, style, link, isCursor }) {
  const { color, background, inverse } = style
  const node = element('span', {
    className: ['bold', 'dim', 'italic', 'underline', 'strike'].filter(flag => style[flag]).concat(isCursor ? 'cursor' : []).join(' '),
  }, ...(link ? [text] : withLinks(text)))
  node.style.color = (inverse ? background ?? 'var(--screen)' : color) ?? ''
  node.style.background = (inverse ? color ?? 'var(--ink)' : background) ?? ''
  return link && /^https?:/.test(link) ? element('a', { href: link, target: '_blank' }, node) : node
}

function withLinks(text) {
  const urls = text.match(LINK) ?? []
  return text.split(LINK).flatMap((part, index) => index ? [element('a', { href: urls[index - 1], target: '_blank' }, urls[index - 1]), part] : [part])
}

const lineNode = pieces => element('div', {}, ...(pieces.length ? pieces.map(piece) : ['\n']))
const isAtEnd = () => screen.scrollHeight - screen.scrollTop - screen.clientHeight < NEAR_END_PX
const isSelecting = () => {
  const selection = getSelection()
  return !selection.isCollapsed && screen.contains(selection.anchorNode)
}

function show(update) {
  if (typeof update === 'string') {
    live.textContent = update
    return
  }
  lines.length = update.height
  for (const [index, line] of update.changed) lines[index] = line
  latest = update
  draw()
}

function draw() {
  // Drawing again would drop the selection while the user copies.
  if (!latest || isSelecting()) return
  const follows = !live.firstChild || isAtEnd()
  const [column, row] = latest.cursor ?? []
  live.replaceChildren(...parseLines(lines).map((pieces, index) => lineNode(index === row ? withCursor(pieces, column) : pieces)))
  if (follows) screen.scrollTop = screen.scrollHeight
  // The first time too: without it there may be nothing to scroll.
  if (!follows || !loaded) loadPast()
}
document.addEventListener('selectionchange', () => { if (getSelection().isCollapsed) draw() })
screen.onscroll = () => { if (!isAtEnd()) loadPast() }

/** Brings the lines that scrolled off the screen since the last time. */
async function loadPast() {
  const path = current
  if (!latest || loaded?.isLoading || loaded?.to === latest.history || isSelecting()) return
  const to = latest.history
  const from = loaded?.from
  loaded = { ...loaded, isLoading: true }
  const response = await request(`${path}/history${from === undefined ? '' : `?from=${from}`}`).catch(() => undefined)
  if (current !== path) return
  if (!response?.ok) {
    loaded = from === undefined ? undefined : { from, to: undefined }
    return
  }
  const history = await response.json()
  if (current !== path) return
  const fromEnd = screen.scrollHeight - screen.scrollTop
  const wasEmpty = !past.firstChild
  past.replaceChildren(...(history.text ? parseLines(history.text.replace(/\n$/, '').split('\n')).map(lineNode) : []))
  // What was above the screen the first time pushes it down; later lines come in below.
  if (wasEmpty) screen.scrollTop = screen.scrollHeight - fromEnd
  loaded = { from: history.from, to }
}

// One at a time, so letters arrive in the order they were typed.
function press(keys) {
  const path = current
  queue = queue.then(async () => {
    const failure = await send(`${path}/keys`, keys)
    if (current !== path) return
    byId('keyboard-status').textContent = failure ?? ''
  })
}

function pressKey(name) {
  const key = takeModifiers() + name
  press({ key: key === 'S-Tab' ? 'BTab' : key })
  direct.value = typed = ''
}

// Phone keyboards rewrite whole words instead of reporting keys, so what
// changed in the field is what gets typed.
direct.oninput = () => {
  const [before, after] = [[...typed], [...direct.value]]
  const firstChange = before.findIndex((char, index) => char !== after[index])
  const kept = firstChange === -1 ? before.length : firstChange
  const added = after.slice(kept).join('')
  if (/^[!-~ ]$/.test(added) && modifiers.some(({ state }) => state !== 'off')) {
    const prefix = takeModifiers()
    direct.value = typed = ''
    if (prefix === 'S-') press({ text: added.toUpperCase() })
    else press({ key: prefix + (added === ' ' ? 'Space' : added.toLowerCase()) })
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

function setFont(px) {
  const size = Math.min(FONT_PX.biggest, Math.max(FONT_PX.smallest, Math.round(px)))
  screen.style.fontSize = `${size}px`
  return size
}
let font = setFont(Number(localStorage.getItem('terminalFont')) || FONT_PX.usual)

function keepFont(px) {
  const before = font
  font = setFont(px)
  localStorage.setItem('terminalFont', font)
  if (fit.checked && font !== before) connect()
}

function move(what, step) {
  const isMoved = current && goToNeighbour(current, what, step)
  if (!isMoved) byId('keyboard-status').textContent = what === 'window' ? 'Não há outra janela nesta sessão do tmux.' : 'Não há outro painel nesta janela.'
}

function pasteHere() {
  const path = current
  paste(text => { if (current === path) press({ paste: text }) })
}

const ACTIONS = {
  paste: pasteHere,
  previousWindow: () => move('window', -1),
  nextWindow: () => move('window', 1),
  nextPane: () => move('pane', 1),
  smaller: () => keepFont(font - 1),
  bigger: () => keepFont(font + 1),
}

function run({ keys, text, enter, action }) {
  if (action) {
    ACTIONS[action]?.()
    return
  }
  if (text) {
    press({ text })
    if (enter) press({ key: 'Enter' })
    direct.value = typed = ''
    return
  }
  const parsed = parseKeys(keys) ?? []
  // The Ctrl, Alt and Shift buttons only join a single key that has none of them.
  if (parsed.length === 1 && /^\w+$/.test(parsed[0].key)) pressKey(parsed[0].key)
  else {
    parsed.forEach(press)
    direct.value = typed = ''
  }
}

followButtons(buttons => {
  const edit = element('button', { type: 'button', onclick: editButtons }, 'Editar')
  edit.setAttribute('aria-label', 'Editar os botões')
  byId('keys').replaceChildren(...modifiers.map(({ button }) => button), ...buttons.map(shortcut => {
    const button = element('button', { type: 'button', onclick: () => run(shortcut) }, shortcut.label)
    if (shortcut.name) button.setAttribute('aria-label', shortcut.name)
    return button
  }), edit)
})

watchGestures(screen, {
  onSwipe: (fingers, step) => { if (!isSelecting()) move(fingers === 1 ? 'window' : 'pane', step) },
  onPinch: scale => setFont(font * scale),
  onPinchEnd: () => keepFont(parseFloat(screen.style.fontSize)),
  onDoubleTap: pasteHere,
})

/** How many characters fit in the space the terminal has here. */
function sizeHere() {
  const probe = element('span', {}, 'M'.repeat(10))
  live.append(probe)
  const { width, height } = probe.getBoundingClientRect()
  probe.remove()
  const { paddingLeft, paddingTop } = getComputedStyle(screen)
  const cols = Math.floor((screen.clientWidth - 2 * parseFloat(paddingLeft)) / (width / 10))
  const rows = Math.floor((screen.clientHeight - 2 * parseFloat(paddingTop)) / height)
  return `cols=${cols}&rows=${rows}`
}

function connect() {
  close?.()
  close = undefined
  lines = []
  latest = loaded = undefined
  live.replaceChildren()
  past.replaceChildren()
  if (!current) return
  const path = current
  // Asked once: the phone's keyboard also changes the height, and must not resize the computer's window.
  const size = fit.checked ? `?${sizeHere()}` : ''
  close = follow(() => {
    lines = []
    return `${path}/screen${size}`
  }, show, show)
}

fit.checked = localStorage.getItem('fit') === 'true'
fit.onchange = () => {
  localStorage.setItem('fit', fit.checked)
  connect()
}
let width = innerWidth
addEventListener('resize', () => {
  if (innerWidth === width) return
  width = innerWidth
  if (fit.checked) connect()
})

/** Mirrors the terminal at `path` of the API until another one, or none, is opened. */
export function openTerminal(path) {
  if (current === path) return
  current = path
  typed = direct.value = ''
  modifiers.forEach(modifier => setModifier(modifier, 'off'))
  byId('keyboard-status').textContent = ''
  connect()
}
