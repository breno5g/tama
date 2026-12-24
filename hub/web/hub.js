// The token travels in the fragment, which browsers never send to a server.
// The app adds where to go: #<token>/s/<session>, /p/<pane>,
// /t/<tmux session>/<window>, /last, /dictate, /board, or /n/<request, alert or session, in the list>.
const TOKEN_LINK = /^#([0-9a-f]{64})(\/[snp]\/[\w-]+|\/t\/[^/]+(?:\/\d+)?|\/(?:last|dictate|board))?$/
/** 0 in a browser. */
export const appVersion = Number(navigator.userAgent.match(/tama-app(?:\/(\d+))?/)?.[1] ?? 0)
export const isApp = /tama-app/.test(navigator.userAgent)
// The app keeps the token encrypted and hands it over each time, so there it is never stored.
let token = localStorage.token ?? ''

/** Where the app shows a file, by its full path, or a page of a server of the computer. */
export function previewPlace(address) {
  const { port, pathname, search, hash } = new URL(address)
  return `#/preview/${port || 80}${pathname}${search}${hash}`
}

/** Takes the token out of the address: from a QR code, or from the app. Returns whether there was one. */
export function takeToken() {
  const link = location.hash.match(TOKEN_LINK)
  if (!link) return false
  token = link[1]
  if (isApp) localStorage.removeItem('token')
  else {
    localStorage.token = token
    localStorage.removeItem('isDevice')
  }
  history.replaceState(null, '', `${location.pathname}#${link[2] ?? '/'}`)
  return true
}
takeToken()

function browserName() {
  // In this order: Android also says Linux, and iPhone also says Mac.
  const system = ['Android', 'iPhone', 'iPad', 'Windows', 'Mac', 'Linux'].find(name => navigator.userAgent.includes(name))
  return system ? `Navegador (${system})` : 'Navegador'
}

/** Changes a QR code, or the shared token, for a token of this browser's own. */
export async function becomeDevice() {
  if (isApp || !token || localStorage.isDevice) return
  try {
    const response = await request('/api/devices', { method: 'POST', body: JSON.stringify({ name: browserName() }) })
    if (!response.ok) return
    localStorage.token = token = (await response.json()).token
    localStorage.isDevice = 'true'
  } catch (error) {
    // Tried again the next time the page opens.
    console.warn('device', error)
  }
}

const RETRY_MS = 1_000

const REASONS = {
  waiting: 'Há um pedido aberto. Responda a ele antes.',
  dialog: 'O terminal está com um menu ou diálogo aberto. Resolva pela aba Terminal.',
  gone: 'O terminal foi fechado, ou o Claude não está mais em primeiro plano nele.',
  no_terminal: 'Esta sessão não está no tmux. Se o setup é novo, reinicie-a.',
  no_session: 'O hub não encontrou a conversa desta sessão.',
  unconfirmed: 'Não consegui confirmar. Confira na aba Terminal antes de repetir.',
  still_working: 'O Claude ainda não parou. Confira na aba Terminal.',
  no_folder: 'Essa pasta não existe no PC.',
  no_tmux: 'Não consegui abrir o tmux no PC. Veja o log do hub.',
  no_repository: 'Esta pasta não está num repositório git.',
  no_file: 'Não achei esse arquivo no PC.',
  no_image: 'Não achei essa imagem.',
  binary: 'Este tipo de arquivo não abre aqui. Baixe pelo botão ⋯ em Arquivos.',
  no_poppler: 'Falta o poppler no PC, que mostra PDFs. Baixe o arquivo pelo botão ⋯.',
  bad_pdf: 'Não consegui ler este PDF. Ele pode ter senha.',
  no_zip: 'Falta o programa zip no PC.',
  diverged: 'O remoto tem commits que faltam aqui, ou o contrário. Nada mudou. Junte os dois pelo terminal ou peça ao Claude.',
  exists: 'Já existe algo com esse nome.',
  bad_name: 'Esse nome não serve.',
  no_trash: 'Não consegui mandar para a lixeira do PC. Nada foi excluído.',
  not_this_folder: 'Essa pasta contém tudo o que é seu e não pode ser excluída.',
  too_slow: 'Demorou demais e foi interrompido. Confira no PC antes de repetir.',
  no_server: 'Nada responde nessa porta do PC.',
  port_not_allowed: 'Essa porta não pode ser aberta. No PC, "tama-hub preview" mostra e muda quais podem.',
  too_big: 'Esta imagem é grande demais.',
  used_code: 'Este código já foi usado. Rode "tama-hub pair" no PC de novo.',
  bad_link: 'O link precisa começar com http:// ou https://.',
  no_prompt: 'Não achei essa mensagem no menu do /rewind. Nada mudou.',
  no_code: 'Não há mudanças de código guardadas nesse ponto. Volte só a conversa.',
  draft: 'Há um texto no campo do terminal, no PC. Envie ou apague antes.',
  no_output: 'A saída desse comando não está mais no PC.',
  not_running: 'Esse comando já terminou.',
  not_working: 'O turno já tinha terminado.',
}

