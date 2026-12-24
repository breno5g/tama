import { icon } from './graphics.js'
import { byId, confirmed, copyText, element, projectName, send } from './hub.js'

const dialog = byId('organize')
const content = byId('organize-content')
const status = byId('organize-status')
const back = byId('organize-back')
let session
/** The window being arranged; without one, the whole session is on screen. */
let windowId
let panes = []
let busy = new Set()

/** The conversations in the middle of a turn. */
export function followBusy(ids) {
  busy = new Set(ids)
}

const nameOf = pane => `${pane.claude ? 'Claude' : pane.command} · ${projectName(pane.cwd)}`

const KEPT = 'As conversas do Claude ficam guardadas no PC.'

/** Closes one terminal, once the user agrees. Returns what went wrong, if anything did. */
export async function closePane(pane) {
  const project = projectName(pane.cwd)
  const what = !pane.claude ? `Fechar este terminal em ${project}? Isto encerra: ${pane.command}.`
    : busy.has(pane.claude) ? `Fechar o Claude em ${project}? Ele está no meio de um turno e para na hora. A conversa fica guardada no PC.`
      : `Fechar o Claude em ${project} e o terminal dele? A conversa fica guardada no PC.`
  const isLast = !panes.some(each => each.session === pane.session && each.id !== pane.id)
  if (!await confirmed(isLast ? `${what} É o último da sessão ${pane.session}, que fecha junto.` : what, 'Fechar')) return undefined
  const isOnScreen = [`#/p/${pane.id}`, `#/s/${pane.claude}`].includes(location.hash)
  const failure = await send(`/api/panes/${pane.id}/close`)
  if (!failure && isOnScreen) location.hash = '#/'
  return failure
}

/** The button at the end of the row of a terminal. */
export const closeButton = (pane, onDone) => element('button', {
  type: 'button', className: 'icon-btn touch bare', title: 'Fechar', ariaLabel: `Fechar ${nameOf(pane)}`,
  onclick: async () => onDone(await closePane(pane) ?? ''),
}, icon('close'))

const say = text => { status.textContent = text }

/** Every change is made through a pane, whose id does not change when windows move. Returns whether it worked. */
async function arrange(pane, change) {
  const failure = await send(`/api/panes/${pane.id}/arrange`, change)
  say(failure ?? '')
  return !failure
}

function row(title, meta, end, onclick) {
  return element(onclick ? 'button' : 'div', { ...(onclick && { type: 'button', onclick }), className: `list-row plain${meta ? '' : ' single'}` },
    element('span', { className: 'list-row-title' }, title),
    ...(meta ? [element('span', { className: 'list-row-meta' }, meta)] : []),
    element('span', { className: 'list-row-end' }, end))
}
const list = (...rows) => element('div', { className: 'list' }, ...rows)
const heading = text => element('h3', { className: 'nav-section' }, text)
const button = (text, className, onclick) => element('button', { type: 'button', className: `btn block ${className}`, onclick }, text)

/** Gives way to a field with the name when touched. */
function renameRow(label, value, onName) {
  const item = row('Renomear', '', icon('next'), () => {
    const input = element('input', { value, required: true, maxLength: 60, autocapitalize: 'off', enterKeyHint: 'done', ariaLabel: label })
    const form = element('form', { className: 'row' }, input, element('button', { className: 'btn btn-secondary' }, 'Salvar'))
    form.onsubmit = async event => {
      event.preventDefault()
      if (!await onName(input.value)) return
      form.remove()
      show()
    }
    item.replaceWith(form)
    input.select()
  })
  return item
}

function paneRow(pane, windows, own) {
  const others = windows.filter(window => window !== own)
  const options = [
    ...(own.length > 1 ? [element('option', { value: 'new' }, 'Janela nova')] : []),
    ...others.map(([first]) => element('option', { value: first.id }, first.window_name)),
  ]
  const place = element('select', { ariaLabel: `Mover ${nameOf(pane)}` }, element('option', { value: '', hidden: true }, 'Mover'), ...options)
  place.onchange = async () => {
    const isDone = await arrange(pane, place.value === 'new' ? { change: 'break' } : { change: 'join', to: Number(place.value) })
    if (!isDone) place.value = ''
  }
  return element('div', { className: 'closable' },
    row(pane.claude ? 'Claude' : pane.command, projectName(pane.cwd), options.length ? place : ''),
    closeButton(pane, say))
}

