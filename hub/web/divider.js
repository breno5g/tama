const STEP_PX = 24
const DOUBLE_TAP_MS = 400
/** A finger is never still. */
const STILL_PX = 6

/**
 * Lets `handle` change the width of `box`, kept on this device. The styles hold the limits: what is asked for goes in
 * the variable `--<name>`, and what they made of it is what is kept.
 * `side` is 1 when the box is before the handle, -1 when it is after.
 */
export function divide(handle, box, name, side) {
  const { style } = document.documentElement
  const key = `width.${name}`
  const show = () => handle.setAttribute('aria-valuenow', box.offsetWidth)
  const set = px => {
    style.setProperty(`--${name}`, `${Math.round(px)}px`)
    show()
  }
  const keep = () => localStorage.setItem(key, box.offsetWidth)
  const stored = Number(localStorage.getItem(key))
  if (stored) set(stored)
  new ResizeObserver(show).observe(box)

  const reset = () => {
    localStorage.removeItem(key)
    style.removeProperty(`--${name}`)
    show()
  }

  let start
  let tappedAt = -Infinity
  // Or the browser selects text, or drags the link beside the handle, and takes the pointer away.
  handle.onmousedown = event => event.preventDefault()
  handle.onpointerdown = event => {
    start = { x: event.clientX, width: box.offsetWidth, isMoved: false }
    handle.setPointerCapture(event.pointerId)
  }
  handle.onpointermove = event => {
    if (!start || (!start.isMoved && Math.abs(event.clientX - start.x) < STILL_PX)) return
    start.isMoved = true
    document.body.classList.add('is-dividing')
    set(start.width + side * (event.clientX - start.x))
  }
  // A finger that taps twice makes no dblclick here, so the taps are counted.
  handle.onpointerup = handle.onpointercancel = event => {
    if (start?.isMoved) keep()
    else if (event.timeStamp - tappedAt < DOUBLE_TAP_MS) reset()
    else tappedAt = event.timeStamp
    start = undefined
    document.body.classList.remove('is-dividing')
  }
  handle.onkeydown = event => {
    const step = { ArrowLeft: -STEP_PX, ArrowRight: STEP_PX }[event.key]
    if (!step) return
    event.preventDefault()
    set(box.offsetWidth + side * step)
    keep()
  }
}