export const byId = id => document.getElementById(id)
/** How long ago, in few letters. */
export function ago(seconds) {
  const minutes = Math.floor((Date.now() / 1000 - seconds) / 60)
  if (minutes < 1) return 'agora'
  if (minutes < 60) return `${minutes} min`
  return minutes < 24 * 60 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / 60 / 24)} d`
}
export const projectName = cwd => cwd.split('/').filter(Boolean).pop() ?? cwd

// Everything shown comes from Claude's output: text only, never HTML.
export function element(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props)
  node.append(...children)
  return node
}

export function request(path, options = {}) {
  const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }
  return fetch(path, { ...options, headers })
}

/** Returns whether it was copied. The modern way needs HTTPS. */
export function copyText(text) {
  const field = element('textarea', { value: text, readOnly: true })
  // Behind an open dialog nothing can be selected.
  const place = document.querySelector('dialog[open]') ?? document.body
  const focused = document.activeElement
  place.append(field)
  field.select()
  const isCopied = document.execCommand('copy')
  field.remove()
  focused?.focus()
  return isCopied
}

/** Asks before something that cannot be undone. */
export async function confirmed(question, action) {
  const dialog = byId('confirm')
  byId('confirm-question').textContent = question
  byId('confirm-action').textContent = action
  dialog.returnValue = ''
  dialog.showModal()
  await new Promise(resolve => dialog.addEventListener('close', resolve, { once: true }))
  return dialog.returnValue === 'yes'
}

/** Returns undefined when it worked, or what went wrong. */
export async function send(path, body = {}) {
  try {
    const response = await request(path, { method: 'POST', body: JSON.stringify(body) })
    if (response.ok) return undefined
    return await failureOf(response)
  } catch {
    return 'Sem conexão com o hub. Não sei se chegou; confira antes de repetir.'
  }
}

export async function failureOf(response) {
  const { error } = await response.json().catch(() => ({}))
  return REASONS[error] ?? `O hub recusou (${response.status}${error ? `: ${error}` : ''}).`
}

// The hub sends a keep-alive every 15s; longer silence means a dead socket.
const SILENCE_LIMIT_MS = 40_000

/** Calls `onMessage` for each message until the connection ends. Returns the response, if there was one. */
export async function stream(path, onMessage, signal) {
  const abort = new AbortController()
  const stop = () => abort.abort()
  signal?.addEventListener('abort', stop)
  let lastByteAt = Date.now()
  const watchdog = setInterval(() => {
    if (Date.now() - lastByteAt > SILENCE_LIMIT_MS) stop()
  }, 5_000)
  let response
  try {
    response = await request(path, { signal: abort.signal })
    if (!response.ok) return response
    const reader = response.body.pipeThrough(new TextDecoderStream()).getReader()
    let buffer = ''
    for (;;) {
      const { done, value } = await reader.read()
      if (done) return response
      lastByteAt = Date.now()
      const messages = (buffer + value).split('\n\n')
      buffer = messages.pop()
      messages.filter(message => message.startsWith('data: ')).forEach(message => onMessage(JSON.parse(message.slice('data: '.length))))
    }
  } catch (error) {
    if (error.name !== 'AbortError') console.warn(path, error)
    return response
  } finally {
    signal?.removeEventListener('abort', stop)
    clearInterval(watchdog)
  }
}

const REFUSED_RETRY_MS = 15_000

/**
 * Keeps a stream open while the page is visible, until the returned function is
 * called. `path` is asked again for each connection, so it can say where to
 * continue from.
 */
export function follow(path, onMessage, onRefused) {
  let connection
  let isActive = true
  let wait = RETRY_MS
  const retry = () => new Promise(resolve => setTimeout(resolve, wait))
  const shown = () => new Promise(resolve => document.addEventListener('visibilitychange', resolve, { once: true }))
  const pause = () => { if (document.hidden) connection?.abort() }
  document.addEventListener('visibilitychange', pause)
  const run = async () => {
    while (isActive) {
      if (document.hidden) {
        await shown()
        continue
      }
      connection = new AbortController()
      const response = await stream(path(), message => { if (isActive) onMessage(message) }, connection.signal)
      if (!isActive) return
      const isRefused = response && !response.ok
      // What was closed on the computer rarely comes back: asking every second would only use the battery.
      wait = isRefused ? Math.min(wait * 2, REFUSED_RETRY_MS) : RETRY_MS
      if (isRefused) onRefused(await failureOf(response))
      if (!document.hidden) await retry()
    }
  }
  run()
  return () => {
    isActive = false
    connection?.abort()
    document.removeEventListener('visibilitychange', pause)
  }
}
