import { byId, element, failureOf, poll, request, send } from './hub.js'
import { markdown } from './markdown.js'

const REFRESH_MS = 1_500
const NEAR_END_PX = 80

const log = byId('chat')
const message = byId('message')
const composer = byId('composer')
const sendButton = composer.querySelector('button')
const drafts = new Map()
let current

const isAtEnd = () => log.scrollHeight - log.scrollTop - log.clientHeight < NEAR_END_PX
const goToEnd = () => { log.scrollTop = log.scrollHeight }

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
  tool.card.append(element('pre', { className: 'wrap', tabIndex: 0 }, entry.text || '(sem saída)'))
  if (!entry.is_error) return
  tool.card.classList.add('failed')
  tool.group.failures += 1
  labelGroup(tool.group)
}

function add(chat, entry) {
  if (entry.kind === 'tool') return addTool(chat, entry)
  if (entry.kind === 'result') return addResult(chat, entry)
  chat.group = undefined
  switch (entry.kind) {
    case 'user': return log.append(element('div', { className: 'user' }, entry.text))
    case 'assistant': return log.append(element('div', { className: 'assistant' }, ...markdown(entry.text)))
    case 'finished': return log.append(marker(`Trabalhou por ${duration(entry.duration_ms)}`))
    case 'interrupted': return log.append(marker('Interrompido'))
    case 'compacted': return log.append(marker('Conversa compactada'))
  }
}

async function refresh(chat) {
  const response = await request(`/api/sessions/${chat.id}/chat${chat.next === undefined ? '' : `?after=${chat.next}`}`)
  const failure = response.ok ? '' : await failureOf(response)
  if (current !== chat) return
  if (failure) {
    if (chat.next === undefined) log.replaceChildren(marker(failure))
    return
  }
  const { entries, is_partial, next } = await response.json()
  if (current !== chat) return
  const isOpening = chat.next === undefined
  chat.next = next
  if (isOpening) log.replaceChildren(...(is_partial ? [marker('O começo da conversa não aparece aqui.')] : []))
  if (!entries.length) return
  const follows = isOpening || isAtEnd()
  entries.forEach(entry => add(chat, entry))
  if (follows) goToEnd()
  byId('to-end').hidden = isAtEnd()
}

/** Shows the conversation of a session until another one, or none, is opened. */
export function openChat(id) {
  if (current?.id === id) return
  if (current) drafts.set(current.id, message.value)
  current = id && { id, tools: new Map() }
  log.replaceChildren()
  byId('to-end').hidden = true
  byId('composer-status').textContent = composer.dataset.held = ''
  message.value = drafts.get(id) ?? ''
  if (!current) return
  const chat = current
  poll(() => log.hidden ? Promise.resolve() : refresh(chat), REFRESH_MS, () => current === chat)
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
  const text = message.value.trim()
  if (!text || sendButton.disabled) return
  composer.dataset.sending = 'true'
  sendButton.disabled = true
  byId('composer-status').textContent = 'Enviando…'
  const failure = await send(`/api/sessions/${chat.id}/message`, { text })
  composer.dataset.sending = 'false'
  sendButton.disabled = Boolean(composer.dataset.held)
  if (current !== chat) {
    // Another session is open: its draft is not this message.
    if (!failure) drafts.delete(chat.id)
    return
  }
  byId('composer-status').textContent = failure ?? 'Enviado. Se o Claude estiver ocupado, ele lê em seguida.'
  if (failure) return
  if (message.value.trim() === text) message.value = ''
  goToEnd()
}

log.onscroll = () => { byId('to-end').hidden = log.hidden || isAtEnd() }
byId('to-end').onclick = goToEnd
