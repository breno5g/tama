import { byId, element, failureOf, previewPlace, request } from './hub.js'
import { nameOfPage } from './preview.js'
import { openFile, readyFile } from './viewer.js'

const PICTURE = /\.(avif|gif|jpe?g|png|svg|webp)$/i
const HAS_PREVIEW = /\.(avif|gif|html|jpe?g|md|pdf|png|svg|webp)$/i
const isPath = show => show.startsWith('/')
export const isPicture = show => isPath(show) && PICTURE.test(show)

/** Opens, over the whole screen, what `tama-hub show` was given. */
export function openShown({ show, text }) {
  if (isPath(show)) return openFile('/', show, true, text)
  nameOfPage.set(previewPlace(show), text)
  location.hash = previewPlace(show)
}

/** The page of a local server, as this device may open it. */
async function pageFrame(address) {
  const { port, pathname, search } = new URL(address)
  const response = await request('/api/previews', { method: 'POST', body: JSON.stringify({ port: Number(port || 80), path: pathname + search }) })
  if (!response.ok) throw new Error(await failureOf(response))
  const frame = element('iframe', { title: address, src: (await response.json()).url })
  frame.sandbox = 'allow-scripts allow-same-origin'
  return frame
}

function kindOfShown(show) {
  if (!isPath(show)) return `Página · ${new URL(show).host}`
  if (isPicture(show)) return 'Imagem'
  return show.endsWith('.html') ? 'Página' : show.split('/').pop()
}

/** Its place in the conversation, with a preview that comes when it is `load`ed. */
export function shownCard(shown) {
  const { show, text } = shown
  const card = element('article', { className: 'shown' })
  const preview = element('div', { className: 'shown-preview' })
  // Only to look at: a tap anywhere opens it.
  preview.inert = true
  if (!isPath(show) || HAS_PREVIEW.test(show)) card.append(preview)
  card.append(element('button', { type: 'button', onclick: () => openShown(shown) }, element('strong', {}, text), element('small', {}, kindOfShown(show))))
  card.load = async () => {
    if (!preview.isConnected) return
    try {
      preview.replaceChildren(await (isPath(show) ? readyFile(show) : pageFrame(show)))
    } catch (error) {
      preview.replaceChildren(element('p', {}, error.message))
    }
  }
  return card
}
