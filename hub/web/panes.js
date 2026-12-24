import { byId, element, failureOf, follow, projectName, request, send } from './hub.js'

let panes = []
let close
let onChange

export const paneOf = sessionId => panes.find(pane => pane.claude === sessionId)
export const paneById = id => panes.find(pane => pane.id === id)

function paneLink(pane) {
  const what = pane.claude ? 'Claude' : pane.command
  return element('li', {}, element('a', { href: pane.claude ? `#/s/${pane.claude}` : `#/p/${pane.id}` },
    element('strong', {}, what), ` · ${projectName(pane.cwd)}`))
}

function showPanes() {
  const sessions = Map.groupBy(panes, pane => pane.session)
  const parts = [...sessions].flatMap(([session, inSession]) => [
    element('h3', {}, `Sessão ${session}${inSession[0].is_attached ? ' (aberta no PC)' : ''}`),
    ...[...Map.groupBy(inSession, pane => pane.window)].map(([window, inWindow]) => element('section', {},
      element('h4', {}, `Janela ${window}: ${inWindow[0].window_name}`),
      element('ul', {}, ...inWindow.map(paneLink)))),
  ])
  byId('panes').replaceChildren(...(parts.length ? parts : [element('p', {}, 'O tmux não está aberto no PC.')]))
}

/** Keeps the list of tmux panes up to date from now on. */
export function followPanes(changed) {
  onChange = changed
  close?.()
  close = follow(() => '/api/panes', latest => {
    panes = latest
    showPanes()
    onChange()
  }, failure => byId('panes').replaceChildren(element('p', {}, failure)))
}

const form = byId('new-pane')
const projects = byId('projects')

byId('open-new').ontoggle = async () => {
  if (!byId('open-new').open || projects.children.length > 1) return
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
    const body = JSON.stringify({ cwd: projects.value || form.cwd.value.trim(), program: form.program.value })
    const response = await request('/api/panes', { method: 'POST', body })
    status.textContent = response.ok ? '' : await failureOf(response)
    if (response.ok) location.hash = `#/p/${(await response.json()).id}`
  } catch {
    status.textContent = 'Sem conexão com o hub. Confira na lista se abriu antes de repetir.'
  }
  button.disabled = false
}

/** Returns what went wrong, if anything did. */
export async function closePane(pane) {
  const what = pane.claude ? 'o Claude e o terminal dele' : `este terminal (${pane.command})`
  const dialog = byId('confirm-close')
  byId('closing').textContent = `Fechar ${what} em ${projectName(pane.cwd)}? O que estiver rodando nele é encerrado.`
  dialog.returnValue = ''
  dialog.showModal()
  await new Promise(resolve => dialog.addEventListener('close', resolve, { once: true }))
  if (dialog.returnValue !== 'close') return undefined
  const failure = await send(`/api/panes/${pane.id}/close`)
  if (!failure) location.hash = '#/'
  return failure
}
