const SWIPE_PX = 80
const DOUBLE_TAP_MS = 300
const TAP_PX = 12

/** 1 to the next, -1 to the previous, 0 when it is not a swipe. */
export function swipe(start, end) {
  const [across, down] = [end.x - start.x, end.y - start.y]
  return Math.abs(across) < SWIPE_PX || Math.abs(across) < 2 * Math.abs(down) ? 0 : -Math.sign(across)
}

function middle(touches) {
  const [first, second = first] = touches
  return { x: (first.clientX + second.clientX) / 2, y: (first.clientY + second.clientY) / 2 }
}
const spread = ([first, second]) => Math.hypot(first.clientX - second.clientX, first.clientY - second.clientY)

/**
 * Sideways with one finger or two, pinch and double tap. One finger still
 * scrolls: it only swipes where there is nothing more to scroll to.
 */
export function watchGestures(box, { onSwipe, onPinch, onPinchEnd, onDoubleTap }) {
  let start
  let lastTap

  box.addEventListener('touchstart', event => {
    const { touches } = event
    if (touches.length > 2) {
      start = undefined
      return
    }
    if (touches.length === 2) event.preventDefault()
    const room = { left: box.scrollLeft, right: box.scrollWidth - box.clientWidth - box.scrollLeft }
    start = { fingers: touches.length, at: middle(touches), last: middle(touches), room, spread: touches.length === 2 && spread(touches), isPinch: false }
  }, { passive: false })

  box.addEventListener('touchmove', event => {
    if (!start || event.touches.length !== start.fingers) return
    start.last = middle(event.touches)
    if (start.fingers !== 2) return
    event.preventDefault()
    const scale = spread(event.touches) / start.spread
    if (Math.abs(scale - 1) > 0.15) start.isPinch = true
    if (start.isPinch) onPinch(scale)
  }, { passive: false })

  box.addEventListener('touchend', event => {
    // The first finger to leave ends it.
    const ended = start
    start = undefined
    if (!ended) return
    if (ended.isPinch) {
      onPinchEnd()
      return
    }
    const step = swipe(ended.at, ended.last)
    const hasRoom = step > 0 ? ended.room.right > 1 : ended.room.left > 1
    if (step && (ended.fingers === 2 || !hasRoom)) {
      onSwipe(ended.fingers, step)
      return
    }
    const isTap = ended.fingers === 1 && Math.hypot(ended.last.x - ended.at.x, ended.last.y - ended.at.y) < TAP_PX
    const isDouble = isTap && lastTap && event.timeStamp - lastTap.time < DOUBLE_TAP_MS &&
      Math.hypot(ended.at.x - lastTap.at.x, ended.at.y - lastTap.at.y) < 3 * TAP_PX
    lastTap = isTap && !isDouble ? { time: event.timeStamp, at: ended.at } : undefined
    if (isDouble) onDoubleTap()
  })
  box.addEventListener('touchcancel', () => { start = undefined })
}
