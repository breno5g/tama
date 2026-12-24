import { paintPet } from '../../hub/web/pet.js'
import { POSES } from './poses.js'

const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches
const timers = new WeakMap()
export function play(canvas, pet, mood, scale) {
  clearTimeout(timers.get(canvas))
  const frames = POSES[pet][mood]
  const step = index => {
    paintPet(canvas, frames[index][0], scale, getComputedStyle(canvas).color)
    if (!isStill) timers.set(canvas, setTimeout(step, frames[index][1], (index + 1) % frames.length))
  }
  step(0)
}

export const MOMENTS = [
  ['waiting', 'Pedido esperando'], ['working', 'Trabalhando'], ['success', 'Turno terminou'],
  ['failed', 'Falhou'], ['tired', 'Limite acabando'], ['quiet', 'Tudo quieto'], ['love', 'Carinho'],
]
const DEFAULTS = { moment: 'waiting', pet: 'owl', theme: 'dark' }
export const choice = () => ({ ...DEFAULTS, ...JSON.parse(localStorage.mascote ?? '{}') })
export const choose = change => { localStorage.mascote = JSON.stringify({ ...choice(), ...change }) }
