import { byId } from './hub.js'
import { pref } from './prefs.js'
import { parseKeys } from './shortcut.js'

const HOLD_MS = 400
const REPEAT_MS = 110
const pad = byId('pad')
const handle = byId('pad-handle')
const lock = byId('pad-lock')
const keys = byId('pad-keys')

const stored = () => JSON.parse(localStorage.getItem('pad') ?? '{}')
let state = { x: 0.95, y: 0.6, isOpen: false, isCollapsed: false, isLocked: false, ...stored() }
let isTerminal = false

/** The place is a part of the free space, so it holds when the phone turns. */
function place() {
  pad.hidden = !state.isOpen || !isTerminal
  keys.hidden = state.isCollapsed
  handle.setAttribute('aria-expanded', !state.isCollapsed)
  lock.setAttribute('aria-pressed', state.isLocked)
  pad.style.left = `${state.x * Math.max(0, innerWidth - pad.offsetWidth)}px`
  pad.style.top = `${state.y * Math.max(0, innerHeight - pad.offsetHeight)}px`
}

function change(latest) {
  state = { ...state, ...latest }
  localStorage.setItem('pad', JSON.stringify(state))
  place()
}

export const togglePad = () => change({ isOpen: !state.isOpen, isCollapsed: false })

/** Only over a terminal. */
export function showPad(isShown) {
  if (isShown === isTerminal) return
  isTerminal = isShown
  place()
}
addEventListener('resize', place)
lock.onclick = () => change({ isLocked: !state.isLocked })
byId('pad-close').onclick = () => change({ isOpen: false })

let drag
handle.onpointerdown = event => {
  drag = { x: event.clientX - pad.offsetLeft, y: event.clientY - pad.offsetTop, isMoved: false }
  handle.setPointerCapture(event.pointerId)
}
handle.onpointermove = event => {
  if (!drag || state.isLocked) return
  const [left, top] = [event.clientX - drag.x, event.clientY - drag.y]
  if (!drag.isMoved && Math.hypot(left - pad.offsetLeft, top - pad.offsetTop) < 8) return
  drag.isMoved = true
  const within = (value, room) => room > 0 ? Math.min(1, Math.max(0, value / room)) : 0
  change({ x: within(left, innerWidth - pad.offsetWidth), y: within(top, innerHeight - pad.offsetHeight) })
}
handle.onpointercancel = () => { drag = undefined }
let wasDragged = false
handle.onpointerup = () => {
  wasDragged = Boolean(drag?.isMoved)
  drag = undefined
}
handle.onclick = () => {
  if (!wasDragged) change({ isCollapsed: !state.isCollapsed })
  wasDragged = false
}

/** `press` gets what the hub presses. Holding an arrow repeats it. */
export function followPad(press) {
  for (const button of keys.querySelectorAll('button')) {
    let timer
    const send = () => {
      const typed = button.dataset.key ?? pref(button.dataset.corner)
      parseKeys(typed)?.forEach(press)
    }
    const stop = () => clearTimeout(timer)
    const repeat = () => {
      send()
      timer = setTimeout(repeat, REPEAT_MS)
    }
    button.onpointerdown = () => { if (button.dataset.key) timer = setTimeout(repeat, HOLD_MS) }
    for (const event of ['pointerup', 'pointercancel', 'pointerleave']) button.addEventListener(event, stop)
    button.onclick = send
    button.oncontextmenu = event => event.preventDefault()
  }
}

export function labelPad() {
  for (const button of keys.querySelectorAll('[data-corner]')) button.textContent = pref(button.dataset.corner)
  place()
}
