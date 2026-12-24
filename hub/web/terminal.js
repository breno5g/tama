import { parseLines, withCursor } from './ansi.js'
import { watchGestures } from './gestures.js'
import { appVersion, byId, copyText, element, follow, request, send } from './hub.js'
import { editButtons, face, followButtons } from './keys.js'
import { followPad, showPad, togglePad } from './pad.js'
import { openPanel } from './panel.js'
import { goToNeighbour, hrefOf, paneAt, windowOf } from './panes.js'
import { paste } from './paste.js'
import { openPlaces } from './places.js'
import { onPrefs, pref } from './prefs.js'
import { keyFrom, parseKeys } from './shortcut.js'

const NEAR_END_PX = 40
const SETTLED_MS = 300
const FONT_PX = { smallest: 7, usual: 13, biggest: 28 }
/** How many of the user's keys come before Alt and Shift, which a phone leaves to a scroll. */
const KEYS_FIRST = 4
const LINK = /https?:\/\/[^\s"'<>)\]]+/g

const direct = byId('direct')
const screen = byId('screen')
const live = byId('live')
const past = byId('past')
const tools = byId('tools')
let isFit = localStorage.getItem('keepsWidth') !== 'true'
let current
/** The width of the screen when the computer was last asked to fit it. */
let fittedWidth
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
  const button = element('button', { type: 'button', className: 'key', onclick: () => setModifier(modifier, { off: 'armed', armed: 'locked', locked: 'off' }[modifier.state]) }, label)
  const modifier = { button, prefix, label, state: 'off' }
  setModifier(modifier, 'off')
  return modifier
})

function setModifier(modifier, state) {
  modifier.state = state
  modifier.button.setAttribute('aria-pressed', state !== 'off')
  modifier.button.classList.toggle('is-locked', state === 'locked')
  modifier.button.ariaLabel = state === 'locked' ? `${modifier.label}, travado` : modifier.label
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
  // Empty lines below would push the text off this smaller screen.
  const end = Math.max(row ?? 0, lines.findLastIndex(line => line.replace(/\x1b\[[\d;:]*m/g, '').trim())) + 1
  live.replaceChildren(...parseLines(lines.slice(0, end)).map((pieces, index) => lineNode(index === row ? withCursor(pieces, column) : pieces)))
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
  if (isFit && font !== before) connect()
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
  panel: () => openPanel(current, press),
  zen: () => setZen(true),
  places: openPlaces,
  pad: togglePad,
  keyboard: openKeyboard,
}

/** Only the terminal and what is typed. */
function setZen(isOn) {
  document.body.classList.toggle('zen', isOn)
  byId('zen-exit').hidden = !isOn
}
byId('zen-exit').onclick = () => setZen(false)
byId('open-tools').onclick = () => tools.showModal()
byId('tools-close').onclick = () => tools.close()
for (const [id, act] of [['open-panel', ACTIONS.panel], ['open-pad', togglePad], ['zen', ACTIONS.zen], ['choose-keys', editButtons]]) {
  byId(id).onclick = () => {
    tools.close()
    act()
  }
}
for (const [id, act] of [['smaller', ACTIONS.smaller], ['bigger', ACTIONS.bigger], ['previous-window', ACTIONS.previousWindow], ['next-window', ACTIONS.nextWindow]]) byId(id).onclick = act
// Again from nothing: the phone hides its keyboard without telling the field.
function openKeyboard() {
  direct.blur()
  direct.focus()
}
byId('open-typing').onclick = openKeyboard
// A key of the bar must not take the focus, which would close the phone's keyboard.
byId('keyboard').onmousedown = event => { if (event.target.closest('button')) event.preventDefault() }
followPad(press)

/** What a sideways gesture does, by the user's choice. */
function swipeTo(what, step) {
  if (what === 'page') press({ key: step > 0 ? 'NPage' : 'PPage' })
  else if (what !== 'none') move(what, step)
}

function onHardwareKey(event) {
  if (!current || !byId('screen').checkVisibility() || document.querySelector('dialog[open]')) return
  // 229: a keyboard on the screen, which changes the field instead.
  if (event.isComposing || event.keyCode === 229) return
  const isDirect = event.target === direct
  if (!isDirect && event.target.matches('input, textarea, select')) return
  const isChord = event.ctrlKey || event.altKey
  const isLocalCopy = event.ctrlKey && event.key.toLowerCase() === 'c' && isSelecting()
  const isAppShortcut = event.ctrlKey && event.shiftKey
  if (isLocalCopy || isAppShortcut) return
  const pressed = keyFrom({ key: event.key, ctrlKey: event.ctrlKey, altKey: event.altKey, shiftKey: event.shiftKey, metaKey: event.metaKey, isAltGraph: event.getModifierState('AltGraph') })
  if (!pressed) return
  // The field handles these by itself, and buttons their own Enter and Space.
  if (isDirect && !isChord && (pressed.text || ['Enter', 'BSpace'].includes(pressed.key))) return
  if (event.target.matches('button, a, summary') && !isChord && (event.key === 'Enter' || event.key === ' ' || event.key === 'Tab')) return
  event.preventDefault()
  // With real keys the row of buttons is only in the way, until a touch.
  document.body.classList.add('has-keyboard')
  press(pressed)
  direct.value = typed = ''
}
document.addEventListener('keydown', onHardwareKey)
document.addEventListener('pointerdown', () => document.body.classList.remove('has-keyboard'), { passive: true })

/** The panes of this window, where they are: a tap goes to one. */
export function showMap() {
  const here = current && paneAt(current)
  const panes = here ? windowOf(here) : []
  const map = byId('pane-map')
  map.hidden = panes.length < 2
  map.replaceChildren(...(map.hidden ? [] : panes).map((pane, index) => {
    const [left, top, width, height, cols, rows] = pane.place
    const button = element('button', { type: 'button', ariaLabel: `Painel ${index + 1}: ${pane.claude ? 'Claude' : pane.command}`, onclick: () => { tools.close(); location.replace(hrefOf(pane)) } }, pane.claude ? 'Claude' : pane.command)
    if (pane === here) button.setAttribute('aria-current', 'true')
    Object.assign(button.style, { left: `${100 * left / cols}%`, top: `${100 * top / rows}%`, width: `${100 * width / cols}%`, height: `${100 * height / rows}%` })
    return button
  }))
}

/** What is copied on the computer while a terminal is open here. */
let closeClipboard
function followClipboard() {
  const isWanted = current && pref('clipboard') === 'true'
  if (!isWanted) {
    closeClipboard?.()
    closeClipboard = undefined
  } else {
    closeClipboard ??= follow(() => '/api/clipboard', ({ text }) => {
      if (appVersion >= 8) location.href = `tama-app://copy?${new URLSearchParams({ text })}`
      const isCopied = appVersion >= 8 || copyText(text)
      byId('keyboard-status').textContent = isCopied ? 'O que você copiou no PC está aqui também.' : 'O navegador não deixou copiar sozinho.'
    }, () => {})
  }
}
onPrefs(followClipboard)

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
  const [ctrl, ...others] = modifiers.map(({ button }) => button)
  const chosen = buttons.map(shortcut => element('button', { type: 'button', className: 'key', ariaLabel: shortcut.name ?? shortcut.label, onclick: () => run(shortcut) }, face(shortcut.label)))
  byId('keys').replaceChildren(ctrl, ...chosen.slice(0, KEYS_FIRST), ...others, ...chosen.slice(KEYS_FIRST))
})

