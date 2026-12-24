import { byId, element, request, send } from './hub.js'

const box = byId('saved-tmux')
const status = byId('saved-status')
const buttons = [byId('saved-restore'), byId('saved-forget')]
const count = (number, one, many) => `${number} ${number === 1 ? one : many}`

/** Offers to open tmux as it was, when it ended with something open. */
export async function checkSaved() {
  const response = await request('/api/saved-tmux').catch(() => undefined)
  if (!response?.ok) return
  const saved = await response.json()
  box.hidden = !saved
  if (!saved) return
  const when = new Date(saved.seen_at * 1000).toLocaleString('pt-BR', { day: '2-digit', month: '2-digit', hour: '2-digit', minute: '2-digit' })
  const parts = [count(saved.windows, 'janela', 'janelas'), ...(saved.conversations ? [count(saved.conversations, 'conversa do Claude', 'conversas do Claude')] : [])]
  box.querySelector('p').replaceChildren(`O tmux fechou. Em ${when} ele tinha `, element('strong', {}, saved.sessions.join(', ')), `: ${parts.join(' e ')}.`)
}

async function act(path, doing) {
  buttons.forEach(button => { button.disabled = true })
  status.textContent = doing
  const failure = await send(path)
  buttons.forEach(button => { button.disabled = false })
  status.textContent = failure ?? ''
  if (!failure) await checkSaved()
}
byId('saved-restore').onclick = () => act('/api/saved-tmux/restore', 'Reabrindo…')
byId('saved-forget').onclick = () => act('/api/saved-tmux/forget', 'Dispensando…')
