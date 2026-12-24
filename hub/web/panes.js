import { icon } from './graphics.js'
import { ago, byId, confirmed, element, failureOf, follow, projectName, request, send } from './hub.js'

import { updateOrganizer, organize } from './organize.js'
import { pref } from './prefs.js'
import { checkSaved } from './saved.js'
import { matches } from './search.js'

let panes = []
let close
let onChange
let isLoaded = false

export const paneOf = sessionId => panes.find(pane => pane.claude === sessionId)
export const paneById = id => panes.find(pane => pane.id === id)

/** The pane behind a path of the API, of a pane or of a session. */
export function paneAt(path) {
  const id = path.split('/').pop()
  return path.startsWith('/api/panes/') ? paneById(Number(id)) : paneOf(id)
}
/** The pane in use in a window, or in the first one, of the tmux session with this name. */
export function paneNamed(session, window) {
  const inSession = panes.filter(pane => pane.session === session && (window === undefined || pane.window === Number(window)))
  return inSession.find(pane => pane.is_active) ?? inSession[0]
}
export const windowOf = here => panes.filter(pane => pane.session === here.session && pane.window === here.window)
export const arePanesKnown = () => isLoaded

export const hrefOf = pane => pane.claude ? `#/s/${pane.claude}` : `#/p/${pane.id}`

function paneLink(pane) {
  const row = element('a', { className: 'list-row', href: hrefOf(pane) }, icon('terminal'),
    element('span', { className: 'list-row-title' }, `${projectName(pane.cwd)} · ${pane.claude ? 'Claude' : pane.command}`),
    element('span', { className: 'list-row-meta' }, `${pref('panes') === 'flat' ? `${pane.session}, ` : ''}janela ${pane.window}: ${pane.window_name}`),
    element('span', { className: 'list-row-end' }, ago(pane.active_at)))
  row.firstChild.classList.add('lead')
  if (location.hash === `#/p/${pane.id}`) {
    row.classList.add('is-selected')
    row.setAttribute('aria-current', 'page')
  }
  return row
}

const rows = panes => element('div', { className: 'list' }, ...panes.map(paneLink))

export function showPanes() {
  const found = panes.filter(pane => matches(pane.session, pane.window_name, pane.command, pane.cwd, pane.claude && 'claude'))
  const parts = pref('panes') === 'flat' && found.length
    ? [rows(found.toSorted((a, b) => b.active_at - a.active_at))]
    : [...Map.groupBy(found, pane => pane.session)].flatMap(([session, inSession]) => [
      element('div', { className: 'heading' },
        element('h3', {}, `${session}${inSession[0].is_attached ? ' · aberta no PC' : ''}`),
        element('button', { type: 'button', className: 'icon-btn touch bare', title: 'Organizar', ariaLabel: `Organizar a sessão ${session}`, onclick: () => organize(session) }, icon('more'))),
      rows(inSession),
    ])
  byId('panes').replaceChildren(...(parts.length ? parts : [element('p', {}, panes.length ? 'Nenhum terminal com esse texto.' : 'O tmux não está aberto no PC.')]))
}

/** Keeps the list of tmux panes up to date from now on. */
export function followPanes(changed) {
  onChange = changed
  close?.()
  close = follow(() => '/api/panes', latest => {
    // When tmux ends, or starts anew, there may be something to open again.
    if (!isLoaded || !latest.length || !panes.length) checkSaved()
    panes = latest
    isLoaded = true
    showPanes()
    updateOrganizer(latest)
    byId('tmux-sessions').replaceChildren(...new Set(latest.map(pane => pane.session)).values().map(value => element('option', { value })))
    onChange()
  }, failure => byId('panes').replaceChildren(element('p', {}, failure)))
}

/**
 * Opens the 'window' or 'pane' that comes `step` after the terminal at `path`,
 * going around at the end. Returns whether there is another.
 */
export function goToNeighbour(path, what, step) {
  const here = paneAt(path)
  if (!here) return false
  const inSession = panes.filter(pane => pane.session === here.session)
  const windows = [...Map.groupBy(inSession, pane => pane.window).values()]
  const own = windows.find(window => window.includes(here))
  const around = (list, item) => list[(list.indexOf(item) + step + list.length) % list.length]
  const isPane = what === 'pane'
  const window = isPane ? own : around(windows, own)
  const target = isPane ? around(own, here) : window.find(pane => pane.is_active) ?? window[0]
  if (target === here) return false
  // Replaced, so that "back" still leads to the list.
  location.replace(hrefOf(target))
  return true
}

const form = byId('new-pane')
const projects = byId('projects')

const dialog = byId('new')
byId('new-close').onclick = () => dialog.close()
byId('open-new').onclick = async () => {
  dialog.showModal()
  if (projects.children.length > 1) return
  const response = await request('/api/projects').catch(() => undefined)
  if (!response?.ok) return
  projects.prepend(...(await response.json()).map(path => element('option', { value: path, title: path }, projectName(path))))
  projects.selectedIndex = 0
  chooseFolder()
}

function chooseFolder() {
  byId('other-folder').hidden = Boolean(projects.value)
  form.cwd.required = !projects.value
}
projects.onchange = chooseFolder

form.onsubmit = async event => {
  event.preventDefault()
  const button = form.querySelector('button')
  const status = byId('new-pane-status')
  button.disabled = true
  status.textContent = 'Abrindo…'
  try {
    const body = JSON.stringify({ cwd: projects.value || form.cwd.value.trim(), program: form.program.value, session: form.session.value.trim() || null })
    const response = await request('/api/panes', { method: 'POST', body })
    status.textContent = response.ok ? '' : await failureOf(response)
    if (response.ok) {
      dialog.close()
      location.hash = `#/p/${(await response.json()).id}`
    }
  } catch {
    status.textContent = 'Sem conexão com o hub. Confira na lista se abriu antes de repetir.'
  }
  button.disabled = false
}

/** Returns what went wrong, if anything did. */
export async function closePane(pane) {
  const what = pane.claude ? 'o Claude e o terminal dele' : `este terminal (${pane.command})`
  const question = `Fechar ${what} em ${projectName(pane.cwd)}? O que estiver rodando nele é encerrado.`
  if (!await confirmed(question, 'Fechar')) return undefined
  const failure = await send(`/api/panes/${pane.id}/close`)
  if (!failure) location.hash = '#/'
  return failure
}
