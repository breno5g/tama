import { did, doing, isEdit, shortPath, sumUp } from './describe.js'
import { icon } from './graphics.js'
import { lazy, openGallery } from './gallery.js'
import { picturesOf } from './pictures.js'
import { deniesByMessage, denyWith, diffLines } from './requests.js'
import { attachmentsOf, dropAttachments, showAttachments } from './attach.js'
import { byId, copyText, element, failureOf, follow, request, send } from './hub.js'
import { isFile, markdown } from './markdown.js'
import { queueAfter } from './queue.js'
import { isPicture, openShown, shownCard } from './shown.js'
import { openFile, openImage, openVisual, pictureAt, showPictures } from './viewer.js'
import { cancelDictation, listenButton } from './voice.js'

const NEAR_END_PX = 80

const log = byId('chat')
const message = byId('message')
const composer = byId('composer')
const sendButton = byId('send')
const detail = byId('detail')
const drafts = new Map()
let current
/** The folder of the open session, where the files Claude mentions are. */
let folder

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
  const isPath = isFile(entry.input)
  const about = firstLine(isPath ? shortPath(entry.input, folder) : entry.input)
  const isAlone = isEdit(entry.name)
  const summary = () => element('summary', {}, element('span'), icon('next'))
  if (!chat.group && !isAlone) {
    chat.group = { node: element('details', { className: 'tool tools' }, summary()), used: [], failures: 0 }
    log.append(chat.group.node)
  }
  const card = element('details', { className: isAlone ? 'tool tools' : 'tool' }, summary(),
    ...(isPath ? [element('button', { type: 'button', className: 'file-link', value: entry.input }, 'Abrir o arquivo')] : []),
    element('pre', { className: 'wrap', tabIndex: 0 }, entry.input))
  card.firstChild.firstChild.textContent = did(entry.name, about)
  card.open = detail.value === 'open'
  chat.doing = { id: entry.id, text: doing(entry.name, about) }
  // What was changed is read more than what was looked at: it stays out of the groups.
  if (isAlone) {
    chat.group = undefined
    log.append(card)
    chat.tools.set(entry.id, { card, path: entry.input })
    return
  }
  const { group } = chat
  group.node.open ||= card.open
  group.used.push(entry.name)
  group.label = group.used.length === 1 ? did(entry.name, about) : sumUp(group.used)
  group.node.append(card)
  chat.tools.set(entry.id, { card, group, canShow: entry.can_show })
  labelGroup(group)
}

function labelGroup({ node, label, failures }) {
  node.firstChild.firstChild.textContent = `${label}${failures ? ` · ${failures} com erro` : ''}`
  node.classList.toggle('failed', failures > 0)
}

function addResult(chat, entry) {
  const tool = chat.tools.get(entry.id)
  if (chat.doing?.id === entry.id) chat.doing = undefined
  if (!tool) return
  if (tool.canShow) {
    for (const shown of entry.shown) {
      const card = shownCard(shown)
      if (isPicture(shown.show)) {
        card.dataset.picture = shown.show
        card.querySelector('button').onclick = () => openPicture(card, () => openShown(shown))
      }
      chat.group = undefined
      log.append(card)
      pictures.observe(card)
    }
  }
  if (entry.diff) showDiff(tool.card, entry.diff, tool.path)
  else tool.card.append(element('pre', { className: 'wrap', tabIndex: 0 }, entry.text || '(sem saída)'))
  if (!entry.is_error) return
  tool.card.classList.add('failed')
  if (!tool.group) return
  tool.group.failures += 1
  labelGroup(tool.group)
}

/** Lines of a diff, numbered from their "@@ linha 13" headers. */
function numbered(text) {
  let number = 1
  let isFirst = true
  return text.split('\n').flatMap(line => {
    const [, start] = line.match(/^@@ linha (\d+)/) ?? []
    if (start) {
      number = Number(start)
      const gap = isFirst ? [] : [{ sign: ' ', text: '⋯' }]
      isFirst = false
      return gap
    }
    isFirst = false
    const sign = '+-'.includes(line[0] ?? ' ') ? line[0] : ' '
    return [{ sign, text: line.slice(1), number: sign === '-' ? '' : number++ }]
  })
}

