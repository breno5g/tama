import { TOKEN_LINK, appLink, byId, element, projectName, send, stream } from './hub.js'
import { holdComposer, openChat, suggest } from './chat.js'
import { showRequests } from './requests.js'
import { openTerminal } from './terminal.js'

const GROUPS = [
  ['waiting', 'Esperando você'],
  ['failed', 'Falhou'],
  ['done', 'Terminou'],
  ['working', 'Trabalhando'],
  ['idle', 'Parado'],
]
const STATUS = Object.fromEntries(GROUPS)
const RETRY_MS = 1_000

let state = { sessions: [], requests: [] }
let isTerminal = false
let isStopping = false

const openSession = () => location.hash.match(/^#\/s\/([\w-]+)$/)?.[1]

function sessionLink(session) {
  return element('li', {}, element('a', { href: `#/s/${session.id}` },
    element('strong', {}, projectName(session.cwd)),
    element('p', {}, (session.last_message ?? session.last_prompt ?? '').slice(0, 200))))
}

function showSessions() {
  const groups = GROUPS
    .map(([status, title]) => [title, state.sessions.filter(session => session.status === status)])
    .filter(([, sessions]) => sessions.length)
    .flatMap(([title, sessions]) => [
      element('h2', {}, `${title} (${sessions.length})`),
      element('ul', {}, ...sessions.map(sessionLink)),
    ])
  byId('sessions').replaceChildren(...(groups.length
    ? groups
    : [element('p', {}, 'Nenhuma sessão ainda. Ela aparece aqui no primeiro prompt.')]))
}

function whyHeld(session) {
  if (!session) return 'Esta sessão terminou.'
  if (!session.has_terminal) return 'Só leitura: esta sessão não está no tmux. Se o setup é novo, reinicie-a.'
  if (session.status === 'waiting') return 'O Claude espera uma resposta acima.'
  return ''
}

function render() {
  const id = openSession()
  const session = state.sessions.find(each => each.id === id)
  showRequests(state, id)
  document.body.classList.toggle('in-session', Boolean(id))
  byId('sessions').hidden = Boolean(id)
  for (const part of ['back', 'views']) byId(part).hidden = !id
  for (const part of ['chat', 'composer']) byId(part).hidden = !id || isTerminal
  for (const part of ['screen', 'keyboard']) byId(part).hidden = !id || !isTerminal
  if (!id || isTerminal) byId('to-end').hidden = true
  byId('show-chat').setAttribute('aria-pressed', !isTerminal)
  byId('show-terminal').setAttribute('aria-pressed', isTerminal)
  byId('stop').hidden = session?.status !== 'working' || !session.has_terminal
  byId('stop').disabled = isStopping
  byId('mute').disabled = !session
  byId('mute').textContent = session?.is_muted ? 'Voltar a avisar' : 'Silenciar'
  byId('title').textContent = !id ? 'tama' : session ? `${projectName(session.cwd)} · ${STATUS[session.status]}` : 'Sessão encerrada'
  document.title = state.requests.length ? `(${state.requests.length}) tama` : 'tama'
  openChat(isTerminal ? undefined : id)
  if (id && !isTerminal) {
    holdComposer(whyHeld(session))
    suggest(session?.suggestion)
  }
  if (!id) showSessions()
  openTerminal(isTerminal ? id : undefined)
}

function showView(terminal) {
  isTerminal = terminal
  render()
}

byId('show-chat').onclick = () => showView(false)
byId('show-terminal').onclick = () => showView(true)
function showFailure(failure) {
  if (failure) byId(isTerminal ? 'keyboard-status' : 'composer-status').textContent = failure
}
byId('mute').onclick = async () => {
  const session = state.sessions.find(each => each.id === openSession())
  showFailure(await send(`/api/sessions/${session.id}/mute`, { is_muted: !session.is_muted }))
}
byId('stop').onclick = async () => {
  isStopping = true
  render()
  const failure = await send(`/api/sessions/${openSession()}/stop`)
  isStopping = false
  render()
  showFailure(failure)
}
addEventListener('hashchange', () => {
  // A QR code read again, or a notification tapped, while the page is open.
  if (TOKEN_LINK.test(location.hash)) location.reload()
  else render()
})

function setConnection(problem) {
  byId('connection').textContent = problem
  byId('connection').hidden = !problem
}

function update(latest) {
  setConnection('')
  byId('open-app').hidden = !/Android/.test(navigator.userAgent) || /tama-app/.test(navigator.userAgent)
  byId('open-app').firstElementChild.href = appLink
  state = latest
  render()
}

while ((await stream('/api/events', update))?.status !== 401) {
  setConnection('Sem conexão com o hub. Tentando de novo…')
  await new Promise(resolve => setTimeout(resolve, RETRY_MS))
}
setConnection('Acesso não autorizado. Rode "tama-hub pair" no PC e leia o QR code.')
