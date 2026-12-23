import { byId, element, projectName, request, send } from './hub.js'
import { holdComposer, openChat } from './chat.js'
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
// The hub sends a keep-alive every 15s; longer silence means a dead socket.
const SILENCE_LIMIT_MS = 40_000
const RETRY_MS = 2_000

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
  byId('title').textContent = !id ? 'tama' : session ? `${projectName(session.cwd)} · ${STATUS[session.status]}` : 'Sessão encerrada'
  document.title = state.requests.length ? `(${state.requests.length}) tama` : 'tama'
  openChat(id)
  if (id) holdComposer(whyHeld(session))
  else showSessions()
  openTerminal(isTerminal ? id : undefined)
}

function showView(terminal) {
  isTerminal = terminal
  render()
}

byId('show-chat').onclick = () => showView(false)
byId('show-terminal').onclick = () => showView(true)
byId('stop').onclick = async () => {
  isStopping = true
  render()
  const failure = await send(`/api/sessions/${openSession()}/stop`)
  isStopping = false
  render()
  if (failure) byId(isTerminal ? 'keyboard-status' : 'composer-status').textContent = failure
}
addEventListener('hashchange', () => {
  // A QR code read again while the page is open.
  if (/^#[0-9a-f]{64}$/.test(location.hash)) location.reload()
  else render()
})

function setConnection(problem) {
  byId('connection').textContent = problem
  byId('connection').hidden = !problem
}

async function follow() {
  const abort = new AbortController()
  let lastByteAt = Date.now()
  const watchdog = setInterval(() => {
    if (Date.now() - lastByteAt > SILENCE_LIMIT_MS) abort.abort()
  }, 5_000)
  try {
    const response = await request('/api/events', { signal: abort.signal })
    if (response.status === 401) return 'unauthorized'
    if (!response.ok) return 'dropped'
    setConnection('')
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
    let buffer = ''
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return 'dropped'
      lastByteAt = Date.now()
      const messages = (buffer + value).split('\n\n')
      buffer = messages.pop()
      const latest = messages.filter(message => message.startsWith('data: ')).pop()
      if (!latest) continue
      state = JSON.parse(latest.slice('data: '.length))
      render()
    }
  } catch (error) {
    if (error.name !== 'AbortError') console.warn('events', error)
    return 'dropped'
  } finally {
    clearInterval(watchdog)
  }
}

while (await follow() !== 'unauthorized') {
  setConnection('Sem conexão com o hub. Tentando de novo…')
  await new Promise(resolve => setTimeout(resolve, RETRY_MS))
}
setConnection('Acesso não autorizado. Rode "tama-hub pair" no PC e leia o QR code.')
