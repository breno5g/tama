import { icon } from './graphics.js'
import { byId, element, request } from './hub.js'

const PREVIEW_MS = 2_000
const MOST = 12
const dialog = byId('places')
const list = dialog.querySelector('ul')
const pinnedList = byId('pinned').lastElementChild

const read = name => {
  try {
    return JSON.parse(localStorage.getItem(name)) ?? []
  } catch {
    return []
  }
}
/** The terminals and sessions opened here, as `{ hash, label }`. */
let opened = read('opened')
let pinned = read('pinned')
/** Says what is at a place now: `{ label, paneId }`, or nothing when it is gone. */
let lookUp = () => undefined

function save() {
  localStorage.setItem('opened', JSON.stringify(opened))
  localStorage.setItem('pinned', JSON.stringify(pinned))
}

export function followPlaces(look) { lookUp = look }

/** Remembers the place on screen. A new one goes first; the others keep their order. */
export function visit(hash, label) {
  const known = opened.find(place => place.hash === hash)
  if (known?.label === label) return
  opened = known ? opened.map(place => place === known ? { hash, label } : place) : [{ hash, label }, ...opened].slice(0, MOST)
  save()
}

const isPinned = hash => pinned.some(place => place.hash === hash)

function togglePin(place) {
  pinned = isPinned(place.hash) ? pinned.filter(({ hash }) => hash !== place.hash) : [...pinned, place]
  save()
  show()
  showPinned()
}

function button(label, name, onclick, disabled = false) {
  return element('button', { type: 'button', className: label instanceof Element ? 'icon-btn touch' : '', ariaLabel: name, title: name, onclick, disabled }, label)
}

/** What is pinned, at the top of the list; it says when something is gone. */
export function showPinned() {
  pinnedList.replaceChildren(...pinned.map(place => {
    const now = lookUp(place.hash)
    const label = now?.label ?? place.label
    const title = element('span', { className: 'list-row-title' }, label)
    return now
      ? element('a', { className: 'list-row plain single', href: place.hash }, title)
      : element('div', { className: 'list-row plain' }, title, element('span', { className: 'list-row-meta' }, 'Não está mais aberto'),
        element('span', { className: 'list-row-end' }, button('Desafixar', `Desafixar ${label}`, () => togglePin(place))))
  }))
  byId('pinned').hidden = !pinned.length
}

function item(place, index) {
  const now = lookUp(place.hash)
  const label = now?.label ?? place.label
  const preview = element('pre', { className: 'peek' })
  if (now?.paneId !== undefined) preview.dataset.pane = now.paneId
  const move = () => {
    opened = opened.toSpliced(index, 1).toSpliced(index - 1, 0, place)
    save()
    show()
  }
  const forget = () => {
    opened = opened.filter(({ hash }) => hash !== place.hash)
    save()
    show()
  }
  const go = () => {
    dialog.close()
    location.hash = place.hash
  }
  const pin = button(icon('pin'), `${isPinned(place.hash) ? 'Desafixar' : 'Fixar'} ${label}`, () => togglePin(place))
  pin.setAttribute('aria-pressed', isPinned(place.hash))
  return element('li', { className: 'place' },
    element('button', { type: 'button', className: 'entry', onclick: go, disabled: !now },
      element('strong', {}, label), element('small', {}, now ? '' : 'não está mais aberto'), preview),
    element('div', { className: 'row' },
      button(icon('up'), `Mover ${label} para antes`, move, index === 0),
      pin,
      button(icon('close'), `Tirar ${label} daqui; ele continua aberto no PC`, forget)))
}

function show() {
  list.replaceChildren(...opened.map(item))
  byId('places-empty').hidden = opened.length > 0
  byId('places-clear').hidden = !opened.length
  peek()
}

async function peek() {
  await Promise.all([...list.querySelectorAll('[data-pane]')].map(async preview => {
    const response = await request(`/api/panes/${preview.dataset.pane}/peek`).catch(() => undefined)
    if (response?.ok) preview.textContent = (await response.json()).text
  }))
}

export async function openPlaces() {
  if (dialog.open) return
  dialog.showModal()
  show()
  while (dialog.open) {
    await new Promise(resolve => { setTimeout(resolve, PREVIEW_MS) })
    if (dialog.open && !document.hidden) await peek()
  }
}

for (const id of ['switch', 'open-places']) byId(id).onclick = openPlaces
byId('places-close').onclick = () => dialog.close()
byId('places-clear').onclick = () => {
  opened = []
  save()
  show()
}
