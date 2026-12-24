import { addToDraft } from './chat.js'
import { parseDiff, quoteLine } from './diff.js'
import { byId, element, failureOf, request, send } from './hub.js'

const OPEN_FILES = 30
const AREAS = [['staged', 'No stage'], ['unstaged', 'Fora do stage'], ['untracked', 'Novos']]
const STATUS = { M: 'modificado', A: 'novo', D: 'excluído', U: 'em conflito', T: 'tipo mudou', '?': 'novo' }

const source = byId('source')
const list = byId('changes')
let current

const seen = () => JSON.parse(localStorage.getItem('seen') ?? '{}')

/** Changes with the text, so that a file you saw comes back when it changes again. */
function fingerprint(text) {
  let hash = 0
  for (const char of text) hash = (hash * 31 + char.codePointAt(0)) | 0
  return hash
}

async function load(path, params) {
  const response = await request(`${path}?${new URLSearchParams({ dir: current.dir, ...params })}`)
  if (!response.ok) throw new Error(await failureOf(response))
  return response.json()
}

function commentForm(line, path, node) {
  const isOpen = node.nextElementSibling?.matches('form')
  list.querySelector('form.comment')?.remove()
  if (isOpen) return
  const text = element('textarea', { rows: 2, required: true, ariaLabel: `Comentário na linha ${line.number}` })
  const form = element('form', { className: 'comment' }, text,
    element('button', {}, 'Pôr na mensagem'))
  const { sessionId } = current
  form.onsubmit = event => {
    event.preventDefault()
    addToDraft(sessionId, quoteLine(path, line, text.value.trim()))
    form.replaceWith(element('p', { className: 'comment', role: 'status' }, `Na mensagem: ${text.value.trim()}`))
    byId('code-status').textContent = 'O comentário está na mensagem do Chat. Envie quando terminar.'
  }
  node.after(form)
  text.focus()
}

function diffLines({ path, lines }) {
  const canComment = Boolean(current.sessionId)
  return element('div', { className: 'lines' }, ...lines.map(line => {
    const number = element('span', { className: 'number' }, `${line.number ?? ''}`)
    if (line.kind === 'hunk') return element('div', { className: 'hunk' }, line.text)
    const node = element(canComment ? 'button' : 'div', { className: line.kind }, number, line.text || ' ')
    if (canComment) node.onclick = () => commentForm(line, path, node)
    return node
  }))
}

function showDiff(body, { text, is_clipped }) {
  const files = parseDiff(text)
  body.replaceChildren(...(files.length ? files.map(diffLines) : [element('p', {}, 'Sem diferença de texto.')]))
  if (is_clipped) body.append(element('p', {}, 'O resto não aparece aqui: a alteração é grande demais.'))
}

function counts({ added, removed }) {
  return added === null ? '' : ` +${added} −${removed}`
}

function changeCard(change) {
  const key = `${current.root}/${change.area}/${change.path}`
  const body = element('div', {}, element('p', {}, 'Carregando…'))
  const check = element('input', { type: 'checkbox' })
  const move = element('button', { type: 'button' }, change.area === 'staged' ? 'Tirar do stage' : 'Pôr no stage')
  const card = element('details', { className: 'file' },
    element('summary', {}, element('strong', {}, change.path), ` ${STATUS[change.status[0]] ?? change.status}${counts(change)}`),
    element('div', { className: 'row' }, element('label', {}, check, ' Visto'), move), body)
  const view = current
  const loadDiff = async () => {
    try {
      const diff = await load('/api/git/diff', { path: change.path, area: change.area })
      if (current !== view) return
      const mark = fingerprint(diff.text)
      showDiff(body, diff)
      check.checked = seen()[key] === mark
      card.open = !check.checked
      check.onchange = () => {
        localStorage.setItem('seen', JSON.stringify({ ...seen(), [key]: check.checked ? mark : undefined }))
        card.open = !check.checked
      }
    } catch (error) {
      body.replaceChildren(element('p', {}, error.message))
    }
  }
  move.onclick = async () => {
    move.disabled = true
    const failure = await send('/api/git/stage', { dir: view.dir, path: change.path, is_staged: change.area !== 'staged' })
    if (current !== view) return
    if (failure) byId('code-status').textContent = failure
    move.disabled = false
    if (!failure) refresh()
  }
  return { card, loadDiff }
}

async function showChanges() {
  const view = current
  const { root, branch, ahead, behind, files } = await load('/api/git/changes')
  if (current !== view) return
  current.root = root
  const sync = [ahead && `${ahead} para enviar`, behind && `${behind} para receber`].filter(Boolean)
  byId('branch').textContent = [branch, ...sync, files.length === 1 ? '1 arquivo' : `${files.length} arquivos`].join(' · ')
  const cards = files.map(change => ({ change, ...changeCard(change) }))
  list.replaceChildren(...AREAS.flatMap(([area, title]) => {
    const inArea = cards.filter(({ change }) => change.area === area)
    return inArea.length ? [element('h2', {}, `${title} (${inArea.length})`), ...inArea.map(({ card }) => card)] : []
  }))
  if (!files.length) list.append(element('p', {}, 'Nada mudou desde o último commit.'))
  cards.slice(0, OPEN_FILES).forEach(({ loadDiff }) => loadDiff())
  cards.slice(OPEN_FILES).forEach(({ card, loadDiff }) => card.addEventListener('toggle', loadDiff, { once: true }))
}

async function showCommit(hash) {
  const view = current
  const diff = await load('/api/git/commit', { hash })
  if (current !== view) return
  const cards = parseDiff(diff.text).map(file => element('details', { className: 'file', open: true },
    element('summary', {}, element('strong', {}, file.path)), diffLines(file)))
  list.replaceChildren(...(cards.length ? cards : [element('p', {}, 'Este commit não muda arquivos.')]))
  if (diff.is_clipped) list.append(element('p', {}, 'O resto não aparece aqui: o commit é grande demais.'))
}

async function showCommits() {
  const view = current
  const commits = await load('/api/git/commits').catch(() => [])
  if (current !== view) return
  const chosen = source.value
  const option = ({ hash, subject, author, at }) => element('option', { value: hash },
    `${new Date(at * 1000).toLocaleDateString()} · ${subject} (${author})`)
  source.replaceChildren(element('option', { value: '' }, 'Alterações sem commit'), ...commits.map(option))
  source.value = commits.some(({ hash }) => hash === chosen) ? chosen : ''
}

async function refresh() {
  const view = current
  byId('refresh').textContent = 'Atualizar'
  byId('code-status').textContent = ''
  try {
    await (source.value ? showCommit(source.value) : showChanges())
  } catch (error) {
    if (current === view) list.replaceChildren(element('p', {}, error.message))
  }
}

source.onchange = refresh
byId('refresh').onclick = () => {
  showCommits()
  refresh()
}

/**
 * Shows the repository in `dir` until another one, or none, is opened.
 * `updatedAt` tells when the session last did something.
 */
export function openCode(dir, sessionId, updatedAt) {
  if (current?.dir === dir && current?.sessionId === sessionId) {
    // Not refreshed by itself: that would drop a comment being written.
    if (dir && updatedAt !== current.updatedAt) byId('refresh').textContent = 'Atualizar (houve atividade)'
    return
  }
  current = dir && { dir, sessionId, updatedAt }
  list.replaceChildren()
  byId('branch').textContent = byId('code-status').textContent = ''
  source.replaceChildren(element('option', { value: '' }, 'Alterações sem commit'))
  if (!current) return
  showCommits()
  refresh()
}
