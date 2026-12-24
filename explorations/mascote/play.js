export const asksLessMotion = matchMedia('(prefers-reduced-motion: reduce)').matches
const timers = new WeakMap()
export function play(canvas, frames, scale) {
  clearTimeout(timers.get(canvas))
  const step = index => {
    paint(canvas, frames[index][0], scale)
    if (!asksLessMotion || choice().animates) timers.set(canvas, setTimeout(step, frames[index][1], (index + 1) % frames.length))
  }
  step(0)
}

/** As paintPet, for a drawing of any size. */
function paint(canvas, rows, scale) {
  const px = Math.round(scale * (devicePixelRatio || 1))
  canvas.width = canvas.height = rows.length * px
  canvas.style.width = canvas.style.height = `${rows.length * scale}px`
  const context = canvas.getContext('2d')
  context.fillStyle = getComputedStyle(canvas).color
  rows.forEach((row, y) => [...row].forEach((cell, x) => {
    if (cell === '#' || (cell === ':' && (x + y) % 2 === 0)) context.fillRect(x * px, y * px, px, px)
  }))
}

export const MOMENTS = [
  ['waiting', 'Pedido esperando'], ['working', 'Trabalhando'], ['success', 'Turno terminou'],
  ['failed', 'Falhou'], ['tired', 'Limite acabando'], ['quiet', 'Tudo quieto'], ['love', 'Carinho'],
]
// Kept in the page that holds the phones, so two open copies of it do not steer each other.
// That page may itself be in a frame of the tama, whose window it cannot read.
const home = location.pathname.endsWith('/phone.html') ? parent : window
home.mascote ??= { moment: 'waiting', pet: 'owl', theme: 'dark', isAuto: true, animates: false }
export const choice = () => home.mascote
export const choose = change => Object.assign(home.mascote, change)
