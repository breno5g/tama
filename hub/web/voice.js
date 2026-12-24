import { icon } from './graphics.js'
import { appVersion, byId, confirmed, element } from './hub.js'
import { fixWords, parseWords } from './words.js'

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
mic.hidden = byId('voice-settings').hidden = !hasVoice
const sends = byId('voice-send')
sends.checked = localStorage.isVoiceSent === 'true'
sends.onchange = () => { localStorage.isVoiceSent = sends.checked }
const words = byId('voice-words')
words.value = localStorage.voiceWords ?? ''
words.onchange = () => { localStorage.voiceWords = words.value }
const corrected = text => fixWords(text, parseWords(words.value))

const KEPT = 30
const RETRY_MS = 1_000
/** What was dictated on this device, latest first: `{ at, text }`. */
export const dictations = () => JSON.parse(localStorage.dictations ?? '[]')
export const forgetDictations = () => localStorage.removeItem('dictations')
/** What was said since the button was pressed. */
let said = []
let isRetried = false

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
  message.value = [before.trimEnd(), corrected(text)].filter(Boolean).join(before.endsWith('\n') ? '\n' : ' ')
  message.dispatchEvent(new Event('input'))
}

function start() {
  stopReading()
  before = message.value
  isRetried = false
  mic.setAttribute('aria-pressed', true)
  listen()
}

function listen() {
  status.textContent = 'Ouvindo…'
  tellApp('dictate', { language: language.value, online: localStorage.isVoiceOnline === 'true' })
}

/** Returns whether something was heard. */
function finish(text = '') {
  const heard = said.join(' ')
  if (heard) localStorage.dictations = JSON.stringify([{ at: Date.now(), text: heard }, ...dictations()].slice(0, KEPT))
  said = []
  before = undefined
  mic.setAttribute('aria-pressed', false)
  status.textContent = text
  return Boolean(heard)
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
  if (reading) showReading(reading, false)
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
    said.push(corrected(text))
    before = message.value
    return
  }
  if (kind === 'end') {
    if (finish(message.value ? 'Confira antes de enviar.' : '') && sends.checked) byId('composer').requestSubmit()
    return
  }
  if ((kind === 'error' || kind === 'network') && !isRetried) {
    isRetried = true
    status.textContent = 'O ditado falhou. Tentando de novo…'
    setTimeout(() => { if (before !== undefined) listen() }, RETRY_MS)
    return
  }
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
function showReading(button, isOn) {
  button.replaceChildren(icon(isOn ? 'stop' : 'listen'))
  button.ariaLabel = button.title = isOn ? 'Parar de ler' : 'Ouvir'
}

export function listenButton(answer) {
  if (!hasVoice || !spokenText(answer)) return []
  const button = element('button', { type: 'button', className: 'listen icon-btn touch bare' })
  showReading(button, false)
  button.onclick = () => {
    if (reading === button) return stopReading()
    cancelDictation()
    endReading()
    reading = button
    showReading(button, true)
    tellApp('speak', { language: language.value, text: spokenText(answer) })
  }
  return [button]
}
