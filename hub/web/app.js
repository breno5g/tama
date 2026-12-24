import { becomeDevice, byId, element, isApp, projectName, send, stream, takeToken } from './hub.js'
import { followBoard, showBoard } from './board.js'
import { holdComposer, openChat, showAgents, suggest } from './chat.js'
import { openCode } from './code.js'
import './devices.js'
import './options.js'
import { arePanesKnown, closePane, followPanes, hrefOf, paneById, paneNamed, paneOf, showPanes } from './panes.js'
import { followSessions } from './preview.js'
import { showShells } from './shells.js'
import './shortcuts.js'
import { followPlaces, openPlaces, showPinned, visit } from './places.js'
import { onPrefs, pref } from './prefs.js'
import { followPrompts } from './usage.js'
import { showRequests } from './requests.js'
import { matches, onSearch } from './search.js'
import { showScripts } from './scripts.js'
import { openTerminal, showMap } from './terminal.js'

const GROUPS = [
  ['waiting', 'Esperando você'],
  ['failed', 'Falhou'],
  ['done', 'Terminou'],
  ['working', 'Trabalhando'],
  ['idle', 'Parado'],
]
const STATUS = Object.fromEntries(GROUPS)
const RETRY_MS = 1_000
const AUTO_ARCHIVE_SECS = 3 * 60 * 60

let state = { sessions: [], requests: [] }
/** 'chat', 'terminal' or 'code'. */
let view = 'chat'
let isStopping = false
let isItemShown = false
let isStateKnown = false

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

const isBusy = ({ status }) => status === 'waiting' || status === 'working'
const isOld = session => Date.now() / 1000 - session.updated_at > AUTO_ARCHIVE_SECS

async function archive(session, isArchived) {
  byId('scripts-status').textContent = await send(`/api/sessions/${session.id}/archive`, { is_archived: isArchived }) ?? ''
}

function sessionLink(session) {
  const name = projectName(session.cwd)
  // One that is only old goes back by itself, with its next prompt.
  const canChange = session.is_archived || !(isBusy(session) || isOld(session))
  const button = element('button', { type: 'button', onclick: () => archive(session, !session.is_archived) }, session.is_archived ? 'Desarquivar' : 'Arquivar')
  button.setAttribute('aria-label', `${button.textContent} ${name}`)
  const item = element('li', {}, element('a', { href: `#/s/${session.id}` },
    element('strong', {}, name),
    element('p', {}, (session.last_message ?? session.last_prompt ?? '').slice(0, 200)),
    ...(pref('details') === 'true' ? [element('small', {}, about(session))] : [])), ...(canChange ? [button] : []))
  item.dataset.id = session.id
  return item
}

const byStatus = sessions => GROUPS.map(([status, title]) => [title, sessions.filter(session => session.status === status)])

function byProject(sessions) {
  const urgency = ({ status }) => GROUPS.findIndex(([each]) => each === status)
  const sorted = sessions.toSorted((a, b) => urgency(a) - urgency(b))
  return [...Map.groupBy(sorted, session => projectName(session.cwd))]
}

function showSessions() {
  const order = pref('sort') === 'name' ? (a, b) => projectName(a.cwd).localeCompare(projectName(b.cwd)) : (a, b) => b.updated_at - a.updated_at
  const found = state.sessions.toSorted(order).filter(session => matches(session.cwd, session.last_prompt, session.last_message, session.model, STATUS[session.status]))
  const isAway = session => !isBusy(session) && (session.is_archived || isOld(session))
  const current = found.filter(session => !isAway(session))
  const archived = found.filter(isAway)
  const groups = (byId('grouping').value === 'project' ? byProject : byStatus)(current)
    .filter(([, sessions]) => sessions.length)
    .flatMap(([title, sessions]) => [
      element('h2', {}, `${title} (${sessions.length})`),
      element('ul', {}, ...sessions.map(sessionLink)),
    ])
  const nothing = state.sessions.length ? 'Nenhuma sessão aqui.' : 'Nenhuma sessão ainda. Ela aparece aqui no primeiro prompt.'
  byId('sessions').replaceChildren(...(groups.length ? groups : [element('p', {}, nothing)]))
  byId('archived').hidden = !archived.length
  byId('archived').querySelector('summary').textContent = `Arquivadas (${archived.length})`
  byId('archived').querySelector('ul').replaceChildren(...archived.map(sessionLink))
}

const boardGroups = () => byStatus(state.sessions.filter(session => isBusy(session) || !(session.is_archived || isOld(session))))
  .map(([title, sessions]) => [title, sessions.map(sessionLink)])
followBoard(boardGroups)

byId('grouping').value = localStorage.getItem('grouping') ?? 'status'
byId('grouping').onchange = () => {
  localStorage.setItem('grouping', byId('grouping').value)
  showSessions()
}
onSearch(() => {
  showSessions()
  showPanes()
})

function whyHeld(session) {
  if (!session) return 'Esta sessão terminou.'
  if (!session.has_terminal) return 'Só leitura: esta sessão não está no tmux. Se o setup é novo, reinicie-a.'
  if (session.status === 'waiting') return 'O Claude espera uma resposta acima.'
  return ''
}

