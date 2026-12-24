import { ago, appVersion, becomeDevice, byId, element, isApp, projectName, send, stream, takeToken } from './hub.js'
import './back.js'
import { followBoard, showBoard } from './board.js'
import { holdComposer, openChat, showAgents, showCleared, showMenuPictures, suggest } from './chat.js'
import { openCode } from './code.js'
import './devices.js'
import './doctor.js'
import './options.js'
import { closePane, followBusy } from './organize.js'
import { arePanesKnown, followPanes, hrefOf, paneById, paneNamed, paneOf, showPanes } from './panes.js'
import { followSessions } from './preview.js'
import { showShells } from './shells.js'
import './shortcuts.js'
import { followPlaces, openPlaces, showPinned, visit } from './places.js'
import { divide } from './divider.js'
import { followHeads, headOf } from './heads.js'
import { onPrefs, pref } from './prefs.js'
import { dots, icon, playPet, symbol } from './graphics.js'
import { followPrompts } from './usage.js'
import { deniesByMessage, hasListCard, showRequests } from './requests.js'
import { isSearching, matches, onSearch } from './search.js'
import { openShown } from './shown.js'
import { showScripts } from './scripts.js'
import { openTerminal, showMap } from './terminal.js'

const GROUPS = [
  ['waiting', 'Espera você'],
  ['working', 'Ao vivo'],
  ['failed', 'Falharam'],
  ['done', 'Prontas'],
  ['idle', 'Paradas'],
]
/** How one session is called in each state, and the colour of its symbol. */
const STATES = { waiting: ['espera você', 'you'], working: ['ao vivo', 'running'], failed: ['falhou', 'failed'], done: ['pronta', 'done'], idle: ['parada', 'pending'] }
const STATUS = Object.fromEntries(GROUPS)
const RETRY_MS = 1_000
const AUTO_ARCHIVE_SECS = 3 * 60 * 60
/** What is ready for longer than this no longer needs to be in sight. */
const REST_SECS = 30 * 60

// Wide enough for the list to stay beside what is open.
const wide = matchMedia('(min-width: 700px)')
// And for the code to stay beside the conversation or the terminal.
const roomy = matchMedia('(min-width: 1000px)')
wide.onchange = roomy.onchange = () => render()
divide(byId('list-divider'), byId('home'), 'list', 1)
divide(byId('code-divider'), byId('code'), 'code', -1)

let state = { sessions: [], requests: [] }
/** 'chat', 'terminal' or 'code'. */
let view = 'chat'
/** Where turning the code off goes back to, and what stays beside it where there is room. */
let viewBeforeCode = localStorage.viewBeforeCode ?? 'chat'
/** What fills the place: the code only does without room for both. */
const mainView = () => view === 'code' && roomy.matches ? viewBeforeCode : view
function setMainView(name) {
  if (view !== 'code' || !roomy.matches) view = name
  viewBeforeCode = name
}
let isStopping = false
let isItemShown = false
let isStateKnown = false

