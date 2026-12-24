import { byId, element } from './hub.js'

const KINDS = [['claude', 'Do Claude'], ['sent', 'Enviadas'], ['tool', 'Ferramentas']]
const dialog = byId('gallery')
const kinds = byId('gallery-kinds')
const grid = byId('gallery-grid')
const slides = byId('gallery-slides')
const strip = byId('gallery-strip')
/** All of them, those of the kind on screen, and which one is open, if any. */
let pictures = []
let list = []
let index
let goTo
/** Opened from the conversation, on one picture: going back leads there. */
let isDirect = false

const waiting = new IntersectionObserver(seen => seen.filter(({ isIntersecting }) => isIntersecting).forEach(({ target }) => {
  waiting.unobserve(target)
  target.load()
}), { rootMargin: '50%' })

/** Fills `box` with the picture when it is about to be seen. */
export function lazy(picture, box) {
  box.load = async () => {
    try {
      picture.src ??= picture.load()
      box.replaceChildren(element('img', { src: await picture.src, alt: picture.title }))
    } catch (error) {
      picture.src = undefined
      box.replaceChildren(element('span', { className: 'missing' }, error.message))
    }
  }
  waiting.observe(box)
  return box
}
const thumb = picture => lazy(picture, element('span', { className: 'thumb' }))

function showGrid() {
  index = undefined
  isDirect = false
  byId('gallery-one').hidden = true
  grid.hidden = false
  const present = KINDS.filter(([kind]) => pictures.some(picture => picture.kind === kind))
  kinds.hidden = present.length < 2
  kinds.replaceChildren(...present.map(([kind, name]) => element('label', {},
    element('input', { type: 'radio', name: 'gallery-kind', checked: kind === list[0].kind, onchange: () => { choose(kind); showGrid() } }), name)))
  byId('gallery-title').textContent = 'Imagens'
  byId('gallery-place').textContent = `${list.length}`
  grid.replaceChildren(...list.map((picture, at) => element('button', { type: 'button', onclick: () => showOne(at) },
    thumb(picture), element('span', { className: 'caption' }, picture.title))))
}

const choose = kind => { list = pictures.filter(picture => picture.kind === kind) }

/** The names follow the slides, however they moved. */
function follow(at) {
  if (at === index || !list[at]) return
  index = at
  byId('gallery-title').textContent = list[at].title
  byId('gallery-place').textContent = `${at + 1} de ${list.length}`
  for (const [each, button] of [...strip.children].entries()) button.setAttribute('aria-pressed', each === at)
  strip.children[at].scrollIntoView({ block: 'nearest', inline: 'center' })
  slides.querySelector('.full')?.classList.remove('full')
}
const slideTo = at => { slides.scrollLeft = at * slides.clientWidth }

function showOne(at) {
  grid.hidden = kinds.hidden = true
  byId('gallery-one').hidden = false
  slides.replaceChildren(...list.map(picture => {
    // From fitting the screen to its own size, and back.
    const zoom = lazy(picture, element('button', { type: 'button', className: 'zoom', ariaLabel: `Alternar o tamanho: ${picture.title}`, onclick: () => zoom.classList.toggle('full') }))
    return element('div', { className: 'slide' }, zoom)
  }))
  strip.replaceChildren(...list.map((picture, each) => {
    const button = thumb(picture)
    return element('button', { type: 'button', ariaLabel: `${each + 1}: ${picture.title}`, onclick: () => slideTo(each) }, button)
  }))
  index = undefined
  slideTo(at)
  follow(at)
}

slides.addEventListener('scroll', () => { if (index !== undefined) follow(Math.round(slides.scrollLeft / slides.clientWidth)) })
// Turning the screen changes the width of each one.
new ResizeObserver(() => { if (index !== undefined) slideTo(index) }).observe(slides)

/** Opens on `picture`, or on all of them. `onGoTo` shows one in the conversation. */
export function openGallery(all, picture, onGoTo) {
  pictures = all
  goTo = onGoTo
  choose((picture ?? all[0]).kind)
  dialog.showModal()
  if (!picture) return showGrid()
  isDirect = true
  showOne(list.indexOf(picture))
}

byId('gallery-close').onclick = () => dialog.close()
byId('gallery-all').onclick = showGrid
byId('gallery-find').onclick = () => {
  const picture = list[index]
  dialog.close()
  goTo(picture)
}
// Back leads from one picture to all of them, where it was opened there.
dialog.oncancel = event => {
  if (index === undefined || isDirect) return
  event.preventDefault()
  showGrid()
}
dialog.onclose = () => {
  index = undefined
  for (const box of [grid, slides, strip]) box.replaceChildren()
}
