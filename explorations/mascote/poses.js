// Exploration (temporary): each pet in solid parts that move whole, so its volume never changes.
import { PETS } from '../../hub/web/pets.js'

/** The 16 × 16 pet stands in 20 × 20: four rows above to jump, two columns on each side for wings and tail. */
const [SIZE, LEFT, TOP] = [20, 2, 4]
const mirrored = rows => rows.map(row => [...row].reverse().join(''))

/** '#' ink, '.' clear, ':' dither, ' ' what is behind. Parts are [rows, x, y, how far they moved]. */
function stage(...parts) {
  const cells = Array.from({ length: SIZE }, () => Array(SIZE).fill('.'))
  for (const [rows, x, y, dx = 0, dy = 0] of parts)
    rows.forEach((row, j) => [...row].forEach((cell, i) => {
      const [across, down] = [LEFT + x + dx + i, TOP + y + dy + j]
      if (cell === ' ' || !(across in cells) || !(down in cells)) return
      // The dither follows the part, or it would flicker as the part moves.
      cells[down][across] = cell === ':' ? '#.'[Math.abs(x + i + y + j) % 2] : cell
    }))
  return cells.map(row => row.join(''))
}

const HEART = [' # # ', '#####', ' ### ', '  #  ']
const SMALL_HEART = ['# #', '###', ' # ']
const heartAt = { 1: [SMALL_HEART, 6, -2], 2: [HEART, 5, -3], 3: [HEART, 6, -4] }

const OWL = {
  head: [' #            # ', ' ############## ', ...Array(6).fill('################'), ' #####.##.##### ', ' ############## '],
  flatHead: ['                ', ' ############## ', ...Array(6).fill('################'), ' #####.##.##### ', ' ############## '],
  body: ['    ########    ', ...Array(4).fill('   ##########   '), '    ########    '],
  feet: ['##    ##'],
  wings: {
    folded: [['#::. ', '#:::.', '#:::.', ' #::.', '  ##.'], 0, 10],
    open: [['###.  ', '#::##.', '#:::#.', ' #::#.', '  ##. '], -2, 9],
    raised: [['#    ', '##   ', '#:#  ', '#::#.', ' #::.', '  ##.'], -2, 6],
  },
}
/** Its eyes stay gauges in every pose: the lids and the needles do the acting. */
const gauge = (...needle) => ['  ..  ', ' .##. ', '.####.', '.####.', ' .##. ', '  ..  ']
  .map((row, y) => [...row].map((cell, x) => (needle.some(([nx, ny]) => nx === x && ny === y) ? '.' : cell)).join(''))
const NEEDLES = {
  '\\': gauge([2, 2], [3, 3]), '|': gauge([3, 2], [3, 3]), '/': gauge([3, 2], [2, 3]), '-': gauge([2, 3], [3, 3]),
  you: gauge([2, 2], [3, 2], [2, 3], [3, 3]), down: gauge([2, 3], [3, 3], [2, 4], [3, 4]),
}
const owlEyes = {
  ...Object.fromEntries(Object.entries(NEEDLES).map(([name, eye]) => [name, [eye, eye]])),
  shut: Array(2).fill(['      ', '      ', '      ', '.####.', ' .##. ', '  ..  ']),
  half: Array(2).fill(['      ', '      ', '......', '.#..#.', ' .##. ', '  ..  ']),
  low: Array(2).fill(['      ', '      ', '      ', '......', ' .##. ', '  ..  ']),
  glad: Array(2).fill(['  ..  ', ' .##. ', '.#..#.', '......', '      ', '      ']),
  sad: [['      ', '   .. ', ' ..##.', '.#.##.', ' .##. ', '  ..  '], mirrored(['      ', '   .. ', ' ..##.', '.#.##.', ' .##. ', '  ..  '])],
  sadder: [['      ', '   .. ', ' ..##.', '.##.#.', ' .##. ', '  ..  '], mirrored(['      ', '   .. ', ' ..##.', '.##.#.', ' .##. ', '  ..  '])],
}
/** head: [x, y], body: down, up: off the ground, wings: [left, right]. */
function owl({ eyes, head = [0, 0], body = 0, up = 0, side = 0, wings = ['folded', 'folded'], isFlat, heart, foot }) {
  const [hx, hy] = [head[0] + side, head[1] - up]
  const wing = (name, isRight) => {
    const [rows, x, y] = OWL.wings[name]
    return isRight ? [mirrored(rows), 16 - x - rows[0].length, y, side, body - up] : [rows, x, y, side, body - up]
  }
  const feet = foot ? [[['##'], foot === 'left' ? 10 : 4, 15, side, -up]] : [[OWL.feet, 4, 15, side, -up]]
  return stage(
    ...feet, [OWL.body, 0, 9, side, body - up], wing(wings[0]), wing(wings[1], true),
    [isFlat ? OWL.flatHead : OWL.head, 0, 0, hx, hy], [owlEyes[eyes][0], 1, 2, hx, hy], [owlEyes[eyes][1], 9, 2, hx, hy],
    ...(heart ? [heartAt[heart]] : []),
  )
}

