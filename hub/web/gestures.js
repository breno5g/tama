const SWIPE_PX = 80
const NEXT_TAP_MS = 300
/** Longer than this selects text. */
const TAP_MS = 400
const TAP_PX = 12

/** 1 to the next, -1 to the previous, 0 when it is not a swipe. */
export function swipe(start, end) {
  const [across, down] = [end.x - start.x, end.y - start.y]
  return Math.abs(across) < SWIPE_PX || Math.abs(across) < 2 * Math.abs(down) ? 0 : -Math.sign(across)
}

/** Down, and not on the way sideways. */
export const isDown = (start, end) => end.y - start.y >= SWIPE_PX && end.y - start.y > 2 * Math.abs(end.x - start.x)

export function middle(touches) {
  const [first, second = first] = touches
  return { x: (first.clientX + second.clientX) / 2, y: (first.clientY + second.clientY) / 2 }
}
export const spread = ([first, second]) => Math.hypot(first.clientX - second.clientX, first.clientY - second.clientY)

/**
 * Sideways with one finger or two, down with two, pinch, and taps. One finger
 * still scrolls: it only swipes where there is nothing more to scroll to.
 * `onTaps` hears how many came in a row, once `most()` or no more can come:
 * a tap only waits for the next one while more of them would mean something.
 */
export function watchGestures(box, { onSwipe, onSwipeDown, onPinch, onPinchEnd, onTaps, most, isTapHere }) {
  let start
  let taps = { count: 0 }
  let waiting
  /** The page still runs from the last throw: the next touch only stops it. */
  let isCoasting = false

  function forgetTaps() {
    clearTimeout(waiting)
    taps = { count: 0 }
  }
  function tell() {
    const { count } = taps
    forgetTaps()
    onTaps(count)
  }

  box.addEventListener('scrollend', () => { isCoasting = false })
  box.addEventListener('touchstart', event => {
    const { touches } = event
    if (touches.length > 2) {
      start = undefined
      return
    }
    if (touches.length === 2) event.preventDefault()
    const room = { left: box.scrollLeft, right: box.scrollWidth - box.clientWidth - box.scrollLeft }
    start = {
      fingers: touches.length, at: middle(touches), last: middle(touches), room, spread: touches.length === 2 && spread(touches), isPinch: false,
      time: event.timeStamp, top: box.scrollTop, isStop: isCoasting,
    }
    isCoasting = false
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
    const isTap = ended.fingers === 1 && !ended.isStop && event.timeStamp - ended.time < TAP_MS &&
      Math.hypot(ended.last.x - ended.at.x, ended.last.y - ended.at.y) < TAP_PX && isTapHere(event.target)
    if (isTap) {
      // Or the box would take the focus, and close the phone's keyboard. But the first touch after
      // the app opens is what gives the page the focus, without which no keyboard shows.
      if (document.hasFocus()) event.preventDefault()
      const isNext = taps.count && Math.hypot(ended.at.x - taps.at.x, ended.at.y - taps.at.y) < 3 * TAP_PX
      clearTimeout(waiting)
      taps = { count: isNext ? taps.count + 1 : 1, at: ended.at }
      if (taps.count >= most()) tell()
      else waiting = setTimeout(tell, NEXT_TAP_MS)
      return
    }
    forgetTaps()
    isCoasting = ended.fingers === 1 && box.scrollTop !== ended.top
    if (ended.isPinch) {
      onPinchEnd()
      return
    }
    if (ended.fingers === 2 && isDown(ended.at, ended.last)) {
      onSwipeDown()
      return
    }
    const step = swipe(ended.at, ended.last)
    const hasRoom = step > 0 ? ended.room.right > 1 : ended.room.left > 1
    if (step && (ended.fingers === 2 || !hasRoom)) onSwipe(ended.fingers, step)
  })
  box.addEventListener('touchcancel', () => {
    start = undefined
    forgetTaps()
  })
}
