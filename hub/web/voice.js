import { appVersion, byId, confirmed, element } from './hub.js'

// The voice is the phone's: only the app reaches it, since the page has no HTTPS.
const hasVoice = appVersion >= 6
const message = byId('message')
const status = byId('composer-status')
const mic = byId('dictate')
const language = byId('voice-language')
language.value = localStorage.voiceLanguage ?? 'pt-BR'
language.onchange = () => { localStorage.voiceLanguage = language.value }
const online = byId('voice-online')
online.checked = localStorage.isVoiceOnline === 'true'
online.onchange = () => { localStorage.isVoiceOnline = online.checked }
mic.hidden = language.parentElement.hidden = online.parentElement.hidden = !hasVoice

/** While dictating: the message before what is being said now. */
let before
/** The button of the answer being read aloud. */
let reading

const tellApp = (action, params = {}) => { location.href = `tama-app://${action}?${new URLSearchParams(params)}` }

const FAILURES = {
  no_service: 'Este aparelho não tem reconhecimento de voz.',
  no_permission: 'Sem acesso ao microfone. Libere nas configurações do app no Android.',
  network: 'O serviço de voz ficou sem internet.',
  no_voice: 'Este aparelho não tem uma voz instalada para este idioma.',
}

function write(text) {
  message.value = [before.trimEnd(), text].filter(Boolean).join(before.endsWith('\n') ? '\n' : ' ')
  message.dispatchEvent(new Event('input'))
}

function start() {
  stopReading()
  before = message.value
  mic.setAttribute('aria-pressed', true)
  status.textContent = 'Ouvindo…'
  tellApp('dictate', { language: language.value, online: localStorage.isVoiceOnline === 'true' })
}

function finish(text = '') {
  before = undefined
  mic.setAttribute('aria-pressed', false)
  status.textContent = text
}

/** Forgets what is still being said: the message was sent, or another one is on screen. */
export function cancelDictation() {
  if (before === undefined) return
  finish()
  tellApp('dictate-cancel')
}

async function offerOnline() {
  finish()
  const question = 'O Android não tem o ditado offline neste idioma. Usar o serviço de voz online do aparelho? Ele pode mandar o áudio para o Google ou para o fabricante. Para continuar offline, baixe o idioma nas configurações de voz do Android.'
  if (!await confirmed(question, 'Usar online')) return
  localStorage.isVoiceOnline = online.checked = true
  start()
}

function stopReading() {
  if (!reading) return
  tellApp('hush')
  endReading()
}

function endReading() {
  if (reading) reading.textContent = 'Ouvir'
  reading = undefined
}

/** The app tells here what it hears, and when it ends. */
window.voiceFromApp = ({ kind, text }) => {
  if (kind === 'spoken') return endReading()
  if (kind === 'no_voice') {
    endReading()
    status.textContent = FAILURES[kind]
    return
  }
  if (before === undefined) return
  if (kind === 'partial') return write(text)
  if (kind === 'final') {
    write(text)
    before = message.value
    return
  }
  if (kind === 'end') return finish(message.value ? 'Confira antes de enviar.' : '')
  if (kind === 'no_offline') return offerOnline()
  finish(FAILURES[kind] ?? `O ditado falhou (${text}).`)
}

mic.onclick = () => {
  if (before === undefined) return start()
  status.textContent = 'Terminando…'
  tellApp('dictate-stop')
}

/** What is worth hearing: no code and no tables. */
function spokenText(answer) {
  const copy = answer.cloneNode(true)
  copy.querySelectorAll('pre, table, button').forEach(node => node.remove())
  copy.querySelectorAll('p, li, h1, h2, h3, h4, h5, h6').forEach(node => node.append('\n'))
  return copy.textContent.replace(/[ \t]+/g, ' ').replace(/\s*\n\s*/g, '\n').trim()
}

/** A button that reads the answer aloud, where the phone can. */
export function listenButton(answer) {
  if (!hasVoice || !spokenText(answer)) return []
  const button = element('button', { type: 'button', className: 'listen' }, 'Ouvir')
  button.onclick = () => {
    if (reading === button) return stopReading()
    cancelDictation()
    endReading()
    reading = button
    button.textContent = 'Parar de ler'
    tellApp('speak', { language: language.value, text: spokenText(answer) })
  }
  return [button]
}
