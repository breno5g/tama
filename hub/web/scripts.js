import { byId, element, send } from './hub.js'
import { openShown } from './shown.js'
import { openFile } from './viewer.js'

const box = byId('scripts')
const quiet = byId('quiet')
const status = byId('scripts-status')
let isQuiet = false

const hour = seconds => new Date(seconds * 1000).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })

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
    ...(show ? [element('button', { type: 'button', onclick: () => openShown({ show, text }) }, 'Abrir')] : []),
    ...(image && !show ? [element('button', { type: 'button', onclick: () => openFile('/', image, true) }, 'Ver imagem')] : []), dismiss)
  item.dataset.id = id
  return item
}

export function showScripts(state) {
  const { jobs = [] } = state
  // What a conversation shows is in it.
  const alerts = (state.alerts ?? []).filter(alert => !(alert.show && alert.session_id))
  isQuiet = Boolean(state.is_quiet)
  quiet.textContent = isQuiet ? 'Voltar a avisar' : 'Silenciar este PC'
  byId('quiet-note').hidden = !isQuiet
  box.hidden = !alerts.length && !jobs.length
  byId('dismiss-all').hidden = alerts.length < 2
  box.querySelector('ul').replaceChildren(...jobs.map(jobItem), ...alerts.toReversed().map(alertItem))
}

quiet.onclick = () => tell('/api/quiet', { is_quiet: !isQuiet }, byId('quiet-status'))
byId('dismiss-all').onclick = () => tell('/api/alerts/dismiss')
