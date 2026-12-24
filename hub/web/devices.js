import { appVersion, byId, confirmed, copyText, element, failureOf, isApp, request, send } from './hub.js'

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

const pairing = byId('pairing')
const code = byId('pairing-code')
const pairingStatus = byId('pairing-status')
const copyLink = byId('pairing-copy')
const CODE_TTL_MS = 10 * 60 * 1000
const LOOK_EVERY_MS = 2_000
let link
/** Which code is on screen: what an older one was waiting for no longer matters. */
let current = 0

function endCode(message) {
  link = undefined
  copyLink.disabled = true
  code.classList.add('stale')
  pairingStatus.textContent = message
}

async function idsWithAccess() {
  const response = await request('/api/devices')
  if (!response.ok) throw new Error(await failureOf(response))
  return new Map((await response.json()).map(({ id, name }) => [id, name]))
}

async function newCode() {
  const mine = ++current
  const isMine = () => pairing.open && mine === current
  endCode('Gerando o código…')
  try {
    const before = await idsWithAccess()
    const response = await request('/api/pairings', { method: 'POST' })
    if (!response.ok) throw new Error(await failureOf(response))
    const answer = await response.json()
    if (!isMine()) return
    if (!answer.link) return endCode('O Tailscale do PC não tem endereço. Veja em Computador › Conexão.')
    link = answer.link
    code.src = `data:image/svg+xml,${encodeURIComponent(answer.qr)}`
    code.classList.remove('stale')
    copyLink.disabled = false
    pairingStatus.textContent = 'Vale uma vez, por 10 minutos. Quem o ler pode usar este PC.'
    const endsAt = Date.now() + CODE_TTL_MS
    while (isMine()) {
      await new Promise(resolve => setTimeout(resolve, LOOK_EVERY_MS))
      if (!isMine()) return
      if (Date.now() > endsAt) return endCode('Este código venceu. Gere outro.')
      // Without connection for a moment: looks again.
      const now = await idsWithAccess().catch(() => before)
      const added = [...now].find(([id]) => !before.has(id))
      if (added && isMine()) return endCode(`${added[1] || 'O aparelho'} entrou.`)
    }
  } catch (error) {
    if (isMine()) endCode(error instanceof TypeError ? 'Sem conexão com o hub. Gere outro para tentar de novo.' : error.message)
  }
}

byId('add-device').onclick = () => {
  code.removeAttribute('src')
  pairing.showModal()
  newCode()
}
byId('pairing-again').onclick = newCode
byId('pairing-close').onclick = () => pairing.close()
pairing.onclose = () => { show() }
copyLink.onclick = () => {
  pairingStatus.textContent = copyText(link) ? 'Link copiado. No app, toque em Colar link. Vale uma vez, por 10 minutos.' : 'Não consegui copiar o link.'
}
