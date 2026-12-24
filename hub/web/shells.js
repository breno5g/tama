import { byId, confirmed, element, failureOf, request, send } from './hub.js'

const REFRESH_MS = 2_000
const box = byId('shells')
const dialog = byId('shell')
const output = byId('shell-output')
const status = byId('shell-status')
const stop = byId('shell-stop')
let listed = {}
/** The one being read. */
let reading

const RESULT = { completed: 'terminou', failed: 'falhou', killed: 'parado' }
const titleOf = shell => shell.description ?? shell.command.split('\n')[0]

function stateOf({ is_running: isRunning, status: result, exit_code: code }) {
  if (isRunning) return 'rodando'
  return `${RESULT[result] ?? 'encerrado'}${code ? ` (código ${code})` : ''}`
}

/** Lists the background commands of the open session again when `updatedAt` changes. */
export async function showShells(id, updatedAt) {
  if (listed.id === id && listed.updatedAt === updatedAt) return
  if (listed.id !== id) box.hidden = true
  const latest = listed = { id, updatedAt }
  if (!id) return
  const response = await request(`/api/sessions/${id}/shells`).catch(() => undefined)
  if (listed !== latest) return
  if (!response?.ok) {
    listed = {}
    return
  }
  const shells = await response.json()
  if (listed !== latest) return
  const running = shells.filter(shell => shell.is_running).length
  box.hidden = !shells.length
  box.firstElementChild.textContent = `Em segundo plano: ${shells.length}${running ? ` · ${running} rodando` : ''}`
  box.lastElementChild.replaceChildren(...shells.map(shell => element('li', {},
    element('button', { type: 'button', className: 'entry', onclick: () => read(id, shell) },
      element('span', {}, `${shell.is_running ? '▸' : '✓'} ${titleOf(shell)}`), element('small', {}, stateOf(shell))))))
}

async function read(id, shell) {
  const here = reading = Symbol(shell.id)
  const path = `/api/sessions/${id}/shells/${shell.id}`
  byId('shell-title').textContent = titleOf(shell)
  byId('shell-command').textContent = shell.command
  output.textContent = ''
  status.textContent = 'Abrindo…'
  stop.hidden = true
  stop.onclick = async () => {
    if (!await confirmed(`Parar "${titleOf(shell)}"? O comando é encerrado no PC.`, 'Parar')) return
    const failure = await send(`${path}/stop`)
    if (reading === here) status.textContent = failure ?? 'Pedi para parar.'
  }
  dialog.showModal()
  while (reading === here) {
    let isRunning = true
    try {
      const response = await request(path)
      if (!response.ok) throw new Error(await failureOf(response))
      const latest = await response.json()
      if (reading !== here) return
      const isAtEnd = output.scrollHeight - output.scrollTop - output.clientHeight < 40
      isRunning = latest.is_running
      // Without the colour codes; a line drawn again keeps only its last version.
      const text = latest.text.replace(/\x1b\[[\d;?]*[A-Za-z]/g, '').replace(/[^\n]*\r(?!\n)/g, '')
      if (output.textContent !== text) output.textContent = text
      if (isAtEnd) output.scrollTop = output.scrollHeight
      stop.hidden = !isRunning
      status.textContent = [isRunning ? 'Rodando' : 'Encerrado', latest.is_partial && 'só o final aparece aqui', !text && 'sem saída'].filter(Boolean).join(' · ')
    } catch (error) {
      if (reading !== here) return
      status.textContent = error.message
      if (stop.hidden) return
    }
    if (!isRunning) {
      // Its state in the list changed too.
      const { updatedAt } = listed
      listed = { id }
      return showShells(id, updatedAt)
    }
    await new Promise(resolve => { setTimeout(resolve, REFRESH_MS) })
  }
}

byId('shell-close').onclick = () => dialog.close()
dialog.onclose = () => { reading = undefined }
