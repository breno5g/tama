import { middle, spread } from './gestures.js'

/** A tap makes it at least this much larger, and a pinch may go this far, however small the picture is. */
const TAP_SCALE = 2
const MOST_SCALE = 4

/** The size of a picture, and of the box it is centred in, when it is `scale` times what fits the `room`. */
export function sizeAt(scale, room, natural) {
  const fit = Math.min(room.width / natural.width, room.height / natural.height) * scale
  const [width, height] = [natural.width * fit, natural.height * fit]
  return { width, height, box: { width: Math.max(room.width, width), height: Math.max(room.height, height) } }
}

/** Where to scroll to, along one side, so that what was under `from` is under `to` after the picture grows. */
export function scrollFor({ scroll, from, to }, [size, box], [nextSize, nextBox]) {
  const part = (scroll + from - (box - size) / 2) / size
  return (nextBox - nextSize) / 2 + part * nextSize - to
}

/**
 * Lets the picture inside `button` grow with two fingers, or with a tap, around where they are.
 * One finger then moves it, which is the browser's own scrolling. Returns the box to show, which can `reset`.
 */
export function zoomable(button) {
  const slide = document.createElement('div')
  slide.className = 'slide'
  slide.append(button)
  let scale = 1
  let pinch

  function zoomTo(wanted, from, to = from) {
    const picture = button.querySelector('img')
    if (!picture?.naturalWidth || !slide.clientWidth) return
    const room = { width: slide.clientWidth, height: slide.clientHeight }
    const natural = { width: picture.naturalWidth, height: picture.naturalHeight }
    const own = natural.width / sizeAt(1, room, natural).width
    const next = Math.min(Math.max(wanted ?? Math.max(own, TAP_SCALE), 1), Math.max(2 * own, MOST_SCALE))
    const [before, after] = [sizeAt(scale, room, natural), sizeAt(next, room, natural)]
    const { scrollLeft, scrollTop } = slide
    scale = next
    slide.classList.toggle('is-zoomed', scale > 1)
    button.style.width = scale > 1 ? `${after.box.width}px` : ''
    button.style.height = scale > 1 ? `${after.box.height}px` : ''
    slide.scrollLeft = scrollFor({ scroll: scrollLeft, from: from.x, to: to.x }, [before.width, before.box.width], [after.width, after.box.width])
    slide.scrollTop = scrollFor({ scroll: scrollTop, from: from.y, to: to.y }, [before.height, before.box.height], [after.height, after.box.height])
  }

  /** Inside the box, not the screen. */
  function inside({ x, y }) {
    const { left, top } = slide.getBoundingClientRect()
    return { x: x - left, y: y - top }
  }

  slide.addEventListener('touchstart', event => {
    pinch = undefined
    if (event.touches.length !== 2) return
    event.preventDefault()
    pinch = { scale, spread: spread(event.touches), at: inside(middle(event.touches)) }
  }, { passive: false })
  slide.addEventListener('touchmove', event => {
    if (!pinch || event.touches.length !== 2) return
    if (event.cancelable) event.preventDefault()
    const at = inside(middle(event.touches))
    zoomTo(pinch.scale * spread(event.touches) / pinch.spread, pinch.at, at)
    pinch.at = at
  }, { passive: false })
  for (const end of ['touchend', 'touchcancel']) slide.addEventListener(end, () => { pinch = undefined })

  button.addEventListener('click', event => {
    // From the keyboard it has no place.
    const at = event.detail ? inside({ x: event.clientX, y: event.clientY }) : { x: slide.clientWidth / 2, y: slide.clientHeight / 2 }
    zoomTo(scale > 1 ? 1 : undefined, at)
  })

  slide.reset = () => zoomTo(1, { x: 0, y: 0 })
  // Turning the screen changes what fits it.
  new ResizeObserver(() => { if (scale > 1) slide.reset() }).observe(slide)
  return slide
}