const CAT = {
  ears: ['  #          #  ', '  ##        ##  ', '  ###      ###  '],
  flatEars: ['                ', '                ', ' ##          ## '],
  twitch: ['  #             ', '  ##        ### ', '  ###      #### '],
  head: ['  ############  ', ...Array(5).fill(' ############## '), '######.##.######', ' ######..###### ', '# ############ #'],
  body: ['   ##########   ', '   ##########   ', '  #:########:#  ', '  #:##.##.##:#  ', '  ####.##.####  '],
  paw: [' ##. ', '####.', '####.', ' ###.', '  ###', '   ##'],
  tails: {
    rest: [' #  ', ' #  ', '#   '], low: ['    ', ' #  ', '##  '], out: ['   #', '  # ', '##  '],
    up: ['   #', '   #', '  # ', '  # ', '##  '], curl: ['   #', '   #', '  # ', '##  '],
  },
}
const catEye = (...rows) => [rows, rows]
const catEyes = {
  '\\': catEye('   ', '...', '#..', '#..', '...'), '/': catEye('   ', '...', '..#', '..#', '...'), '|': catEye('   ', '...', '.#.', '.#.', '...'),
  you: catEye('...', '...', '.#.', '.#.', '...'), down: catEye('   ', '...', '...', '.#.', '.#.'),
  shut: catEye('   ', '   ', '. .', ' . ', '   '), half: catEye('   ', '   ', '...', '.#.', '...'), low: catEye('   ', '   ', '   ', '...', '.#.'),
  glad: catEye('   ', '...', '.#.', '. .', '   '),
  sad: [['   ', '  .', ' ..', '.#.', '...'], ['   ', '.  ', '.. ', '.#.', '...']],
  sadder: [['   ', '  .', ' ..', '#..', '...'], ['   ', '.  ', '.. ', '#..', '...']],
}
catEyes['-'] = catEyes['|']
function cat({ eyes, head = [0, 0], body = 0, up = 0, side = 0, tail = 'rest', paw, isFlat, twitches, heart }) {
  const [hx, hy] = [head[0] + side, head[1] - up]
  const rows = CAT.tails[tail]
  const ears = isFlat ? CAT.flatEars : twitches ? CAT.twitch : CAT.ears
  return stage(
    [CAT.body.toSpliced(3, body), 0, 11 + body, side, -up], [rows, 14, 16 - rows.length, side, -up],
    [ears, 0, 0, hx, hy], [CAT.head, 0, 3, hx, hy], [catEyes[eyes][0], 3, 4, hx, hy], [catEyes[eyes][1], 10, 4, hx, hy],
    ...(paw === undefined ? [] : [[CAT.paw, -2, 8, side, paw - up]]), ...(heart ? [heartAt[heart]] : []),
  )
}

const play = (draw, ...frames) => frames.map(([ms, pose]) => [draw(pose), ms])
/** The 16 × 16 drawing as it is, on the bigger stage. */
const standing = frames => frames.map(([rows, ms]) => [stage([rows, 0, 0]), ms])
const [fold, open, raised] = [['folded', 'folded'], ['open', 'open'], ['raised', 'raised']]

