// The token travels in the fragment, which browsers never send to a server.
const TOKEN = /^#[0-9a-f]{64}$/
if (TOKEN.test(location.hash)) {
  localStorage.token = location.hash.slice(1)
  history.replaceState(null, '', location.pathname)
}

const REASONS = {
  waiting: 'Há um pedido aberto. Responda a ele antes.',
  dialog: 'O terminal está com um menu ou diálogo aberto. Resolva pela aba Terminal.',
  gone: 'O Claude não está mais em primeiro plano nesse painel do tmux.',
  no_terminal: 'Esta sessão não está no tmux. Se o setup é novo, reinicie-a.',
  no_session: 'O hub não encontrou a conversa desta sessão.',
  unconfirmed: 'Não consegui confirmar. Confira na aba Terminal antes de repetir.',
  still_working: 'O Claude ainda não parou. Confira na aba Terminal.',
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

/** Runs `check` again some time after it ends, while `isActive` and the page is visible. */
export function poll(check, everyMs, isActive) {
  async function tick() {
    if (!isActive()) return
    if (!document.hidden) await check().catch(() => {})
    setTimeout(tick, everyMs)
  }
  tick()
}
