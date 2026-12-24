import { TOKEN_LINK, appLink, byId, element, projectName, send, stream } from './hub.js'
import { holdComposer, openChat, showAgents, suggest } from './chat.js'
import { openCode } from './code.js'
import { closePane, followPanes, paneById, paneOf } from './panes.js'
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
/** 'chat', 'terminal' or 'code'. */
let view = 'chat'
let isStopping = false

const openPaneId = () => location.hash.match(/^#\/p\/(\d+)$/)?.[1]
const openSession = () => location.hash.match(/^#\/s\/([\w-]+)(?:\/a\/[\w-]+)?$/)?.[1]
const openAgent = () => location.hash.match(/^#\/s\/[\w-]+\/a\/([\w-]+)$/)?.[1]

const ALMOST_FULL_PERCENT = 80

// "claude-opus-5-6[1m]" → "Opus 5.6"
function modelName(model) {
  const [, name, major, minor] = model.match(/^claude-([a-z]+)-(\d+)(?:-(\d{1,2})(?!\d))?/) ?? []
  return name ? `${name[0].toUpperCase()}${name.slice(1)} ${[major, minor].filter(Boolean).join('.')}` : model
}

function about({ model, context_percent: percent }) {
  const isKnown = Number.isInteger(percent)
  return element('span', { className: percent >= ALMOST_FULL_PERCENT ? 'almost-full' : '' },
    [model && modelName(model), isKnown && `contexto ${percent}% usado`].filter(Boolean).join(' · '))
}

function sessionLink(session) {
  return element('li', {}, element('a', { href: `#/s/${session.id}` },
    element('strong', {}, projectName(session.cwd)),
    element('p', {}, (session.last_message ?? session.last_prompt ?? '').slice(0, 200)),
    element('small', {}, about(session))))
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
  const paneId = openPaneId()
  const pane = paneId && paneById(Number(paneId))
  if (pane?.claude) {
    // Claude started in this pane: from here on it has a chat too.
    view = 'terminal'
    location.replace(`#/s/${pane.claude}`)
    return
  }
  document.body.classList.toggle('in-session', Boolean(openSession() || paneId))
  byId('home').hidden = Boolean(openSession() || paneId)
  for (const part of ['show-chat', 'mute']) byId(part).hidden = Boolean(paneId)
  byId('close-pane').hidden = !(paneId ? pane : paneOf(openSession()))
  if (paneId) renderPane(paneId, pane)
  else renderSession(openSession())
}

function renderPane(id, pane) {
  showRequests(state, id)
  // Without Claude there is no chat.
  const shown = view === 'code' ? 'code' : 'terminal'
  for (const part of ['back', 'views']) byId(part).hidden = false
  byId('stop').hidden = true
  showParts(shown)
  byId('title').textContent = pane ? `${projectName(pane.cwd)} · ${pane.command}` : 'Terminal'
  openChat(undefined)
  openTerminal(shown === 'terminal' ? `/api/panes/${id}` : undefined)
  openCode(shown === 'code' ? pane?.cwd : undefined)
}

function renderSession(id) {
  const session = state.sessions.find(each => each.id === id)
  showRequests(state, id)
  for (const part of ['back', 'views']) byId(part).hidden = !id
  const agent = id && openAgent()
  showParts(id && (agent ? 'chat' : view))
  if (agent) byId('views').hidden = byId('composer').hidden = true
  byId('back').href = agent ? `#/s/${id}` : '#/'
  byId('back').textContent = agent ? '‹ Conversa' : '‹ Sessões'
  byId('stop').hidden = session?.status !== 'working' || !session.has_terminal
  byId('stop').disabled = isStopping
  byId('mute').disabled = !session
  byId('mute').textContent = session?.is_muted ? 'Voltar a avisar' : 'Silenciar'
  byId('title').textContent = !id ? 'tama' : session ? `${projectName(session.cwd)} · ${STATUS[session.status]}` : 'Sessão encerrada'
  document.title = state.requests.length ? `(${state.requests.length}) tama` : 'tama'
  const isChat = agent || view === 'chat'
  openChat(isChat ? id : undefined, agent || undefined, session?.cwd)
  if (isChat) showAgents(session?.updated_at)
  if (id && isChat) {
    holdComposer(whyHeld(session))
    suggest(session?.suggestion)
    // What is known is about the session, not about its subagents.
    byId('model').replaceChildren(...(session && !agent ? [about(session)] : []))
  }
  if (!id) showSessions()
  if (agent) byId('title').textContent = 'Subagente'
  openTerminal(id && !agent && view === 'terminal' ? `/api/sessions/${id}` : undefined)
  openCode(id && !agent && view === 'code' ? session?.cwd : undefined, id, session?.updated_at)
}

const PARTS = { chat: ['about', 'chat', 'composer'], terminal: ['screen', 'keyboard'], code: ['code'] }

function showParts(shown) {
  for (const [name, parts] of Object.entries(PARTS)) {
    for (const part of parts) byId(part).hidden = name !== shown
    byId(`show-${name}`).setAttribute('aria-pressed', name === shown)
  }
  if (shown !== 'chat') byId('to-end').hidden = true
}

for (const name of Object.keys(PARTS)) {
  byId(`show-${name}`).onclick = () => {
    view = name
    render()
  }
}
const STATUS_LINE = { chat: 'composer-status', terminal: 'keyboard-status', code: 'code-status' }
function showFailure(failure) {
  if (failure) byId(STATUS_LINE[openPaneId() && view === 'chat' ? 'terminal' : view]).textContent = failure
}
byId('mute').onclick = async () => {
  const session = state.sessions.find(each => each.id === openSession())
  showFailure(await send(`/api/sessions/${session.id}/mute`, { is_muted: !session.is_muted }))
}
byId('close-pane').onclick = async () => {
  const pane = openPaneId() ? paneById(Number(openPaneId())) : paneOf(openSession())
  if (pane) showFailure(await closePane(pane))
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

followPanes(render)
while ((await stream('/api/events', update))?.status !== 401) {
  setConnection('Sem conexão com o hub. Tentando de novo…')
  await new Promise(resolve => setTimeout(resolve, RETRY_MS))
}
setConnection('Acesso não autorizado. Rode "tama-hub pair" no PC e leia o QR code.')
