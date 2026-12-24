import { highlight } from './highlight.js'
import { byId, element, failureOf, request } from './hub.js'
import { colouredLine, markdown } from './markdown.js'

const viewer = byId('viewer')
const content = byId('viewer-content')
let latest

/** Shows something over the page, until the back button of the phone or of the viewer. */
function open(title, ...nodes) {
  byId('viewer-title').textContent = title
  content.replaceChildren(...nodes)
  if (viewer.open) return
  viewer.showModal()
  // Going back must close it and stay on the same session.
  history.pushState(null, '', location.href)
}

addEventListener('popstate', () => { if (viewer.open) viewer.close() })
viewer.oncancel = event => {
  event.preventDefault()
  history.back()
}
byId('viewer-close').onclick = () => history.back()

export function openImage(src, title) {
  const image = element('img', { src, alt: title })
  // From fitting the screen to its own size, and back.
  const zoom = element('button', { type: 'button', className: 'zoom', ariaLabel: 'Alternar o tamanho', onclick: () => zoom.classList.toggle('full') }, image)
  open(title, zoom)
}

/** HTML that Claude wrote, where it reaches neither this page nor the network. */
export function openVisual(html, title = 'Visual') {
  open(title, visualFrame(html))
}

function visualFrame(html) {
  const frame = element('iframe', { src: '/visual.html', title: 'Visual do Claude', onload: () => frame.contentWindow.postMessage(html, '*') })
  frame.setAttribute('sandbox', 'allow-scripts')
  return frame
}

/** Opens a file as Claude mentioned it: "src/a.rs:12", from the folder `dir`. An exact path has no line.
 * With a `title`, it shows that instead of the path, and the file ready instead of its text. */
export function openFile(dir, mentioned, isExact = false, title = undefined) {
  const [, path, line] = isExact ? [mentioned, mentioned] : mentioned.match(/^(.*?)(?::(\d+))?(?::\d+|-\d+)?$/)
  return openFrom('/api/files', { dir, path }, Number(line), title)
}

/** A file as it was in a commit. `path` starts at the root of the repository. */
export const openOldFile = (dir, hash, path) => openFrom('/api/git/file', { dir, hash, path })

async function load(source, params) {
  const response = await request(`${source}?${new URLSearchParams(params)}`)
  if (!response.ok) throw new Error(await failureOf(response))
  return response.headers.get('Content-Type').startsWith('image/') ? URL.createObjectURL(await response.blob()) : response.json()
}

async function openFrom(source, params, line, title) {
  const { path } = params
  const opening = latest = Symbol(path)
  const isCurrent = () => latest === opening && viewer.open
  open(title ?? path, element('p', {}, 'Abrindo…'))
  try {
    const file = await load(source, params)
    if (!isCurrent()) return
    if (typeof file === 'string') openImage(file, title ?? path)
    else if (file.media) await openMedia(file, isCurrent)
    else if (file.pages) openPdf(file)
    else showText(file, line, title)
  } catch (error) {
    if (latest === opening) content.replaceChildren(element('p', {}, error.message))
  }
}

/** Plays while it arrives, by a link of its own: a player cannot send the token. */
async function openMedia({ path, media }, isCurrent) {
  const response = await request('/api/downloads', { method: 'POST', body: JSON.stringify({ path }) })
  if (!response.ok) throw new Error(await failureOf(response))
  const { url } = await response.json()
  if (!isCurrent()) return
  const failed = element('p', { role: 'alert', hidden: true }, 'Este aparelho não toca este formato, ou o link venceu. Abra de novo ou baixe em Arquivos.')
  open(path, element(media, { src: url, controls: true, onerror: () => { failed.hidden = false } }), failed)
}

const pages = new IntersectionObserver(seen => seen.filter(({ isIntersecting }) => isIntersecting).forEach(({ target }) => {
  pages.unobserve(target)
  target.load()
}), { rootMargin: '100%' })

function openPdf({ path, pages: count }) {
  open(path, ...Array.from({ length: count }, (_, index) => {
    const page = element('div', { className: 'pdf-page' }, `Página ${index + 1} de ${count}`)
    page.load = async () => {
      try {
        page.replaceChildren(element('img', { src: await load('/api/files/pdf', { path, page: index + 1 }), alt: `Página ${index + 1} de ${count}` }))
      } catch (error) {
        page.textContent = error.message
      }
    }
    pages.observe(page)
    return page
  }))
}

/** Shows the images of the computer that a message mentions. The button that opens each one stays. */
export function showPictures(message, dir) {
  for (const link of message.querySelectorAll('.picture-link')) {
    load('/api/files', { dir, path: link.value }).then(src => {
      if (typeof src === 'string') link.replaceChildren(element('img', { src, alt: link.textContent }))
    }).catch(error => console.warn(link.value, error))
  }
}

/** How a file looks when it is ready, for those that are more than their text. */
const READY = {
  md: text => element('div', {}, ...markdown(text)),
  svg: text => element('img', { src: URL.createObjectURL(new Blob([text], { type: 'image/svg+xml' })), alt: 'Desenho' }),
  html: visualFrame,
}

/** The address of an image of the computer, to show it. */
export async function pictureAt(dir, path) {
  const file = await load('/api/files', { dir, path })
  if (typeof file === 'string') return file
  if (!/\.svg$/i.test(path) || file.is_clipped) throw new Error('Não consigo mostrar esta imagem.')
  return READY.svg(file.text).src
}

/** The start of a file as it looks when it is ready, for one whose kind has more than text. */
export async function readyFile(path) {
  const file = await load('/api/files', { dir: '/', path })
  if (typeof file === 'string') return element('img', { src: file, alt: '' })
  if (file.pages) return element('img', { src: await load('/api/files/pdf', { path, page: 1 }), alt: '' })
  const ready = READY[path.split('.').pop().toLowerCase()]
  if (!ready || file.is_clipped) throw new Error('Toque para abrir.')
  return ready(file.text)
}

function showText({ path, text, is_clipped }, target, title) {
  const extension = path.split('.').pop().toLowerCase()
  // Made only when it is seen: a page with its images inside is a very long text.
  const source = () => element('div', { className: 'lines' }, ...highlight(text.replace(/\n$/, ''), extension).map((line, index) =>
    element('div', { className: index + 1 === target ? 'target' : '' }, element('span', { className: 'number' }, `${index + 1}`), ...(line.length ? colouredLine(line) : [' ']))))
  const ready = !is_clipped && READY[extension]
  let isReady = Boolean(ready && title)
  let shown = isReady ? ready(text) : source()
  const label = () => isReady ? 'Ver o código' : 'Ver pronto'
  const toggle = element('button', { type: 'button', onclick: () => {
    isReady = !isReady
    const next = isReady ? ready(text) : source()
    shown.replaceWith(next)
    shown = next
    toggle.textContent = label()
  } }, label())
  open(title ?? path, ...(ready ? [toggle] : []), shown)
  if (is_clipped) content.append(element('p', {}, 'O resto não aparece aqui: o arquivo é grande demais.'))
  content.querySelector('.target')?.scrollIntoView({ block: 'center' })
}
