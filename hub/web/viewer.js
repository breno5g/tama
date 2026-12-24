import { byId, element, failureOf, request } from './hub.js'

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

/** Opens a file as Claude mentioned it: "src/a.rs:12", from the folder `dir`. An exact path has no line. */
export async function openFile(dir, mentioned, isExact = false) {
  const [, path, line] = isExact ? [mentioned, mentioned] : mentioned.match(/^(.*?)(?::(\d+))?(?::\d+|-\d+)?$/)
  const opening = latest = Symbol(path)
  open(path, element('p', {}, 'Abrindo…'))
  try {
    const response = await request(`/api/files?${new URLSearchParams({ dir, path })}`)
    if (!response.ok) throw new Error(await failureOf(response))
    const isImage = response.headers.get('Content-Type').startsWith('image/')
    const file = await (isImage ? response.blob() : response.json())
    if (latest !== opening || !viewer.open) return
    if (isImage) return openImage(URL.createObjectURL(file), path)
    showText(file, Number(line))
  } catch (error) {
    if (latest === opening) content.replaceChildren(element('p', {}, error.message))
  }
}

function showText({ path, text, is_clipped }, target) {
  const lines = text.replace(/\n$/, '').split('\n').map((line, index) =>
    element('div', { className: index + 1 === target ? 'target' : '' }, element('span', { className: 'number' }, `${index + 1}`), line || ' '))
  open(path, element('div', { className: 'lines' }, ...lines))
  if (is_clipped) content.append(element('p', {}, 'O resto não aparece aqui: o arquivo é grande demais.'))
  lines[target - 1]?.scrollIntoView({ block: 'center' })
}