/** Marks in the list what a notification was about, and goes there once. */
function showItem() {
  const id = location.hash.match(/^#\/n\/([\w-]+)$/)?.[1]
  for (const marked of document.querySelectorAll('.marked')) marked.classList.remove('marked')
  const item = id && document.querySelector(`:is(#requests, #home) [data-id="${id}"]`)
  if (!item) return
  item.classList.add('marked')
  if (isItemShown) return
  isItemShown = true
  const closed = item.closest('details')
  if (closed) closed.open = true
  item.tabIndex = -1
  item.focus({ preventScroll: true })
  item.scrollIntoView({ block: 'center' })
}

// Wide enough for the list to stay beside what is open.
const wide = matchMedia('(min-width: 60rem)')
wide.onchange = () => render()

/** The label and the pane of a place in the page, or nothing when it is gone. */
function lookUp(hash) {
  const [, kind, id] = hash.match(/^#\/([sp])\/([\w-]+)$/) ?? []
  const session = kind === 's' ? state.sessions.find(each => each.id === id) : undefined
  const pane = kind === 's' ? paneOf(id) : paneById(Number(id))
  if (!session && !pane) return undefined
  return { label: session ? `${projectName(session.cwd)} · Claude` : `${projectName(pane.cwd)} · ${pane.command}`, paneId: pane?.id }
}
followPlaces(lookUp)

/** Goes on from where the user was. What is gone by now is not worth a page. */
let isRestored = false
function restore() {
  if (/^#?\/?$/.test(location.hash) && pref('opening') === 'last' && localStorage.lastPlace) {
    isRestored = true
    view = localStorage.lastView ?? view
    location.replace(localStorage.lastPlace)
  }
}
restore()

function leaveIfGone() {
  const isKnown = openPaneId() ? arePanesKnown() : isStateKnown
  if (!isRestored || !isKnown) return
  isRestored = false
  if (!lookUp(location.hash)) location.replace('#/')
}

/** A link to a tmux session, by name. */
function followName() {
  const [, session, window] = location.hash.match(/^#\/t\/([^/]+)(?:\/(\d+))?$/) ?? []
  if (!session || !arePanesKnown()) return
  const pane = paneNamed(decodeURIComponent(session), window)
  location.replace(pane ? hrefOf(pane) : '#/')
}

/** A shortcut of the app icon, once what it needs is known. */
let wantsDictation = false
function followShortcut() {
  const [, name] = location.hash.match(/^#\/(last|dictate|board)$/) ?? []
  if (!name || !isStateKnown) return
  if (name === 'board') {
    location.replace('#/')
    if (!byId('board').open) byId('open-board').click()
    return
  }
  const latest = state.sessions.toSorted((a, b) => b.updated_at - a.updated_at)[0]
  if (latest) view = 'chat'
  wantsDictation = Boolean(latest) && name === 'dictate'
  location.replace(latest ? `#/s/${latest.id}` : '#/')
}

function render() {
  followName()
  followShortcut()
  leaveIfGone()
  const paneId = openPaneId()
  const pane = paneId && paneById(Number(paneId))
  if (pane?.claude) {
    // Claude started in this pane: from here on it has a chat too.
    view = 'terminal'
    location.replace(`#/s/${pane.claude}`)
    return
  }
  document.body.classList.toggle('in-session', Boolean(openSession() || paneId))
  const isInside = Boolean(openSession() || paneId)
  document.body.classList.toggle('wide', wide.matches)
  byId('home').hidden = isInside && !wide.matches
  localStorage.lastPlace = isInside && !openAgent() ? location.hash : ''
  localStorage.lastView = view
  const here = isInside && !openAgent() && lookUp(location.hash)
  if (here) visit(location.hash, here.label)
  if (!byId('home').hidden) {
    showPinned()
    showSessions()
    showScripts(state)
  }
  for (const part of ['show-chat', 'mute']) byId(part).hidden = Boolean(paneId)
  byId('close-pane').hidden = !(paneId ? pane : paneOf(openSession()))
  if (paneId) renderPane(paneId, pane)
  else renderSession(openSession())
  showItem()
  showMap()
  showBoard(boardGroups)
  if (wantsDictation && openSession() && view === 'chat') {
    wantsDictation = false
    byId('dictate').click()
  }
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
  showShells(undefined)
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
  showShells(isChat && !agent ? id : undefined, session?.updated_at)
  if (id && isChat) {
    holdComposer(whyHeld(session))
    suggest(session?.suggestion)
    // What is known is about the session, not about its subagents.
    byId('model').replaceChildren(...(session && !agent ? [about(session)] : []))
  }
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
  isItemShown = false
  // A QR code read again, or a notification tapped, while the page is open.
  if (takeToken() && !isApp) location.reload()
  else render()
})

function setConnection(problem) {
  byId('connection').textContent = problem
  byId('connection').hidden = !problem
}

function update(latest) {
  setConnection('')
  state = latest
  isStateKnown = true
  followSessions(latest.sessions)
  followPrompts(latest.sessions)
  render()
}

onPrefs(() => {
  byId(pref('first') === 'terminals' ? 'pinned' : 'scripts').after(byId('terminals'))
  showPanes()
  render()
})
document.addEventListener('keydown', event => {
  if (!event.ctrlKey || !event.shiftKey) return
  const button = { Digit1: 'show-chat', Digit2: 'show-terminal', Digit3: 'show-code' }[event.code]
  if (button && !byId('views').hidden) byId(button).click()
  else if (event.code === 'KeyK') openPlaces()
  else return
  event.preventDefault()
})

await becomeDevice()
followPanes(render)
while ((await stream('/api/events', update))?.status !== 401) {
  setConnection('Sem conexão com o hub. Tentando de novo…')
  await new Promise(resolve => setTimeout(resolve, RETRY_MS))
}
setConnection('Acesso não autorizado. Rode "tama-hub pair" no PC e leia o QR code.')