/** Asks before closing several terminals at once. */
const agreed = (what, own, action) => confirmed(
  `Fechar ${what}? Isto encerra: ${own.map(nameOf).join(', ')}.${own.some(pane => pane.claude) ? ` ${KEPT}` : ''}`, action)

function windowParts(own, windows) {
  const [first] = own
  const index = windows.indexOf(own)
  const step = (name, label, other) => element('button', {
    type: 'button', ariaLabel: label, disabled: !other, onclick: () => arrange(first, { change: 'swap_window', with: other[0].id }),
  }, icon(name))
  const close = async () => {
    if (await agreed(`a janela ${first.window_name}`, own, 'Fechar') && await arrange(first, { change: 'close_window' })) openWindow(undefined)
  }
  const position = row('Posição na sessão', '', '')
  position.lastChild.classList.add('stepper')
  position.lastChild.append(step('up', 'Mover para antes', windows[index - 1]), step('down', 'Mover para depois', windows[index + 1]))
  return [
    heading('Terminais'),
    list(...own.map(pane => paneRow(pane, windows, own))),
    button('Dividir com outro terminal', 'btn-secondary', () => arrange(own.find(pane => pane.is_active) ?? first, { change: 'split' })),
    heading('Janela'),
    list(renameRow('Nome da janela', first.window_name, name => arrange(first, { change: 'rename_window', name })), ...(windows.length > 1 ? [position] : [])),
    button('Fechar a janela', 'btn-quiet danger', close),
  ]
}

function windowRow(own) {
  const [{ window_id: id, window_name: name }] = own
  return row(name, `${own.length > 1 ? `${own.length} terminais: ` : ''}${own.map(nameOf).join(', ')}`, icon('next'), () => openWindow(id))
}

function sessionParts(inSession, windows) {
  const [first] = inSession
  const close = async () => {
    if (await agreed(`a sessão ${session} inteira`, inSession, 'Fechar tudo')) arrange(first, { change: 'close_session' })
  }
  const copyLink = () => {
    const link = `tama://open/t/${encodeURIComponent(session)}`
    say(copyText(link) ? 'Link copiado. Ele abre esta sessão no app; com /número no fim, uma janela.' : link)
  }
  return [
    heading('Janelas'),
    list(...windows.map(windowRow)),
    button('Nova janela', 'btn-secondary', () => arrange(windows.at(-1)[0], { change: 'new_window' })),
    heading('Sessão'),
    list(renameRow('Nome da sessão', session, name => arrange(first, { change: 'rename_session', name })),
      row('Copiar o link do app', 'abre esta sessão direto no tama', icon('copy'), copyLink)),
    button('Fechar a sessão inteira', 'btn-quiet danger', close),
  ]
}

function show() {
  const inSession = panes.filter(pane => pane.session === session)
  if (!inSession.length) {
    dialog.close()
    return
  }
  const windows = [...Map.groupBy(inSession, pane => pane.window_id).values()]
  const own = windows.find(([first]) => first.window_id === windowId)
  if (windowId !== undefined && !own) {
    windowId = undefined
    say('Essa janela fechou.')
  }
  back.hidden = !own
  byId('organize-title').textContent = own ? own[0].window_name : session
  content.replaceChildren(...(own ? windowParts(own, windows) : sessionParts(inSession, windows)))
}

function openWindow(id) {
  windowId = id
  say('')
  show()
  content.parentElement.scrollTop = 0
  if (dialog.open) byId(id === undefined ? 'organize-close' : 'organize-back').focus()
}
back.onclick = () => openWindow(undefined)
// Back goes up a step before it closes the sheet.
dialog.oncancel = event => {
  if (windowId === undefined) return
  event.preventDefault()
  openWindow(undefined)
}

/** A name being typed is not erased by news from tmux. */
const isTyping = () => Boolean(content.querySelector('form')) && panes.some(pane => pane.session === session)

export function updateOrganizer(latest) {
  // Only the time of the last activity changes often, and it is not shown here.
  const shape = list => JSON.stringify(list.map(pane => ({ ...pane, active_at: 0 })))
  const isSame = shape(latest) === shape(panes)
  const wasInSession = new Set(panes.filter(pane => pane.session === session).map(pane => pane.id))
  panes = latest
  // Renamed, here or on the computer.
  if (!panes.some(pane => pane.session === session)) session = panes.find(pane => wasInSession.has(pane.id))?.session ?? session
  if (dialog.open && !isSame && !isTyping()) show()
}

export function organize(name) {
  session = name
  windowId = undefined
  say('')
  dialog.showModal()
  show()
}
byId('organize-close').onclick = () => dialog.close()
