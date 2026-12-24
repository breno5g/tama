import { addToDraft } from './chat.js'
import { byId, confirmed, element, failureOf, projectName, request, send } from './hub.js'

const ROUTE = /^#\/preview\/(\d+)(\/.*)?$/
const dialog = byId('preview')
const status = byId('preview-status')
const form = byId('preview-comment')
const box = byId('servers')
let sessions = []
/** The server being shown: its port and page, frame, and what was pointed at. */
let shown
/** What to call a page, by its place, when it has a better name than its address. */
export const nameOfPage = new Map()
/** Where closing goes back to. */
let cameFrom = '#/pc/servers'

/** The sessions a comment can go to. */
export function followSessions(latest) {
  sessions = latest
}

async function post(path, body) {
  const response = await request(path, { method: 'POST', body: JSON.stringify(body) })
  if (!response.ok) throw new Error(await failureOf(response))
  return response.json()
}

/** "A &amp; B" as a page writes it is "A & B". Only text comes out. */
const plainTitle = title => new DOMParser().parseFromString(title.replaceAll('<', '&lt;'), 'text/html').documentElement.textContent

function serverItem({ port, pid, process, cwd, title }) {
  const name = title ? plainTitle(title) : `porta ${port}`
  const stop = async () => {
    if (!await confirmed(`Parar ${name} (${process}, porta ${port})? O processo é encerrado no PC.`, 'Parar')) return
    byId('servers-status').textContent = await send('/api/servers/stop', { port, pid }) ?? 'Pedi para parar.'
    setTimeout(showServers, 1_000)
  }
  return element('li', {},
    element('a', { href: `#/preview/${port}` }, element('strong', {}, name), element('br'),
      element('small', {}, `localhost:${port} · ${process} · ${projectName(cwd)}`)),
    element('button', { type: 'button', ariaLabel: `Parar ${name}`, onclick: stop }, 'Parar'))
}

async function showServers() {
  const list = box.querySelector('ul')
  if (!list.firstChild) byId('servers-status').textContent = 'Procurando…'
  try {
    const response = await request('/api/servers')
    if (!response.ok) throw new Error(await failureOf(response))
    const { ports, servers } = await response.json()
    list.replaceChildren(...servers.map(serverItem))
    const limit = ports === 'all' ? '' : ` Só estas portas são permitidas: ${ports === 'none' ? 'nenhuma' : ports}.`
    byId('servers-status').textContent = (servers.length ? '' : 'Nenhum servidor web seu rodando no PC.') + limit
  } catch (error) {
    byId('servers-status').textContent = error.message
  }
}

box.ontoggle = () => { if (box.open) showServers() }
byId('servers-refresh').onclick = showServers
byId('other-port').onsubmit = event => {
  event.preventDefault()
  location.hash = `#/preview/${event.target.port.value}`
}

function setPicking(isPicking) {
  shown.isPicking = isPicking
  byId('preview-pick').setAttribute('aria-pressed', isPicking)
  shown.frame.contentWindow.postMessage({ tama: isPicking ? 'pick' : 'cancel' }, '*')
  status.textContent = isPicking ? 'Toque no elemento que quer comentar.' : ''
}

async function load() {
  const { port, path } = shown
  const here = shown
  status.textContent = 'Abrindo…'
  form.hidden = true
  try {
    const { url } = await post('/api/previews', { port, path })
    if (shown !== here) return
    // Its own site apart from this page's, and it may not lead this page elsewhere.
    const frame = element('iframe', { title: `localhost:${port}`, src: url })
    frame.sandbox = 'allow-scripts allow-same-origin allow-forms allow-modals allow-popups allow-downloads'
    frame.onload = () => { if (shown?.frame === frame) setPicking(false) }
    shown.frame?.remove()
    shown.frame = frame
    byId('preview-page').append(frame)
  } catch (error) {
    if (shown === here) status.textContent = error.message
  }
}

function render() {
  const [, digits, path] = location.hash.match(ROUTE) ?? []
  const port = Number(digits)
  if (shown?.port === port && shown.path === path) return
  shown?.frame?.remove()
  shown = undefined
  if (!digits) {
    if (dialog.open) dialog.close()
    return
  }
  shown = { port, path }
  byId('preview-title').textContent = nameOfPage.get(location.hash) ?? `localhost:${port}`
  byId('preview-pick').setAttribute('aria-pressed', false)
  if (!dialog.open) dialog.showModal()
  load()
}
addEventListener('hashchange', ({ oldURL }) => {
  const before = new URL(oldURL).hash
  if (before && !ROUTE.test(before)) cameFrom = before
  render()
})
render()

const close = () => { location.hash = cameFrom }
byId('preview-close').onclick = close
dialog.oncancel = event => {
  event.preventDefault()
  close()
}
byId('preview-reload').onclick = load
byId('preview-pick').onclick = () => { if (shown?.frame) setPicking(!shown.isPicking) }
byId('preview-outside').onclick = async () => {
  try {
    const { url } = await post('/api/previews', { port: shown.port, path: shown.path })
    element('a', { href: url, target: '_blank' }).click()
  } catch (error) {
    status.textContent = error.message
  }
}

addEventListener('message', event => {
  if (!shown?.frame || event.source !== shown.frame.contentWindow || event.data?.tama !== 'picked') return
  // The page may send anything here: only short texts are taken from it.
  const [selector, text, path] = ['selector', 'text', 'path'].map(name => String(event.data[name] ?? '').replace(/\s+/g, ' ').slice(0, 300))
  shown.picked = { selector, text, path }
  setPicking(false)
  form.hidden = false
  byId('preview-element').textContent = `${selector}${text && ` · “${text.slice(0, 80)}”`}`
  const open = sessions.filter(session => session.has_terminal)
  form.session.replaceChildren(...open.map(({ id, project, last_prompt: prompt }) => element('option', { value: id }, `${project}${prompt ? `: ${prompt.slice(0, 40)}` : ''}`)))
  form.querySelector('button').disabled = !open.length
  status.textContent = open.length ? '' : 'Nenhuma sessão do Claude aberta no tmux para receber o comentário.'
  form.comment.focus()
})

form.onsubmit = event => {
  event.preventDefault()
  const { selector, text, path } = shown.picked
  const place = `No preview http://localhost:${shown.port}${path}, elemento \`${selector}\`${text && ` (“${text}”)`}:`
  addToDraft(form.session.value, `${place}\n${form.comment.value.trim()}`)
  form.comment.value = ''
  form.hidden = true
  status.replaceChildren('Está na mensagem do Chat. ', element('a', { href: `#/s/${form.session.value}` }, 'Abrir a sessão'))
}
