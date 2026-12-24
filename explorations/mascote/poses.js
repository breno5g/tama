// Exploration (temporary): the new poses, made from the rows the hub already has.
import { PETS } from '../../hub/web/pets.js'

const BLANK = '.'.repeat(16)
const swap = (rows, from, ...lines) => rows.map((row, y) => lines[y - from] ?? row)
/** One pixel lower, with a shorter body. */
const crouch = rows => [BLANK, ...rows.filter((_, y) => y !== 12)]
const HEART = [['...........#.#..', '..........#####.', '...........###..', '............#...'], ['............#.#.', '...........#####', '............###.', '.............#..']]

const INK = '################'
const owl = PETS.owl.idle[0][0]
const owlEyes = (...lines) => swap(owl, 2, ...lines)
const owlWide = owlEyes('###..######..###', '##....####....##', '#..##..##..##..#', '#..##..##..##..#', '##....####....##', '###..######..###')
const owlDown = owlEyes('###..######..###', '##....####....##', '#......##......#', '#..##..##..##..#', '##.##.####.##.##', '###..######..###')
const owlHappy = owlEyes(INK, '###..######..###', '##.##.####.##.##', '#.####.##.####.#', INK, INK)
const owlWorried = owlEyes(INK, '####..####..####', '##....####....##', '#..##..##..##..#', '##.##.####.##.##', '###..######..###')
const owlAside = owlEyes(INK, '####..####..####', '##....####....##', '#.##...##.##...#', '##.#..####.#..##', '###..######..###')
const owlTired = owlEyes(INK, INK, '#......##......#', '#..##..##..##..#', '##.##.####.##.##', '###..######..###')
const owlShut = owlEyes(INK, INK, INK, '#.####.##.####.#', '##.##.####.##.##', '###..######..###')
const owlLoved = swap(PETS.owl.nap[0][0], 8, INK, '###..######..###', '##.##.####.##.##', '#.####.##.####.#')

const FACE = '.##############.'
const cat = PETS.cat.idle[0][0]
const catEyes = (...lines) => swap(cat, 4, ...lines)
const [OPEN, PUPIL] = ['.##...####...##.', '.##.#.####.#.##.']
const catWide = catEyes(OPEN, OPEN, PUPIL, PUPIL, OPEN)
const catDown = catEyes(OPEN, OPEN, OPEN, PUPIL, PUPIL)
const catHappy = catEyes(FACE, FACE, '.###.######.###.', PUPIL, FACE)
const earsDown = rows => swap(rows, 0, BLANK, BLANK, '.##..........##.')
const catWorried = earsDown(catEyes(FACE, '.####.####.####.', '.###..####..###.', PUPIL, OPEN))
const catAside = earsDown(catEyes(FACE, '.####.####.####.', '.###..####..###.', '.###..#####..##.', OPEN))
const catTired = catEyes(FACE, FACE, OPEN, PUPIL, FACE)
const catShut = catEyes(FACE, FACE, FACE, OPEN, FACE)

const make = (pet, { wide, down, happy, worried, aside, tired, shut, loved }) => ({
  ...pet,
  alert: [[wide, 1500], [down, 900]],
  happy: [[crouch(happy), 220], [happy, 320]],
  worried: [[worried, 700], [aside, 260], [worried, 260], [aside, 260]],
  tired: [[crouch(tired), 1800], [crouch(shut), 700]],
  love: HEART.map(heart => [swap(loved, 0, ...heart), 600]),
})

export const POSES = {
  owl: make(PETS.owl, { wide: owlWide, down: owlDown, happy: owlHappy, worried: owlWorried, aside: owlAside, tired: owlTired, shut: owlShut, loved: owlLoved }),
  cat: make(PETS.cat, { wide: catWide, down: catDown, happy: catHappy, worried: catWorried, aside: catAside, tired: catTired, shut: catShut, loved: PETS.cat.nap[0][0] }),
}
for (const [pet, moods] of Object.entries(POSES))
  for (const [mood, frames] of Object.entries(moods))
    if (Array.isArray(frames)) for (const [rows] of frames)
      console.assert(rows.length === 16 && rows.every(row => row.length === 16), `${pet} ${mood} is not 16 × 16`)
