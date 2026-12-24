import { appVersion, byId, confirmed, element, failureOf, isApp, request, send } from './hub.js'

const SHARED = 'shared'
const box = byId('devices')
const status = byId('devices-status')

const day = seconds => new Date(seconds * 1000).toLocaleDateString('pt-BR')

function label({ id, name, is_you, is_connected, seen_at, has_notices }) {
  const state = is_connected ? 'conectado agora' : seen_at ? `visto em ${day(seen_at)}` : ''
  const title = id === SHARED ? 'Acesso compartilhado: scripts e aparelhos antigos' : name || 'Aparelho sem nome'
  return element('span', {}, element('strong', {}, title), element('br'),
    element('small', {}, [is_you && 'este aparelho', state, has_notices === false && 'avisos desligados'].filter(Boolean).join(' · ')))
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

async function switchNotices({ id, name, has_notices: isOn }) {
  const warning = `Desligar os avisos em ${name || 'este aparelho'}? Nem os pedidos de permissão vão tocar nele. Os outros aparelhos continuam avisando.`
  if (isOn && !await confirmed(warning, 'Desligar avisos')) return
  status.textContent = await send(`/api/devices/${id}/notices`, { is_on: !isOn }) ?? 'Pronto.'
  show()
}

async function show() {
  try {
    const response = await request('/api/devices')
    if (!response.ok) throw new Error(await failureOf(response))
    const devices = await response.json()
    box.querySelector('ul').replaceChildren(...devices.map(device => element('li', {}, label(device),
      ...(typeof device.has_notices === 'boolean' ? [element('button', { type: 'button', onclick: () => switchNotices(device) }, device.has_notices ? 'Desligar avisos' : 'Ligar avisos')] : []),
      element('button', { type: 'button', onclick: () => revoke(device) }, device.id === SHARED ? 'Trocar' : 'Tirar acesso'))))
  } catch (error) {
    status.textContent = error.message
  }
}

box.ontoggle = () => {
  status.textContent = ''
  if (!box.open) return
  show()
  if (hasChoices) tellApp()
}
byId('app-lock').hidden = appVersion < 2

// Kept by the app, which shows the notifications.
const hasChoices = appVersion >= 7
const inApp = byId('in-app')
const tap = byId('tap')
const tellApp = choices => { location.href = `tama-app://choices?${new URLSearchParams(choices)}` }
byId('app-notices').hidden = !hasChoices
window.choicesFromApp = choices => {
  inApp.value = choices.in_app
  tap.value = choices.tap
}
inApp.onchange = tap.onchange = () => tellApp({ in_app: inApp.value, tap: tap.value })

// Only on a change: the launcher may move an icon that changes.
const petIcon = byId('pet-icon')
petIcon.hidden = appVersion < 9
for (const field of [petIcon.querySelector('input'), document.querySelector('[data-pref=pet]')]) {
  field.addEventListener('change', () => {
    if (petIcon.hidden) return
    const pet = petIcon.querySelector('input').checked ? document.querySelector('[data-pref=pet]').value : 'owl'
    location.href = `tama-app://icon?${new URLSearchParams({ pet })}`
  })
}

const openApp = byId('open-app')
openApp.hidden = isApp || !/Android/.test(navigator.userAgent)
openApp.firstElementChild.onclick = async () => {
  // The app gets access of its own, not this browser's.
  const response = await request('/api/pairings', { method: 'POST' }).catch(() => undefined)
  if (response?.ok) location.href = `tama://${location.host}/${(await response.json()).code}`
  else openApp.firstElementChild.textContent = 'Não consegui falar com o hub. Tocar para tentar de novo'
}