function showDiff(card, { added, removed, text }, path) {
  const delta = element('span', { className: 'delta', role: 'img', ariaLabel: `${added} linhas a mais, ${removed} a menos` }, element('b', {}, `+${added}`), ' ', element('s', {}, `−${removed}`))
  card.firstChild.lastChild.before(delta)
  // The summary already says which file it is.
  card.lastChild.replaceWith(diffLines(numbered(text), path))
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

// Loaded when it is about to be seen: a long conversation may have hundreds.
const pictures = new IntersectionObserver(seen => seen.filter(({ isIntersecting }) => isIntersecting).forEach(({ target }) => {
  pictures.unobserve(target)
  target.load()
}))

async function imageAt(chat, { at, index }) {
  const response = await request(`${chat.path}/image?at=${at}&index=${index}`)
  if (!response.ok) throw new Error(await failureOf(response))
  const { media_type, data } = await response.json()
  return `data:${media_type};base64,${data}`
}

/** What Claude's message links to, as the conversation shows it. */
const linkedIn = text => [...element('div', {}, ...markdown(text)).querySelectorAll('.picture-link')].map(({ value, textContent }) => ({ path: value, text: textContent }))

/** All the pictures of the open conversation, asked for again only when it grew. */
async function picturesHere(chat) {
  if (chat.picturesAt === chat.next) return chat.pictures
  const [next, dir] = [chat.next, folder]
  const response = await request(`${chat.path}/pictures`)
  if (!response.ok) throw new Error(await failureOf(response))
  chat.pictures = picturesOf(await response.json(), linkedIn, isPicture).map(picture => (
    { ...picture, load: () => picture.path ? pictureAt(dir ?? '/', picture.path) : imageAt(chat, picture) }))
  chat.picturesAt = next
  return chat.pictures
}

const keyOf = node => node.dataset.picture ?? node.value
const withKey = key => [...log.querySelectorAll('[data-picture], .picture-link')].filter(node => keyOf(node) === key)

/** Opens the gallery on a picture of the conversation, or only that picture when there is no gallery to open. */
async function openPicture(node, otherwise) {
  const chat = current
  if (chat.agent) return otherwise()
  const same = withKey(keyOf(node))
  const later = same.length - 1 - same.indexOf(node)
  const all = await picturesHere(chat).catch(() => [])
  if (current !== chat) return
  const picture = all.find(each => each.key === keyOf(node) && each.later === later)
  if (picture) openGallery(all, picture, goToPicture)
  else otherwise()
}

/** Scrolls to a picture, reading the conversation again from its prompt when it is not on screen. */
function goToPicture(picture) {
  if (reveal(picture)) return
  const { id, path, close } = current
  close()
  pictures.disconnect()
  log.replaceChildren(marker('O começo da conversa não aparece aqui.'))
  start({ id, path, next: picture.from, sought: picture })
}

/** Returns whether the picture, or at least its prompt, is there to be seen. */
function reveal({ key, later, from }) {
  const node = withKey(key).at(-1 - later)
  for (let part = node?.closest('details'); part; part = part.parentElement.closest('details')) part.open = true
  // What to show may leave out the message it is in.
  const place = node?.checkVisibility() ? node : current.prompts.find(({ at }) => at === from)?.node
  place?.scrollIntoView({ block: 'center' })
  return Boolean(place)
}

const MENU_PICTURES = 4
/** The latest pictures in the menu of the conversation. */
export async function showMenuPictures() {
  const chat = current
  const box = byId('menu-pictures')
  const isSame = chat && box.dataset.of === chat.id
  if (!isSame) box.hidden = true
  if (!chat || chat.agent || chat.next === undefined) return
  const all = await picturesHere(chat).catch(error => {
    console.warn('pictures', error)
    return []
  })
  if (current !== chat) return
  box.dataset.of = chat.id
  box.hidden = !all.length
  byId('pictures-count').textContent = all.length
  // The captures Claude makes to look at its own work are many, and seldom what is sought.
  const chosen = all.filter(({ kind }) => kind !== 'tool')
  box.lastElementChild.replaceChildren(...(chosen.length ? chosen : all).slice(0, MENU_PICTURES).map(picture => {
    const button = element('button', { type: 'button', ariaLabel: picture.title, onclick: () => openGallery(all, picture, goToPicture) })
    return lazy(picture, button)
  }))
  byId('open-gallery').onclick = () => openGallery([...chosen, ...all.filter(({ kind }) => kind === 'tool')], undefined, goToPicture)
}

function addImage(chat, { at, index, tool_id }) {
  const card = tool_id && chat.tools.get(tool_id)?.card
  if (tool_id && !card) return
  const title = tool_id ? 'Imagem da ferramenta' : 'Imagem enviada'
  const picture = element('button', { type: 'button', className: tool_id ? 'picture' : 'picture sent' }, 'Carregando imagem…')
  picture.dataset.picture = `${at}-${index}`
  picture.load = async () => {
    try {
      const src = await imageAt(chat, { at, index })
      picture.replaceChildren(element('img', { src, alt: title }))
      picture.onclick = () => openPicture(picture, () => openImage(src, title))
    } catch (error) {
      picture.textContent = `${error.message} Toque para tentar de novo.`
      picture.onclick = picture.load
    }
  }
  if (card) card.append(picture)
  else log.append(picture)
  pictures.observe(picture)
}

/** What Claude says before more work is not the final answer. */
function markInterim(chat, entry) {
  if (entry.kind === 'tool' || entry.kind === 'assistant') chat.answer?.classList.add('interim')
  if (['tool', 'assistant', 'user', 'finished'].includes(entry.kind)) chat.answer = undefined
}

/** Takes off the screen the prompt at `to` and what came after it. */
function dropFrom(chat, to) {
  const start = chat.prompts.findIndex(prompt => prompt.at >= to)
  if (start < 0) return
  const { node } = chat.prompts[start]
  while (node.nextSibling) node.nextSibling.remove()
  node.remove()
  chat.prompts.length = start
  chat.group = chat.answer = undefined
  if (chat.tasks?.all.size) log.append(chat.tasks.node)
}

const rewindDialog = byId('rewind')

export async function goBack(prompt) {
  const chat = current
  byId('rewind-prompt').textContent = prompt.text
  rewindDialog.returnValue = ''
  rewindDialog.showModal()
  await new Promise(resolve => { rewindDialog.addEventListener('close', resolve, { once: true }) })
  const choice = rewindDialog.returnValue
  if (!choice || current !== chat) return
  const status = byId('composer-status')
  status.textContent = 'Voltando…'
  const same = chat.prompts.filter(({ at, text }) => at >= prompt.at && text === prompt.text)
  const failure = await send(`${chat.path}/rewind`, { prompt: prompt.text, nth: same.length, restores_code: choice === 'code' })
  if (current !== chat) return
  status.textContent = failure ?? 'A conversa voltou. O que veio depois só some de vez quando você mandar a próxima mensagem.'
  if (failure) return
  dropFrom(chat, prompt.at)
  if (!message.value) fillMessage(() => prompt.text)
}

function addPrompt(chat, { text, at }) {
  const node = element('div', { className: 'user' }, text)
  log.append(node)
  if (at === null) return
  chat.prompts.push({ text, at, node })
}

const COPIED_MS = 1_600
function copyButton(text) {
  const button = element('button', { type: 'button', className: 'icon-btn touch bare', ariaLabel: 'Copiar a resposta', title: 'Copiar a resposta' }, icon('copy'))
  button.onclick = () => {
    if (!copyText(text)) return
    button.replaceChildren(icon('check'))
    button.ariaLabel = 'Copiada'
    setTimeout(() => {
      button.replaceChildren(icon('copy'))
      button.ariaLabel = 'Copiar a resposta'
    }, COPIED_MS)
  }
  return button
}

export const promptsOnScreen = () => current?.prompts ?? []
/** The menu of Claude Code goes back to prompts, not to commands. */
export const pastPrompts = () => promptsOnScreen().filter(({ text }) => !/^[/!]/.test(text)).toReversed()
export const openFolder = () => folder ?? ''

/** Changes the message being written, given what is already typed. */
export function fillMessage(change) {
  message.value = change(message.value.trim())
  message.dispatchEvent(new Event('input'))
  message.focus()
}

/** What waits for Claude to read it, offered to go at once. */
function showQueue({ queue }) {
  byId('queued').hidden = !queue.length
  byId('queued-text').textContent = `${queue.length > 1 ? `${queue.length} na fila` : 'Na fila'}: ${queue.at(-1) ?? ''}`
}

byId('send-now').onclick = async ({ currentTarget: button }) => {
  const chat = current
  button.disabled = true
  const failure = await send(`${chat.path}/send-now`)
  button.disabled = false
  if (current === chat) byId('composer-status').textContent = failure ?? ''
}

function add(chat, entry) {
  if (entry.kind === 'queue') {
    chat.queue = queueAfter(chat.queue, entry)
    return
  }
  // Nothing waits past the end of a turn: what is left was never read, as when Claude Code is closed.
  if (entry.kind === 'finished') chat.queue = []
  markInterim(chat, entry)
  if (['user', 'interrupted', 'finished'].includes(entry.kind)) chat.doing = undefined
  if (entry.kind === 'image') return addImage(chat, entry)
  if (entry.kind === 'tool') return addTool(chat, entry)
  if (entry.kind === 'result') return addResult(chat, entry)
  if (entry.kind === 'task') return showTask(chat, entry)
  if (entry.kind === 'thinking') {
    const thought = element('details', { className: 'thinking', open: detail.value === 'open' }, element('summary', {}, 'Raciocínio'), element('div', {}, ...markdown(entry.text)))
    // Between two actions it goes with them, so that a long run of both is one line.
    return (chat.group?.node ?? log).append(thought)
  }
  chat.group = undefined
  switch (entry.kind) {
    case 'user': return addPrompt(chat, entry)
    case 'rewound': return dropFrom(chat, entry.to)
    case 'assistant':
      chat.answer = element('div', { className: 'assistant' }, ...markdown(entry.text))
      chat.answer.append(element('div', { className: 'answer-actions' }, copyButton(entry.text), ...listenButton(chat.answer)))
      if (folder) showPictures(chat.answer, folder)
      return log.append(chat.answer)
    case 'finished': return log.append(marker(`Trabalhou por ${duration(entry.duration_ms)}`))
    case 'output': return log.append(element('pre', { className: 'output wrap', tabIndex: 0 }, entry.text))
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
  byId('doing').textContent = chat.writing ? 'Escrevendo' : chat.doing?.text ?? 'Pensando'
  linkAgents(chat)
  showQueue(chat)
  if (follows) goToEnd()
  if (chat.sought) reveal(chat.sought)
  chat.sought = undefined
  showReading()
}

let agents = []

/** From the call that started a subagent to its conversation. */
function linkAgents(chat) {
  for (const { id, tool_id } of agents) {
    const card = chat.tools.get(tool_id)?.card
    if (chat.agent || !card || card.querySelector('.agent')) continue
    card.append(element('a', { className: 'agent', href: `#/s/${chat.id}/a/${id}` }, 'Ver a conversa do subagente'))
  }
}

/** After /clear, what was said is no longer what Claude knows. */
export function showCleared() {
  if (!current || current.isCleared) return
  current.isCleared = true
  current.close()
  log.replaceChildren(marker('Contexto limpo. A próxima mensagem começa do zero.'))
}

/** Lists the subagents of the open session again when `updatedAt` changes. */
export async function showAgents(updatedAt) {
  const chat = current
  const box = byId('agents')
  if (!chat || chat.agent) {
    box.hidden = true
    return
  }
  if (chat.agentsAt === updatedAt) return
  chat.agentsAt = updatedAt
  const response = await request(`${chat.path}/agents`).catch(() => undefined)
  if (current !== chat) return
  if (!response?.ok) {
    chat.agentsAt = undefined
    return
  }
  agents = await response.json()
  if (current !== chat) return
  const working = agents.filter(agent => !agent.is_finished).length
  box.hidden = !agents.length
  box.firstChild.textContent = `Subagentes: ${agents.length}${working ? ` · ${working} sem terminar` : ''}`
  box.lastChild.replaceChildren(...agents.map(({ id, kind, description, is_finished }) => element('li', {},
    element('a', { href: `#/s/${chat.id}/a/${id}` }, `${is_finished ? '✓' : '▸'} ${description ?? kind} · ${kind}${is_finished ? '' : ' · sem terminar'}`))))
  linkAgents(chat)
}

/**
 * Shows the conversation of a session, or of one of its subagents, until
 * another one, or none, is opened. `cwd` is where the session works.
 */
export function openChat(id, agent, cwd) {
  folder = cwd
  if (current?.id === id && current?.agent === agent) return
  if (current) {
    cancelDictation()
    if (!current.agent) drafts.set(current.id, message.value)
    current.close()
  }
  pictures.disconnect()
  agents = []
  byId('agents').hidden = true
  log.replaceChildren()
  byId('to-end').hidden = byId('queued').hidden = true
  byId('dock').classList.remove('is-reading')
  byId('composer-status').textContent = composer.dataset.held = ''
  message.value = drafts.get(id) ?? ''
  showAttachments(id)
  if (!id) {
    current = undefined
    return
  }
  const path = `/api/sessions/${id}${agent ? `/agents/${agent}` : ''}`
  start({ id, agent, path })
}

/** Follows a conversation from `next`, or from its last part. */
function start(place) {
  const chat = { ...place, tools: new Map(), prompts: [], queue: [] }
  chat.close = follow(
    () => `${chat.path}/chat${chat.next === undefined ? '' : `?after=${chat.next}`}`,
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
  button.textContent = text
  button.ariaLabel = `Sugestão: ${text}`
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

/** Why the composer is closed, or nothing when a message can be sent. */
export function holdComposer(reason) {
  const isDenying = Boolean(current) && deniesByMessage(current.id)
  // What was said about the last request is not about this one.
  if (isDenying && !composer.classList.contains('is-denying')) byId('composer-status').textContent = ''
  composer.classList.toggle('is-denying', isDenying)
  message.placeholder = isDenying ? 'Ou negue e diga o que mudar' : 'Mensagem para o Claude'
  sendButton.ariaLabel = sendButton.title = isDenying ? 'Negar o pedido e enviar' : 'Enviar'
  sendButton.disabled = Boolean(reason) || composer.dataset.sending === 'true'
  if (isDenying || reason) byId('dock').classList.remove('is-reading')
  if (reason === composer.dataset.held) return
  byId('composer-status').textContent = reason
  composer.dataset.held = reason
}

composer.onsubmit = async event => {
  event.preventDefault()
  const chat = current
  const typed = message.value.trim()
  const files = attachmentsOf(chat.id)
  // Claude Code reads what comes after an "@".
  const text = [typed, files.map(({ path }) => `@${path}`).join(' ')].filter(Boolean).join('\n')
  if (!text || sendButton.disabled) return
  cancelDictation()
  composer.dataset.sending = 'true'
  sendButton.disabled = true
  byId('composer-status').textContent = 'Enviando…'
  const isDenying = deniesByMessage(chat.id)
  const failure = isDenying ? await denyWith(chat.id, text) : await send(`/api/sessions/${chat.id}/message`, { text })
  composer.dataset.sending = 'false'
  sendButton.disabled = Boolean(composer.dataset.held)
  if (!failure) dropAttachments(chat.id, files)
  if (current !== chat) {
    // Another session is open: its draft is not this message.
    if (!failure) drafts.delete(chat.id)
    return
  }
  byId('composer-status').textContent = failure ?? (isDenying ? 'Pedido negado, com a sua mensagem.' : 'Enviado. Se o Claude estiver ocupado, ele lê em seguida.')
  if (failure) return
  if (message.value.trim() === typed) message.value = ''
  goToEnd()
}

log.addEventListener('click', event => {
  const link = event.target.closest('.file-link')
  if (link && folder) {
    const open = () => openFile(folder, link.value)
    if (link.matches('.picture-link')) openPicture(link, open)
    else open()
  }
  const visual = event.target.closest('.visual-link')
  if (visual) openVisual(visual.value)
})

const quote = byId('quote')
let excerpt = ''

document.addEventListener('selectionchange', () => {
  const selection = getSelection()
  const isIn = id => byId(id).contains(selection.anchorNode)
  excerpt = isIn('chat') || isIn('screen') ? selection.toString().trim() : ''
  quote.hidden = !excerpt || !openSessionId()
})
const openSessionId = () => location.hash.match(/^#\/s\/([\w-]+)/)?.[1]
// Keeps the selection until the click.
quote.onpointerdown = event => event.preventDefault()
quote.onclick = event => {
  const answer = event.target.closest('button')
  if (!answer) return
  const text = `${excerpt.split('\n').map(line => `> ${line}`).join('\n')}\n${answer.value}`
  const isWriting = current && !current.agent
  if (isWriting) message.value = [message.value.trim(), text].filter(Boolean).join('\n\n')
  else addToDraft(openSessionId(), text)
  getSelection().removeAllRanges()
  quote.hidden = true
  if (isWriting) {
    suggest(suggested)
    if (!answer.value) message.focus()
  } else {
    byId('keyboard-status').textContent = 'O trecho está na mensagem do Chat.'
  }
}

/** Further than what the composer gives back, or it would come and go at the same place. */
const READING_PX = 260
/** While reading back, with nothing written, the composer is only its buttons. */
function showReading() {
  const { classList } = byId('dock')
  const isFar = log.scrollHeight - log.scrollTop - log.clientHeight > (classList.contains('is-reading') ? NEAR_END_PX : READING_PX)
  const isBusy = message.value || message === document.activeElement || byId('attachments').children.length || composer.dataset.held || byId('dock-requests').children.length || byId('dictate').ariaPressed === 'true'
  classList.toggle('is-reading', isFar && !isBusy)
  byId('to-end').hidden = log.hidden || isAtEnd()
}
log.onscroll = showReading
byId('write').onclick = () => {
  byId('dock').classList.remove('is-reading')
  message.focus()
}
byId('to-end').onclick = goToEnd
