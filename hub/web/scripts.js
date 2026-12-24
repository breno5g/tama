import { icon } from './graphics.js'
import { byId, element, previewPlace, send } from './hub.js'
import { openFile } from './viewer.js'

const box = byId('scripts')
const quiet = byId('quiet')
const status = byId('scripts-status')
let isQuiet = false

const hour = seconds => new Date(seconds * 1000).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })

/** Opens what `tama-hub show` was given. */
export function openShown(show) {
  if (show.startsWith('/')) openFile('/', show, true, true)
  else location.hash = previewPlace(show)
}

async function tell(path, body, shownIn = status) {
  shownIn.textContent = await send(path, body) ?? ''
}

function jobItem({ title, text, percent, started_at: startedAt }) {
  const progress = element('progress', { max: 100 })
  // Without a value the bar only says that it is running.
  if (Number.isInteger(percent)) progress.value = percent
  progress.setAttribute('aria-label', title)
  const known = [Number.isInteger(percent) && `${percent}%`, text, `desde ${hour(startedAt)}`]
  return element('li', {}, element('strong', {}, title), progress, element('small', {}, known.filter(Boolean).join(' · ')))
}

function alertItem({ id, text, title, origin, is_error: isError, at, url, image, show }) {
  const heading = [isError && 'Erro', title ?? origin ?? 'Aviso'].filter(Boolean).join(': ')
  const about = [title && origin, hour(at)].filter(Boolean).join(' · ')
  const dismiss = element('button', { type: 'button', onclick: () => tell(`/api/alerts/${id}/dismiss`) }, 'Dispensar')
  dismiss.setAttribute('aria-label', `Dispensar: ${heading}`)
  const item = element('li', { className: isError ? 'failed' : '' },
    element('strong', {}, heading), element('p', {}, text),
    ...(url ? [element('p', {}, element('a', { href: url, target: '_blank', rel: 'noreferrer' }, url))] : []),
    element('small', {}, about),
    ...(show ? [element('button', { type: 'button', onclick: () => openShown(show) }, 'Abrir')] : []),
    ...(image && !show ? [element('button', { type: 'button', onclick: () => openFile('/', image, true) }, 'Ver imagem')] : []), dismiss)
  item.dataset.id = id
  return item
}

function shownItem({ id, text, show }) {
  const dismiss = element('button', { type: 'button', className: 'icon-btn bare', ariaLabel: `Dispensar: ${text}`, onclick: () => tell(`/api/alerts/${id}/dismiss`, undefined, byId('composer-status')) }, icon('close'))
  return element('li', {}, element('span', {}, text), element('button', { type: 'button', className: 'btn btn-secondary', ariaLabel: `Abrir: ${text}`, onclick: () => openShown(show) }, 'Abrir'), dismiss)
}

let latestShown
/** What the open conversation shows, above the message box. */
export function showShown({ alerts = [] }, sessionId) {
  const shown = alerts.filter(alert => sessionId && alert.show && alert.session_id === sessionId)
  // Only when it changes, so that a tap never lands on a button just replaced.
  const key = JSON.stringify(shown.map(({ id }) => id))
  if (key === latestShown) return
  latestShown = key
  byId('dock-shown').replaceChildren(...shown.toReversed().map(shownItem))
}

export function showScripts(state) {
  const { alerts = [], jobs = [] } = state
  isQuiet = Boolean(state.is_quiet)
  quiet.textContent = isQuiet ? 'Voltar a avisar' : 'Silenciar este PC'
  byId('quiet-note').hidden = !isQuiet
  box.hidden = !alerts.length && !jobs.length
  byId('dismiss-all').hidden = alerts.length < 2
  box.querySelector('ul').replaceChildren(...jobs.map(jobItem), ...alerts.toReversed().map(alertItem))
}

quiet.onclick = () => tell('/api/quiet', { is_quiet: !isQuiet }, byId('quiet-status'))
byId('dismiss-all').onclick = () => tell('/api/alerts/dismiss')