const PAGES = { pc: 'computer', settings: 'settings' }
let lastPage
const openPage = () => location.hash.match(/^#\/(pc|settings)(?:\/[\w-]+)?$/)?.[1]
/** The part of the computer on screen; without one in the address, the last one seen. */
const openPart = () => location.hash.match(/^#\/pc\/([\w-]+)$/)?.[1] ?? localStorage.pcPart ?? 'usage'
for (const part of document.getElementsByName('pc-part')) part.onchange = () => location.replace(`#/pc/${part.value}`)
const openPaneId = () => location.hash.match(/^#\/p\/(\d+)$/)?.[1]
const openSession = () => location.hash.match(/^#\/s\/([\w-]+)(?:\/a\/[\w-]+)?$/)?.[1]
const openAgent = () => location.hash.match(/^#\/s\/[\w-]+\/a\/([\w-]+)$/)?.[1]

const ALMOST_FULL_PERCENT = 80

// "claude-opus-5-6[1m]" → "Opus 5.6"
function modelName(model) {
  const [, name, major, minor] = model.match(/^claude-([a-z]+)-(\d+)(?:-(\d{1,2})(?!\d))?/) ?? []
  return name ? `${name[0].toUpperCase()}${name.slice(1)} ${[major, minor].filter(Boolean).join('.')}` : model
}

const nameOf = ({ title, project }) => title ?? project

function about({ model, context_percent: percent }) {
  const isKnown = Number.isInteger(percent)
  return element('span', { className: percent >= ALMOST_FULL_PERCENT ? 'almost-full' : '' },
    [model && modelName(model), isKnown && `contexto ${percent}% usado`].filter(Boolean).join(' · '))
}

const isBusy = ({ status }) => status === 'waiting' || status === 'working'
const restsNow = ({ status, updated_at: at }) => status === 'done' && Date.now() / 1000 - at > REST_SECS
const isOld = session => Date.now() / 1000 - session.updated_at > AUTO_ARCHIVE_SECS

async function archive(session, isArchived) {
  byId('menu-status').textContent = await send(`/api/sessions/${session.id}/archive`, { is_archived: isArchived }) ?? (isArchived ? 'Arquivada.' : 'De volta à lista.')
}

const DOTS = 9
/** The dots of a session are how much of its context is taken; all of them while that is not known. */
const dotsOf = ({ context_percent: percent }) => Number.isInteger(percent) ? Math.min(DOTS, Math.max(1, Math.ceil(percent * DOTS / 100))) : DOTS

function branchOf({ cwd }) {
  const head = headOf(cwd)
  if (!head?.branch && !head?.is_dirty) return []
  return [element('span', { className: 'branch' }, head.branch ?? 'sem branch'), ...(head.is_dirty ? [element('span', { title: 'Mudanças sem commit' }, '*', element('span', { className: 'read' }, ' com mudanças sem commit'))] : [])]
}

function sessionLink(session) {
  const [label, kind] = STATES[session.status]
  const said = (session.last_message ?? session.last_prompt ?? '').trim().split('\n')[0].replace(/\*\*|`|^#+ /g, '').slice(0, 200)
  const row = element('a', { className: 'list-row', href: `#/s/${session.id}` },
    symbol(dotsOf(session), kind, label),
    element('span', { className: 'list-row-title' }, nameOf(session)),
    element('span', { className: 'list-row-meta' }, ...[session.title ? [session.project] : [], branchOf(session), said ? [said] : []].filter(part => part.length).flatMap((part, index) => index ? [' · ', ...part] : part)),
    element('span', { className: 'list-row-end' }, session.status === 'working' ? '' : ago(session.updated_at)))
  if (session.id === openSession()) {
    row.classList.add('is-selected')
    row.setAttribute('aria-current', 'page')
  }
  row.dataset.id = session.id
  return row
}

function group(title, ...items) {
  return element('section', { className: 'group', ariaLabel: title }, element('h2', { className: 'nav-section' }, title), element('div', { className: 'list' }, ...items))
}

const setPet = playPet(byId('pet'), 3)
const setWorkingPet = playPet(byId('working-pet'), 2)
setWorkingPet('busy')

/** How many are working now, and how many wait. */
function showPulse() {
  const count = status => state.sessions.filter(session => session.status === status).length
  const [live, waiting] = [count('working'), state.requests.length]
  byId('pulse').hidden = !isStateKnown
  byId('pulse').classList.toggle('quiet', !live)
  byId('live-number').replaceChildren(...(live ? [dots(live)] : []))
  const read = element('span', { className: 'read' }, live ? `${live} ` : '')
  byId('live-title').replaceChildren(read, live ? 'ao vivo' : waiting ? 'Tudo parado' : 'Nada ao vivo')
  const calm = live ? 'nenhum espera você' : 'Você pode sossegar também.'
  byId('live-note').textContent = waiting ? `${waiting} ${waiting === 1 ? 'pedido espera' : 'pedidos esperam'} você` : calm
  setPet(live ? 'busy' : waiting ? 'idle' : 'nap')
}

const byStatus = sessions => GROUPS.map(([status, title]) => [title, sessions.filter(session => (restsNow(session) ? 'idle' : session.status) === status)])

function byProject(sessions) {
  const urgency = ({ status }) => GROUPS.findIndex(([each]) => each === status)
  const sorted = sessions.toSorted((a, b) => urgency(a) - urgency(b))
  return [...Map.groupBy(sorted, session => session.project)]
}

/** Its request is right above, and leads to it. */
const hasCard = session => !wide.matches && byId('grouping').value === 'status' && session.status === 'waiting' && hasListCard(session.id)

/** Those that rest are only a count, until they are asked for. */
let isRestOpen = false
function restGroup(title, sessions) {
  const isForced = isSearching() || sessions.some(({ id }) => id === openSession())
  const box = element('details', { className: 'group', open: isRestOpen || isForced }, element('summary', {}, `${title} (${sessions.length})`), element('div', { className: 'list' }, ...sessions.map(sessionLink)))
  box.firstChild.onclick = () => { isRestOpen = !box.open }
  return box
}

function showSessions() {
  const found = state.sessions.toSorted((a, b) => b.updated_at - a.updated_at).filter(session => matches(session.title, session.cwd, session.last_prompt, session.last_message, session.model, STATUS[session.status]))
  const isAway = session => !isBusy(session) && (session.is_archived || isOld(session))
  const current = found.filter(session => !isAway(session))
  const archived = found.filter(isAway)
  const groups = (byId('grouping').value === 'project' ? byProject : byStatus)(current)
    .map(([title, sessions]) => [title, sessions.filter(session => !hasCard(session))])
    .filter(([, sessions]) => sessions.length)
    .map(([title, sessions]) => title === STATUS.idle ? restGroup(title, sessions) : group(title, ...sessions.map(sessionLink)))
  const nothing = state.sessions.length ? 'Nenhuma conversa aqui.' : 'Nenhuma conversa ainda. Ela aparece aqui na primeira mensagem ao Claude.'
  const isEmpty = !groups.length && !state.requests.length
  byId('sessions').replaceChildren(...(isEmpty ? [element('p', { className: 'empty' }, nothing)] : groups))
  byId('archived').hidden = !archived.length
  byId('archived').querySelector('summary').textContent = `Arquivadas (${archived.length})`
  byId('archived').querySelector('.list').replaceChildren(...archived.map(sessionLink))
}

const boardGroups = () => byStatus(state.sessions.filter(session => isBusy(session) || !(session.is_archived || isOld(session))))
  .map(([title, sessions]) => [title, sessions.map(sessionLink)])
followBoard(boardGroups)

byId('grouping').value = localStorage.getItem('grouping') ?? 'status'
byId('grouping').onchange = () => {
  localStorage.setItem('grouping', byId('grouping').value)
  showSessions()
}
for (const tab of document.getElementsByName('home-tab')) {
  tab.checked = tab.value === (localStorage.homeTab ?? 'chats')
  tab.onchange = () => {
    localStorage.homeTab = byId('home').dataset.tab = tab.value
  }
}
byId('home').dataset.tab = localStorage.homeTab ?? 'chats'
onSearch(() => {
  showSessions()
  showPanes()
})

function whyHeld(session) {
  if (!session) return 'Esta sessão terminou.'
  if (!session.has_terminal) return 'Só leitura: esta sessão não está no tmux. Se o setup é novo, reinicie-a.'
  if (session.status === 'waiting' && !deniesByMessage(session.id)) return 'O Claude espera uma resposta acima.'
  return ''
}

/** Marks in the list what a notification was about, and goes there once. */
function showItem() {
  const id = location.hash.match(/^#\/n\/([\w-]+)$/)?.[1]
  for (const marked of document.querySelectorAll('.marked')) marked.classList.remove('marked')
  const alert = state.alerts?.find(alert => alert.id === id && alert.show)
  if (alert) {
    // Over its conversation, where closing it leads. The viewer closes when the place changes, so only after that.
    addEventListener('hashchange', () => openShown(alert), { once: true })
    return location.replace(state.sessions.some(session => session.id === alert.session_id) ? `#/s/${alert.session_id}` : '#/')
  }
  const item = id && document.querySelector(`:is(#requests, #home) [data-id="${id}"]`)
  if (!item) return
  // Beside the list a request is only in its conversation.
  if (item.hidden) return location.replace(`#/s/${item.dataset.session}`)
  item.classList.add('marked')
  if (isItemShown) return
  isItemShown = true
  const closed = item.closest('details')
  if (closed) closed.open = true
  item.tabIndex = -1
  item.focus({ preventScroll: true })
  item.scrollIntoView({ block: 'center' })
}

/** The label and the pane of a place in the page, or nothing when it is gone. */
function lookUp(hash) {
  const [, kind, id] = hash.match(/^#\/([sp])\/([\w-]+)$/) ?? []
  const session = kind === 's' ? state.sessions.find(each => each.id === id) : undefined
  const pane = kind === 's' ? paneOf(id) : paneById(Number(id))
  if (!session && !pane) return undefined
  return { label: session ? nameOf(session) : `${projectName(pane.cwd)} · ${pane.command}`, paneId: pane?.id }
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
  if (latest) setMainView('chat')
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
    setMainView('terminal')
    location.replace(`#/s/${pane.claude}`)
    return
  }
  const isInside = Boolean(openSession() || paneId)
  const page = openPage()
  byId('home').hidden = (isInside || Boolean(page)) && !wide.matches
  byId('place').hidden = !isInside
  byId('computer').hidden = page !== 'pc'
  byId('settings').hidden = page !== 'settings'
  const shownPage = page === 'pc' ? openPart() : page
  if (shownPage !== lastPage) {
    // Open while on screen: what they show is asked for when they open.
    for (const part of document.querySelectorAll('.page details')) part.open = part.closest('.page').id === PAGES[page] && (page !== 'pc' || part.id === shownPage)
    if (page === 'pc') {
      localStorage.pcPart = shownPage
      for (const part of document.getElementsByName('pc-part')) part.checked = part.value === shownPage
    }
    lastPage = shownPage
  }
  byId('nothing').hidden = !wide.matches || isInside || Boolean(page)
  localStorage.lastPlace = isInside && !openAgent() ? location.hash : ''
  localStorage.lastView = view
  localStorage.viewBeforeCode = viewBeforeCode
  const here = isInside && !openAgent() && lookUp(location.hash)
  if (here) visit(location.hash, here.label)
  if (!byId('home').hidden) {
    showPulse()
    showPinned()
    showSessions()
    showPanes()
    showScripts(state)
    followHeads(state.sessions.map(({ id, updated_at: at }) => `${id} ${at}`).join(), render)
  }
  for (const part of ['mute', 'archive', 'detail-field', 'model', 'open-rewind']) byId(part).hidden = Boolean(paneId)
  byId('close-pane').hidden = byId('close-terminal').hidden = !(paneId ? pane : paneOf(openSession()))
  if (paneId) renderPane(paneId, pane)
  else renderSession(openSession())
  showItem()
  showMap()
  showBoard(boardGroups)
  if (wantsDictation && openSession() && mainView() === 'chat') {
    wantsDictation = false
    byId('dictate').click()
  }
}

function renderPane(id, pane) {
  showCards(undefined)
  byId('waiting-note').hidden = true
  // Without Claude there is no chat.
  const shown = mainView() === 'code' ? 'code' : 'terminal'
  byId('views').hidden = false
  setBack()
  showParts(shown)
  byId('show-chat').hidden = true
  setTitle(pane?.command ?? 'Terminal', pane && `${projectName(pane.cwd)} · tmux ${pane.session}, janela ${pane.window}`)
  openChat(undefined)
  showShells(undefined)
  openTerminal(shown === 'terminal' ? `/api/panes/${id}` : undefined)
  openCode(view === 'code' ? pane?.cwd : undefined)
}

function renderSession(id) {
  const next = state.sessions.find(({ follows }) => id && follows === id)
  // Its place was taken by the one that started after /clear.
  if (next) return location.replace(`#/s/${next.id}`)
  const session = state.sessions.find(each => each.id === id)
  const agent = id && openAgent()
  showCards(id)
  byId('waiting-note').hidden = Boolean(agent) || session?.status !== 'waiting' || mainView() === 'chat'
  byId('views').hidden = Boolean(agent)
  showParts(id && (agent ? 'chat' : mainView()), !agent)
  if (agent) byId('dock').hidden = true
  setBack(agent && `#/s/${id}`)
  byId('working').hidden = session?.status !== 'working'
  byId('stop').hidden = byId('send-now').hidden = !session?.has_terminal
  byId('stop').disabled = isStopping
  byId('mute').disabled = !session
  setRow('mute', session?.is_muted ? 'Voltar a avisar' : 'Silenciar')
  // One that is only old goes back by itself, with its next prompt.
  byId('archive').hidden = !session || !(session.is_archived || !(isBusy(session) || isOld(session)))
  setRow('archive', session?.is_archived ? 'Desarquivar' : 'Arquivar')
  if (id) setTitle(session ? nameOf(session) : 'Conversa encerrada', session && [session.title && session.project, STATES[session.status][0], contextOf(session)].filter(Boolean).join(' · '))
  document.title = state.requests.length ? `(${state.requests.length}) tama` : 'tama'
  const isChat = agent || mainView() === 'chat'
  byId('open-rewind').hidden = !isChat || Boolean(agent)
  openChat(isChat ? id : undefined, agent || undefined, session?.cwd)
  if (isChat && session?.is_cleared) showCleared()
  if (isChat) showAgents(session?.updated_at)
  showShells(isChat && !agent ? id : undefined, session?.updated_at)
  if (id && isChat) {
    holdComposer(whyHeld(session))
    suggest(session?.suggestion)
    // What is known is about the session, not about its subagents.
    byId('model').replaceChildren(...(session && !agent ? [about(session)] : []))
  }
  if (agent) setTitle('Subagente', session && nameOf(session))
  openTerminal(id && !agent && mainView() === 'terminal' ? `/api/sessions/${id}` : undefined)
  openCode(id && !agent && view === 'code' ? session?.cwd : undefined, id, session?.updated_at)
}

const contextOf = ({ context_percent: percent }) => Number.isInteger(percent) && `contexto ${percent}% usado`
const showCards = id => showRequests(state, id, wide.matches, sessionId => state.sessions.find(({ id: each }) => each === sessionId))
const setRow = (id, text) => { byId(id).firstElementChild.textContent = text }

function setTitle(title, meta) {
  byId('title').textContent = byId('menu-title').textContent = title
  byId('place-meta').textContent = meta || ''
}

/** Back leads to the list, which on a wide screen is already there, or to the conversation of a subagent. */
function setBack(conversation) {
  const back = byId('back')
  back.hidden = wide.matches && !conversation
  back.href = conversation || '#/'
  back.ariaLabel = back.title = conversation ? 'Voltar para a conversa' : 'Voltar para a lista'
}

const PARTS = { chat: ['chat', 'dock'], terminal: ['screen', 'keyboard'], code: ['code'] }

function showParts(shown, canBeside = true) {
  const isBeside = Boolean(shown) && canBeside && view === 'code' && shown !== 'code'
  byId('place').classList.toggle('has-code', isBeside)
  for (const [name, parts] of Object.entries(PARTS)) {
    const isOn = name === shown || (name === 'code' && isBeside)
    for (const part of parts) byId(part).hidden = !isOn
    byId(`show-${name}`).setAttribute('aria-pressed', isOn)
    // The one on screen has nothing to offer; code shows that it is on, and turns off.
    byId(`show-${name}`).hidden = name === shown && name !== 'code'
  }
  if (shown !== 'chat') byId('to-end').hidden = true
}

for (const name of Object.keys(PARTS)) {
  byId(`show-${name}`).onclick = event => {
    const isOff = name === 'code' && view === 'code' && event.isTrusted
    if (isOff) view = viewBeforeCode
    else if (name === 'code') view = name
    else setMainView(name)
    render()
  }
}
byId('waiting-note').onclick = () => byId('show-chat').click()
const STATUS_LINE = { chat: 'composer-status', terminal: 'keyboard-status', code: 'code-status' }
function showFailure(failure) {
  if (failure) byId(STATUS_LINE[openPaneId() && mainView() === 'chat' ? 'terminal' : mainView()]).textContent = failure
}
const menu = byId('menu')
byId('open-menu').onclick = () => {
  byId('menu-status').textContent = ''
  menu.showModal()
  showMenuPictures()
}
byId('menu-close').onclick = () => menu.close()
// The sheets have no padding of their own: a tap on the dialog itself is a tap outside.
for (const sheet of document.querySelectorAll('dialog.sheet')) sheet.addEventListener('click', event => { if (event.target === sheet) sheet.close() })
menu.addEventListener('click', event => { if (event.target.closest('a, #menu-pictures button, #switch, #open-rewind, #close-pane')) menu.close() }, true)
const sessionOnScreen = () => state.sessions.find(each => each.id === openSession())
byId('mute').onclick = async () => {
  const session = sessionOnScreen()
  byId('menu-status').textContent = await send(`/api/sessions/${session.id}/mute`, { is_muted: !session.is_muted }) ?? (session.is_muted ? 'Os avisos voltaram.' : 'Silenciada. Os pedidos continuam avisando.')
}
byId('archive').onclick = () => archive(sessionOnScreen(), !sessionOnScreen().is_archived)
/** The search takes the place of the bar, so nothing below it moves. */
function toggleSearch(isOn) {
  const button = byId('open-search')
  byId('home').classList.toggle('is-searching', isOn)
  byId('search').hidden = !isOn
  button.setAttribute('aria-expanded', isOn)
  button.ariaLabel = button.title = isOn ? 'Fechar a busca' : 'Buscar'
  button.replaceChildren(icon(isOn ? 'close' : 'search'))
  if (isOn) return byId('search').focus()
  byId('search').value = ''
  byId('search').dispatchEvent(new Event('input'))
}
byId('open-search').onclick = () => toggleSearch(byId('search').hidden)
byId('search').onkeydown = event => {
  if (event.key !== 'Escape') return
  toggleSearch(false)
  byId('open-search').focus()
}
byId('close-pane').onclick = byId('close-terminal').onclick = async () => {
  byId('tools').close()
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
  document.body.classList.toggle('is-offline', Boolean(problem))
}

function update(latest) {
  setConnection('')
  state = latest
  isStateKnown = true
  followSessions(latest.sessions)
  followBusy(latest.sessions.filter(isBusy).map(({ id }) => id))
  followPrompts(latest.sessions)
  render()
}

onPrefs(render)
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
// The app has its own way to get access again.
if (appVersion >= 10) location.href = 'tama-app:pair'
