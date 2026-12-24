import { byId, element, failureOf, follow, request, send } from './hub.js'
import { markdown } from './markdown.js'

const NEAR_END_PX = 80

const log = byId('chat')
const message = byId('message')
const composer = byId('composer')
const sendButton = composer.querySelector('button')
const detail = byId('detail')
const drafts = new Map()
/** Files already on the computer, by session: `{ name, path }`. */
const attachments = new Map()
let current

const isAtEnd = () => log.scrollHeight - log.scrollTop - log.clientHeight < NEAR_END_PX
const goToEnd = () => { log.scrollTop = log.scrollHeight }

function showDetail() {
  log.dataset.detail = detail.value
  goToEnd()
}
detail.value = localStorage.getItem('detail') ?? 'summary'
log.dataset.detail = detail.value
detail.onchange = () => {
  localStorage.setItem('detail', detail.value)
  for (const part of log.querySelectorAll('.tools, .tools details, .thinking')) part.open = detail.value === 'open'
  showDetail()
}

function duration(ms) {
  const seconds = Math.round(ms / 1000)
  return seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}min ${seconds % 60}s`
}

const marker = text => element('p', { className: 'marker' }, text)
const firstLine = text => text.trim().split('\n')[0].slice(0, 80)

function addTool(chat, entry) {
  if (!chat.group) {
    chat.group = { node: element('details', { className: 'tools' }, element('summary')), count: 0, failures: 0 }
    log.append(chat.group.node)
  }
  const { group } = chat
  const card = element('details', {},
    element('summary', {}, element('strong', {}, entry.name), ` ${firstLine(entry.input)}`),
    element('pre', { className: 'wrap', tabIndex: 0 }, entry.input))
  card.open = detail.value === 'open'
  group.node.open ||= card.open
  group.count += 1
  group.latest = `${entry.name} ${firstLine(entry.input)}`
  group.node.append(card)
  chat.tools.set(entry.id, { card, group })
  labelGroup(group)
}

function labelGroup({ node, count, failures, latest }) {
  const failed = failures ? ` · ${failures} com erro` : ''
  node.firstChild.textContent = `${count === 1 ? '1 ação' : `${count} ações`}${failed} · ${latest}`
  node.classList.toggle('failed', failures > 0)
}

function addResult(chat, entry) {
  const tool = chat.tools.get(entry.id)
  if (!tool) return
  if (entry.diff) showDiff(tool.card, entry.diff)
  else tool.card.append(element('pre', { className: 'wrap', tabIndex: 0 }, entry.text || '(sem saída)'))
  if (!entry.is_error) return
  tool.card.classList.add('failed')
  tool.group.failures += 1
  labelGroup(tool.group)
}

const LINE_KIND = { '+': 'added', '-': 'removed', '@': 'hunk' }

function showDiff(card, { added, removed, text }) {
  card.firstChild.append(` +${added} −${removed}`)
  // The summary already says which file it is.
  card.lastChild.replaceWith(element('pre', { className: 'wrap diff', tabIndex: 0 },
    ...text.split('\n').map(line => element('span', { className: LINE_KIND[line[0]] ?? '' }, line || ' '))))
  card.open = true
}

const TASK_STATUS = { completed: ['✓', 'feita'], in_progress: ['▸', 'em andamento'], pending: ['○', 'pendente'] }

/** One list, moved to where it last changed. */
function showTask(chat, { id, subject, status }) {
  chat.tasks ??= { all: new Map(), node: element('details', { className: 'tasks', open: true }, element('summary'), element('ul')) }
  const { all, node } = chat.tasks
  if (status === 'deleted') all.delete(id)
  else all.set(id, { subject: subject ?? all.get(id)?.subject ?? `Tarefa ${id}`, status })
  const tasks = [...all.values()]
  node.firstChild.textContent = `Tarefas: ${tasks.filter(task => task.status === 'completed').length} de ${tasks.length}`
  node.lastChild.replaceChildren(...tasks.map(task => {
    const [mark, name] = TASK_STATUS[task.status] ?? TASK_STATUS.pending
    return element('li', {}, element('span', { role: 'img', ariaLabel: name }, mark), ` ${task.subject}`)
  }))
  if (tasks.length) log.append(node)
  else node.remove()
}

function add(chat, entry) {
  if (entry.kind === 'tool') return addTool(chat, entry)
  if (entry.kind === 'result') return addResult(chat, entry)
  if (entry.kind === 'task') return showTask(chat, entry)
  chat.group = undefined
  switch (entry.kind) {
    case 'user': return log.append(element('div', { className: 'user' }, entry.text))
    case 'assistant': return log.append(element('div', { className: 'assistant' }, ...markdown(entry.text)))
    case 'thinking': return log.append(element('details', { className: 'thinking', open: detail.value === 'open' },
      element('summary', {}, 'Raciocínio'), element('div', {}, ...markdown(entry.text))))
    case 'finished': return log.append(marker(`Trabalhou por ${duration(entry.duration_ms)}`))
    case 'interrupted': return log.append(marker('Interrompido'))
    case 'compacted': return log.append(marker('Conversa compactada'))
  }
}

function show(chat, { entries, is_partial, next, writing }) {
  const follows = chat.next === undefined || isAtEnd()
  if (chat.next === undefined) log.replaceChildren(...(is_partial ? [marker('O começo da conversa não aparece aqui.')] : []))
  chat.next = next
  chat.writing?.remove()
  entries.forEach(entry => add(chat, entry))
  chat.writing = writing && element('div', { className: 'assistant' }, ...markdown(writing))
  if (chat.writing) log.append(chat.writing)
  if (follows) goToEnd()
  byId('to-end').hidden = isAtEnd()
}

/** Shows the conversation of a session until another one, or none, is opened. */
export function openChat(id) {
  if (current?.id === id) return
  if (current) {
    drafts.set(current.id, message.value)
    current.close()
  }
  log.replaceChildren()
  byId('to-end').hidden = true
  byId('composer-status').textContent = composer.dataset.held = ''
  message.value = drafts.get(id) ?? ''
  showAttachments(id)
  if (!id) {
    current = undefined
    return
  }
  const chat = { id, tools: new Map() }
  chat.close = follow(
    () => `/api/sessions/${id}/chat${chat.next === undefined ? '' : `?after=${chat.next}`}`,
    update => show(chat, update),
    failure => { if (chat.next === undefined) log.replaceChildren(marker(failure)) })
  current = chat
}

let suggested

/** Offers the prompt Claude Code suggests, while nothing is typed. */
export function suggest(text) {
  const wasAtEnd = isAtEnd()
  suggested = text
  const button = byId('suggestion')
  button.hidden = !text || Boolean(message.value) || sendButton.disabled
  button.textContent = `Sugestão: ${text}`
  if (wasAtEnd) goToEnd()
}

message.addEventListener('input', () => suggest(suggested))
// Fills the field instead of sending, like Tab in the terminal.
byId('suggestion').onclick = () => {
  message.value = suggested
  suggest(suggested)
  message.focus()
}

/** Adds a paragraph to the message of a session that is not on screen. */
export function addToDraft(id, text) {
  drafts.set(id, [drafts.get(id), text].filter(Boolean).join('\n\n'))
}

function showAttachments(id) {
  const files = attachments.get(id) ?? []
  byId('attachments').replaceChildren(...files.map(file => element('li', {}, file.name, element('button', {
    type: 'button',
    ariaLabel: `Tirar ${file.name}`,
    onclick: () => {
      attachments.set(id, attachments.get(id).filter(each => each !== file))
      showAttachments(id)
    },
  }, '✕'))))
}

byId('files').onchange = async event => {
  const { id } = current
  const status = byId('composer-status')
  const files = [...event.target.files]
  event.target.value = ''
  for (const file of files) {
    status.textContent = `Mandando ${file.name}…`
    let failure = 'Sem conexão com o hub.'
    try {
      const response = await request(`/api/uploads?${new URLSearchParams({ name: file.name })}`, { method: 'POST', body: file })
      failure = response.ok ? undefined : response.status === 413 ? 'O limite é 30 MB.' : await failureOf(response)
      if (response.ok) attachments.set(id, [...attachments.get(id) ?? [], { name: file.name, ...await response.json() }])
    } catch (error) {
      console.warn('upload', error)
    }
    if (current?.id !== id) continue
    showAttachments(id)
    status.textContent = failure ? `${file.name} não foi: ${failure}` : ''
    if (failure) return
  }
}

/** Why the composer is closed, or nothing when a message can be sent. */
export function holdComposer(reason) {
  sendButton.disabled = Boolean(reason) || composer.dataset.sending === 'true'
  if (reason === composer.dataset.held) return
  byId('composer-status').textContent = reason
  composer.dataset.held = reason
}

composer.onsubmit = async event => {
  event.preventDefault()
  const chat = current
  const typed = message.value.trim()
  const files = attachments.get(chat.id) ?? []
  // Claude Code reads what comes after an "@".
  const text = [typed, files.map(({ path }) => `@${path}`).join(' ')].filter(Boolean).join('\n')
  if (!text || sendButton.disabled) return
  composer.dataset.sending = 'true'
  sendButton.disabled = true
  byId('composer-status').textContent = 'Enviando…'
  const failure = await send(`/api/sessions/${chat.id}/message`, { text })
  composer.dataset.sending = 'false'
  sendButton.disabled = Boolean(composer.dataset.held)
  if (!failure) attachments.set(chat.id, (attachments.get(chat.id) ?? []).filter(file => !files.includes(file)))
  if (current !== chat) {
    // Another session is open: its draft is not this message.
    if (!failure) drafts.delete(chat.id)
    return
  }
  byId('composer-status').textContent = failure ?? 'Enviado. Se o Claude estiver ocupado, ele lê em seguida.'
  if (failure) return
  if (message.value.trim() === typed) message.value = ''
  showAttachments(chat.id)
  goToEnd()
}

log.onscroll = () => { byId('to-end').hidden = log.hidden || isAtEnd() }
byId('to-end').onclick = goToEnd
