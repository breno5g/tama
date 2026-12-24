import { dotsSvg } from './dots.js'
import { paintPet } from './pet.js'
import { PETS } from './pets.js'
import { onPrefs, pref } from './prefs.js'
import { stateSymbolSvg } from './state-symbol.js'

const SVG = 'http://www.w3.org/2000/svg'
const DOTS_PX = 34

/** One of the symbols at the top of the page. */
export function icon(name) {
  const svg = document.createElementNS(SVG, 'svg')
  svg.setAttribute('width', 18)
  svg.setAttribute('height', 18)
  svg.setAttribute('viewBox', '0 0 16 16')
  svg.setAttribute('aria-hidden', 'true')
  const use = document.createElementNS(SVG, 'use')
  use.setAttribute('href', `#i-${name}`)
  svg.append(use)
  return svg
}

// Only numbers and names written in this code become markup here, never what Claude or the user wrote.
function drawn(markup) {
  const holder = document.createElement('template')
  holder.innerHTML = markup
  return holder.content.firstChild
}

/** `lit` of nine dots, in the colour of `kind`. */
export const symbol = (lit, kind, label) => drawn(stateSymbolSvg(lit, kind, label))
export const dots = number => drawn(dotsSvg(`${number}`, DOTS_PX, 'var(--color-accent-text)', 'var(--color-dot-unlit)'))

/** Plays the user's pet in `canvas`. Returns what changes its mood; it rests while out of sight. */
export function playPet(canvas, scale) {
  let mood
  let timer
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches
  function play(index) {
    if (!canvas.checkVisibility() || document.hidden) return
    const frames = (PETS[pref('pet')] ?? PETS.owl)[mood]
    const [rows, ms] = frames[index]
    paintPet(canvas, rows, scale, getComputedStyle(canvas).color)
    if (!isStill) timer = setTimeout(() => play((index + 1) % frames.length), ms)
  }
  function start() {
    clearTimeout(timer)
    if (mood) play(0)
  }
  onPrefs(start)
  new IntersectionObserver(start).observe(canvas)
  document.addEventListener('visibilitychange', start)
  matchMedia('(prefers-color-scheme: light)').addEventListener('change', start)
  return latest => {
    if (latest === mood) return
    mood = latest
    start()
  }
}
