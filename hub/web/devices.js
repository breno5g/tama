import { byId, confirmed, element, failureOf, isApp, request, send } from './hub.js'

const SHARED = 'shared'
const box = byId('devices')
const status = byId('devices-status')

const day = seconds => new Date(seconds * 1000).toLocaleDateString()

function label({ id, name, is_you, is_connected, seen_at }) {
  const state = is_connected ? 'conectado agora' : seen_at ? `visto em ${day(seen_at)}` : ''
  const title = id === SHARED ? 'Acesso compartilhado: scripts e aparelhos antigos' : name || 'Aparelho sem nome'
  return element('span', {}, element('strong', {}, title), element('br'),
    element('small', {}, [is_you && 'este aparelho', state].filter(Boolean).join(' · ')))
}

function question({ id, name, is_you }) {
  if (id === SHARED) return 'Trocar o acesso compartilhado? Scripts e aparelhos antigos que o usam param de funcionar até receberem outro.'
  if (is_you) return 'Tirar o acesso deste aparelho, que você está usando agora? Para voltar, vai precisar do PC.'
  return `Tirar o acesso de ${name || 'este aparelho'}? Ele é desconectado na hora.`
}

async function revoke(device) {
  const action = device.id === SHARED ? 'Trocar' : 'Tirar acesso'
  if (!await confirmed(question(device), action)) return
  status.textContent = await send(`/api/devices/${device.id}/revoke`) ?? 'Pronto.'
  show()
}

async function show() {
  try {
    const response = await request('/api/devices')
    if (!response.ok) throw new Error(await failureOf(response))
    const devices = await response.json()
    box.querySelector('ul').replaceChildren(...devices.map(device => element('li', {}, label(device),
      element('button', { type: 'button', onclick: () => revoke(device) }, device.id === SHARED ? 'Trocar' : 'Tirar acesso'))))
  } catch (error) {
    status.textContent = error.message
  }
}

box.ontoggle = () => {
  status.textContent = ''
  if (box.open) show()
}
byId('app-lock').hidden = !/tama-app\/2/.test(navigator.userAgent)

const openApp = byId('open-app')
openApp.hidden = isApp || !/Android/.test(navigator.userAgent)
openApp.firstElementChild.onclick = async () => {
  // The app gets access of its own, not this browser's.
  const response = await request('/api/pairings', { method: 'POST' }).catch(() => undefined)
  if (response?.ok) location.href = `tama://${location.host}/${(await response.json()).code}`
  else openApp.firstElementChild.textContent = 'Não consegui falar com o hub. Tocar para tentar de novo'
}