export const POSES = {
  owl: {
    // Stretches, waves twice, then looks down at the request and back.
    alert: play(owl,
      [700, { eyes: 'you' }], [90, { eyes: 'you', head: [0, 1] }], [80, { eyes: 'you', wings: ['folded', 'open'] }],
      [170, { eyes: 'you', head: [0, -1], wings: ['folded', 'raised'] }], [100, { eyes: 'you', head: [0, -1], wings: ['folded', 'open'] }],
      [170, { eyes: 'you', head: [0, -1], wings: ['folded', 'raised'] }], [100, { eyes: 'you', wings: ['folded', 'open'] }],
      [90, { eyes: 'you', head: [0, 1] }], [450, { eyes: 'you' }], [750, { eyes: 'down', head: [0, 1] }]),
    // Crouch, leap, hang, land and settle.
    happy: play(owl,
      [150, { eyes: 'glad', head: [0, 2], body: 1 }], [50, { eyes: 'glad', up: 1, wings: open }], [70, { eyes: 'glad', up: 3, wings: raised }],
      [110, { eyes: 'glad', up: 4, wings: raised }], [70, { eyes: 'glad', up: 3, wings: open }], [50, { eyes: 'glad', up: 1, wings: raised }],
      [110, { eyes: 'glad', head: [0, 2], body: 1, wings: open }], [80, { eyes: 'glad', head: [0, 1] }], [420, { eyes: 'glad' }]),
    // Looks to each side with its tufts down, and shivers.
    worried: play(owl,
      [520, { eyes: 'sad', isFlat: true, head: [-1, 1] }], [70, { eyes: 'sad', isFlat: true, head: [0, 1] }], [520, { eyes: 'sadder', isFlat: true, head: [1, 1] }],
      [70, { eyes: 'sad', isFlat: true, head: [0, 1] }], ...[-1, 0, -1, 0].map(side => [60, { eyes: 'sadder', isFlat: true, side, head: [0, 1] }]), [480, { eyes: 'sad', isFlat: true, head: [0, 1] }]),
    // Nods off by steps, catches itself and shakes its head.
    tired: play(owl,
      [650, { eyes: 'half' }], [380, { eyes: 'half', head: [0, 1] }], [300, { eyes: 'low', head: [0, 2] }], [700, { eyes: 'low', head: [0, 3], body: 1 }],
      [130, { eyes: 'you', head: [0, -1], wings: open }], [240, { eyes: 'you' }], [80, { eyes: '|', head: [-1, 0] }], [80, { eyes: '|', head: [1, 0] }], [80, { eyes: '|', head: [-1, 0] }], [300, { eyes: '-' }]),
    // Leans from side to side under a rising heart.
    love: play(owl,
      [160, { eyes: 'glad', head: [0, 1] }], [260, { eyes: 'glad', head: [-1, 1], heart: 1 }], [300, { eyes: 'glad', head: [-1, 1], heart: 2 }], [140, { eyes: 'glad', head: [0, 1], heart: 2 }],
      [320, { eyes: 'glad', head: [1, 1], heart: 3 }], [260, { eyes: 'glad', head: [1, 1] }]),
    // The needles sweep and settle; a foot keeps the time.
    work: play(owl,
      [300, { eyes: '\\' }], [150, { eyes: '\\', foot: 'left' }], [60, { eyes: '|' }], [300, { eyes: '/' }], [150, { eyes: '/', foot: 'right' }], [60, { eyes: '|' }]),
    // Breathes, turns its head as owls do, blinks and ruffles its wings.
    awake: play(owl,
      [900, { eyes: '/' }], [700, { eyes: '/', head: [0, 1] }], [600, { eyes: '/' }], [130, { eyes: 'shut' }], [80, { eyes: '|' }], [800, { eyes: '\\', head: [-1, 0] }], [80, { eyes: '|' }],
      [800, { eyes: '/', head: [1, 0] }], [100, { eyes: '/' }], [130, { eyes: 'shut', head: [0, 1] }], [90, { eyes: '/', wings: open }], [90, { eyes: '/', head: [0, 1] }], [90, { eyes: '/', wings: open }], [500, { eyes: '/', wings: fold }]),
    nap: standing(PETS.owl.nap),
  },
  cat: {
    alert: play(cat,
      [700, { eyes: 'you' }], [90, { eyes: 'you', head: [0, 1], tail: 'low' }], [150, { eyes: 'you', paw: 1, tail: 'out' }], [150, { eyes: 'you', paw: -1, tail: 'up' }], [130, { eyes: 'you', paw: 1, tail: 'up' }],
      [150, { eyes: 'you', paw: -1, tail: 'up' }], [130, { eyes: 'you', paw: 1, tail: 'out' }], [450, { eyes: 'you' }], [750, { eyes: 'down', head: [0, 1], tail: 'low' }]),
    happy: play(cat,
      [150, { eyes: 'glad', head: [0, 2], body: 1, tail: 'low' }], [50, { eyes: 'glad', up: 1, tail: 'out' }], [70, { eyes: 'glad', up: 3, tail: 'low' }], [110, { eyes: 'glad', up: 4, tail: 'low' }],
      [70, { eyes: 'glad', up: 3, tail: 'out' }], [50, { eyes: 'glad', up: 1, tail: 'up' }], [110, { eyes: 'glad', head: [0, 2], body: 1, tail: 'up' }], [80, { eyes: 'glad', head: [0, 1], tail: 'up' }], [210, { eyes: 'glad', tail: 'curl' }], [210, { eyes: 'glad', tail: 'up' }]),
    worried: play(cat,
      [520, { eyes: 'sad', isFlat: true, head: [-1, 1], tail: 'low' }], [70, { eyes: 'sad', isFlat: true, head: [0, 1], tail: 'low' }], [520, { eyes: 'sadder', isFlat: true, head: [1, 1], tail: 'low' }],
      [70, { eyes: 'sad', isFlat: true, head: [0, 1], tail: 'low' }], ...[-1, 0, -1, 0].map(side => [60, { eyes: 'sad', isFlat: true, side, head: [0, 1], tail: 'low' }]), [480, { eyes: 'sad', isFlat: true, head: [0, 1], tail: 'low' }]),
    tired: play(cat,
      [650, { eyes: 'half' }], [380, { eyes: 'half', head: [0, 1] }], [300, { eyes: 'low', head: [0, 2], tail: 'low' }], [700, { eyes: 'low', head: [0, 3], tail: 'low' }],
      [130, { eyes: 'you', head: [0, -1], tail: 'up' }], [240, { eyes: 'you', tail: 'up' }], [80, { eyes: '|', head: [-1, 0], tail: 'out' }], [80, { eyes: '|', head: [1, 0], tail: 'out' }], [80, { eyes: '|', head: [-1, 0] }], [300, { eyes: '|' }]),
    love: play(cat,
      [160, { eyes: 'glad', head: [0, 1] }], [260, { eyes: 'glad', head: [-1, 1], heart: 1, tail: 'out' }], [300, { eyes: 'glad', head: [-1, 1], heart: 2, tail: 'up' }], [140, { eyes: 'glad', head: [0, 1], heart: 2, tail: 'curl' }],
      [320, { eyes: 'glad', head: [1, 1], heart: 3, tail: 'up' }], [260, { eyes: 'glad', head: [1, 1], tail: 'out' }]),
    work: play(cat, [320, { eyes: '\\' }], [130, { eyes: '\\', tail: 'out' }], [80, { eyes: '|', tail: 'low' }], [320, { eyes: '/' }], [130, { eyes: '/', tail: 'out' }], [80, { eyes: '|', tail: 'low' }]),
    awake: play(cat,
      [900, { eyes: '|' }], [700, { eyes: '|', head: [0, 1] }], [600, { eyes: '|' }], [130, { eyes: 'shut' }], [80, { eyes: '|' }], [800, { eyes: '\\', head: [-1, 0], tail: 'low' }], [80, { eyes: '|' }],
      [500, { eyes: '/', head: [1, 0] }], [90, { eyes: '/', head: [1, 0], twitches: true }], [90, { eyes: '/', head: [1, 0] }], [90, { eyes: '/', head: [1, 0], twitches: true }], [500, { eyes: '/', head: [1, 0], tail: 'out' }], [130, { eyes: 'shut' }]),
    nap: standing(PETS.cat.nap),
  },
}
