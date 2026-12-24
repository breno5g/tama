// The token travels in the fragment, which browsers never send to a server.
// The app adds where to go: #<token>/s/<session>.
export const TOKEN_LINK = /^#([0-9a-f]{64})(\/s\/[\w-]+)?$/
const link = location.hash.match(TOKEN_LINK)
if (link) {
  localStorage.token = link[1]
  history.replaceState(null, '', `${location.pathname}#${link[2] ?? '/'}`)
}
export const appLink = `tama://${location.host}/${localStorage.token}`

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
  binary: 'Este arquivo não é texto nem imagem.',
  too_big: 'Esta imagem é grande demais.',
  not_working: 'O turno já tinha terminado.',
}

export const byId = id => document.getElementById(id)
export const projectName = cwd => cwd.split('/').filter(Boolean).pop() ?? cwd

// Everything shown comes from Claude's output: text only, never HTML.
export function element(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props)
  node.append(...children)
  return node
}

export function request(path, options = {}) {
  const headers = { Authorization: `Bearer ${localStorage.token ?? ''}`, 'Content-Type': 'application/json' }
  return fetch(path, { ...options, headers })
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

/**
 * Keeps a stream open while the page is visible, until the returned function is
 * called. `path` is asked again for each connection, so it can say where to
 * continue from.
 */
export function follow(path, onMessage, onRefused) {
  let connection
  let isActive = true
  const retry = () => new Promise(resolve => setTimeout(resolve, RETRY_MS))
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
      if (response && !response.ok) onRefused(await failureOf(response))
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
