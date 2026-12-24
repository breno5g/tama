import { icon } from './graphics.js'
import { byId, confirmed, copyText, element, projectName, send } from './hub.js'

const dialog = byId('organize')
const content = byId('organize-content')
const status = byId('organize-status')
let session
let panes = []

const nameOf = pane => `${pane.claude ? 'Claude' : pane.command} · ${projectName(pane.cwd)}`

/** Every change is made through a pane, whose id does not change when windows move. */
async function arrange(pane, change) {
  status.textContent = await send(`/api/panes/${pane.id}/arrange`, change) ?? ''
}

const action = (label, name, onclick, disabled = false) => {
  const button = element('button', { type: 'button', className: label instanceof Element ? 'icon-btn touch' : '', onclick, disabled }, label)
  button.setAttribute('aria-label', name)
  return button
}

function nameForm(label, value, onName) {
  const input = element('input', { value, defaultValue: value, required: true, maxLength: 60, autocapitalize: 'off' })
  const form = element('form', { className: 'row' }, input, element('button', {}, 'Renomear'))
  input.setAttribute('aria-label', label)
  form.onsubmit = event => {
    event.preventDefault()
    input.defaultValue = input.value
    onName(input.value)
  }
  return form
}

function paneItem(pane, windows, own) {
  const others = windows.filter(window => window !== own)
  const place = element('select', {},
    element('option', { value: '' }, 'Mover para…'),
    ...(own.length > 1 ? [element('option', { value: 'new' }, 'janela nova')] : []),
    ...others.map(([first]) => element('option', { value: first.id }, `janela ${first.window}: ${first.window_name}`)))
  place.setAttribute('aria-label', `Mover ${nameOf(pane)}`)
  place.disabled = place.children.length === 1
  place.onchange = () => arrange(pane, place.value === 'new' ? { change: 'break' } : { change: 'join', to: Number(place.value) })
  return element('li', {}, element('span', {}, nameOf(pane)), place)
}

function windowPart(own, index, windows) {
  const [first] = own
  const title = `janela ${first.window}`
  const swap = other => arrange(first, { change: 'swap_window', with: other[0].id })
  const close = async () => {
    const what = own.map(nameOf).join(', ')
    if (await confirmed(`Fechar a ${title}? Isto encerra: ${what}.`, 'Fechar')) arrange(first, { change: 'close_window' })
  }
  return element('section', {},
    element('h3', {}, `Janela ${first.window}`),
    nameForm(`Nome da ${title}`, first.window_name, name => arrange(first, { change: 'rename_window', name })),
    element('div', { className: 'row' },
      action(icon('up'), `Mover a ${title} para antes`, () => swap(windows[index - 1]), index === 0),
      action(icon('down'), `Mover a ${title} para depois`, () => swap(windows[index + 1]), index === windows.length - 1),
      action('Dividir', `Abrir outro terminal na ${title}`, () => arrange(own.find(pane => pane.is_active) ?? first, { change: 'split' })),
      action('Fechar', `Fechar a ${title}`, close)),
    element('ul', {}, ...own.map(pane => paneItem(pane, windows, own))))
}

function show() {
  const inSession = panes.filter(pane => pane.session === session)
  const [first] = inSession
  if (!first) {
    dialog.close()
    return
  }
  const windows = [...Map.groupBy(inSession, pane => pane.window).values()]
  const close = async () => {
    const question = `Fechar a sessão ${session} inteira? Isto encerra ${inSession.length} terminais: ${inSession.map(nameOf).join(', ')}.`
    if (await confirmed(question, 'Fechar tudo')) arrange(first, { change: 'close_session' })
  }
  content.replaceChildren(
    nameForm('Nome da sessão', session, name => arrange(first, { change: 'rename_session', name })),
    element('div', { className: 'row' }, action('Copiar o link do app', `Copiar o link da sessão ${session}`, () => {
      const link = `tama://open/t/${encodeURIComponent(session)}`
      status.textContent = copyText(link) ? 'Link copiado. Ele abre esta sessão no app; com /número no fim, uma janela.' : link
    }), action('Fechar a sessão', `Fechar a sessão ${session}`, close)),
    ...windows.map(windowPart))
}

/** A name being typed is not erased by news from tmux. */
const isTyping = () => [...content.querySelectorAll('input')].some(input => input.value !== input.defaultValue)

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
  status.textContent = ''
  dialog.showModal()
  show()
}
byId('organize-close').onclick = () => dialog.close()