/** The choices of one, two and three taps. None of them types: a stray touch must never send a key. */
const TAPS = ['tap', 'doubleTap', 'tripleTap']
watchGestures(screen, {
  onSwipe: (fingers, step) => { if (!isSelecting()) swipeTo(pref(fingers === 1 ? 'swipeOne' : 'swipeTwo'), step) },
  onPinch: scale => setFont(font * scale),
  onPinchEnd: () => keepFont(parseFloat(screen.style.fontSize)),
  onSwipeDown: () => { if (pref('swipeDown') === 'keyboard') direct.blur() },
  onTaps: count => ACTIONS[pref(TAPS[count - 1])]?.(),
  most: () => TAPS.findLastIndex(name => pref(name) !== 'none') + 1,
  // A tap on a link opens it, and one on a selection lets go of it.
  isTapHere: target => !target.closest('a') && !isSelecting(),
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
  const size = isFit ? `?${sizeHere()}` : ''
  fittedWidth = screen.clientWidth
  close = follow(() => {
    lines = []
    return `${path}/screen${size}`
  }, show, show)
}

function showFit() {
  byId('fit-row').setAttribute('aria-checked', isFit)
}
showFit()
byId('fit-row').onclick = () => {
  isFit = !isFit
  localStorage.setItem('keepsWidth', !isFit)
  showFit()
  connect()
}
// The device turned, or a divider moved. The height does not count: the phone's keyboard changes it.
let resized
new ResizeObserver(() => {
  clearTimeout(resized)
  resized = setTimeout(() => { if (isFit && current && screen.clientWidth && screen.clientWidth !== fittedWidth) connect() }, SETTLED_MS)
}).observe(screen)

/** Mirrors the terminal at `path` of the API until another one, or none, is opened. */
export function openTerminal(path) {
  if (current === path) return
  current = path
  typed = direct.value = ''
  modifiers.forEach(modifier => setModifier(modifier, 'off'))
  byId('keyboard-status').textContent = ''
  showPad(Boolean(path))
  if (!path) setZen(false)
  showMap()
  followClipboard()
  connect()
}
