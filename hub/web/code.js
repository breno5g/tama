import { showBranches } from './branches.js'
import { addToDraft } from './chat.js'
import { parseDiff, quoteLine } from './diff.js'
import { badge, showFolder, sizeText } from './folders.js'
import { icon } from './graphics.js'
import { ago, byId, confirmed, element, failureOf, projectName, request, send } from './hub.js'
import { highlightDiff } from './highlight.js'
import { colouredLine } from './markdown.js'
import { openOldFile } from './viewer.js'

const OPEN_FILES = 30
/** As many as the hub sends at a time. */
const COMMITS_PAGE = 50
const AREAS = [['staged', 'No stage'], ['unstaged', 'Fora do stage'], ['untracked', 'Novos']]
const STATUS = { M: 'modificado', A: 'novo', D: 'excluído', U: 'em conflito', T: 'tipo mudou', '?': 'novo' }

/** A hunk starts anew: what comes before it is not on screen. */
const SIGN = { added: '+', removed: '-', same: ' ', hunk: '@' }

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
  const coloured = highlightDiff(lines.map(({ kind, text }) => ({ sign: SIGN[kind], text })), path)
  return element('div', { className: 'lines' }, ...lines.map((line, index) => {
    const number = element('span', { className: 'number' }, `${line.number ?? ''}`)
    if (line.kind === 'hunk') return element('div', { className: 'hunk' }, line.text)
    const node = element(canComment ? 'button' : 'div', { className: line.kind }, number, ...(line.text ? colouredLine(coloured[index]) : [' ']))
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
  return added === null ? [] : [element('span', { className: 'delta' }, element('b', {}, `+${added}`), ' ', element('s', {}, `−${removed}`))]
}

/** The end of a path is what tells files apart. */
function fileName(path) {
  const cut = path.lastIndexOf('/') + 1
  return element('span', { className: 'file-name' }, element('strong', {}, path.slice(cut)), ...(cut ? [element('small', {}, path.slice(0, cut - 1))] : []))
}

function changeCard(change) {
  const key = `${current.root}/${change.area}/${change.path}`
  const body = element('div', {}, element('p', {}, 'Carregando…'))
  const check = element('input', { type: 'checkbox', ariaLabel: 'Visto' })
  const moveName = change.area === 'staged' ? 'Tirar do stage' : 'Pôr no stage'
  const move = element('button', { type: 'button', className: 'icon-btn touch bare', ariaLabel: moveName, title: moveName }, icon(change.area === 'staged' ? 'minus' : 'plus'))
  // How many lines changed already says that it was modified.
  const kind = change.status[0] === 'M' ? [] : [element('small', {}, STATUS[change.status[0]] ?? change.status)]
  const card = element('details', { className: 'file' },
    element('summary', {}, fileName(change.path), ...kind, ...counts(change), element('label', { className: 'seen', title: 'Visto' }, check, element('span', {}, 'Visto')), move), body)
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
  current.branch = branch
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
    element('summary', {}, fileName(file.path)),
    element('button', { type: 'button', onclick: () => openOldFile(view.dir, hash, file.path) }, 'Abrir inteiro'), diffLines(file)))
  list.replaceChildren(element('button', { type: 'button', onclick: () => open('tree', { hash, path: '' }) }, 'Todos os arquivos neste commit'), ...(cards.length ? cards : [element('p', {}, 'Este commit não muda arquivos.')]))
  if (diff.is_clipped) list.append(element('p', {}, 'O resto não aparece aqui: o commit é grande demais.'))
}

/** The repository as it was in a commit. */
async function showTree({ hash, path }) {
  const view = current
  const entries = await load('/api/git/tree', { hash, path })
  if (current !== view) return
  const inside = name => path ? `${path}/${name}` : name
  const above = path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : ''
  list.replaceChildren(
    element('p', { className: 'path' }, `${hash.slice(0, 8)} · ${path ? path.slice(path.lastIndexOf('/') + 1) : 'raiz'}`),
    element('button', { type: 'button', onclick: () => path ? open('tree', { hash, path: above }) : open('commit', hash) }, path ? '↑ Pasta acima' : '‹ O que o commit mudou'),
    element('ul', { className: 'entries' }, ...entries.map(({ name, is_folder: isFolder, size }) => element('li', {},
      element('button', { type: 'button', className: 'entry', onclick: () => isFolder ? open('tree', { hash, path: inside(name) }) : openOldFile(view.dir, hash, inside(name)) },
        badge({ name, is_folder: isFolder }), element('strong', {}, name), ...(isFolder ? [] : [element('small', {}, sizeText(size))]))))))
}

function commitItem({ hash, subject, author, at }) {
  return element('li', {}, element('button', { type: 'button', className: 'entry', onclick: () => open('commit', hash) },
    element('strong', {}, subject), element('small', {}, `${ago(at)} · ${author} · ${hash.slice(0, 8)}`)))
}

async function showCommits() {
  const view = current
  const field = element('input', { type: 'search', placeholder: 'Buscar nas mensagens', ariaLabel: 'Buscar commits', autocapitalize: 'off' })
  const search = element('form', { className: 'row' }, field, element('button', {}, 'Buscar'))
  const items = element('ul', { className: 'entries' })
  const more = element('button', { type: 'button' }, 'Mais antigos')
  let text = ''
  const add = async () => {
    more.disabled = true
    const asked = text
    const commits = await load('/api/git/commits', { text, skip: items.children.length })
    if (current !== view || asked !== text) return
    items.append(...commits.map(commitItem))
    more.disabled = false
    more.hidden = commits.length < COMMITS_PAGE
    say(items.children.length ? '' : 'Nenhum commit com esse texto.')
  }
  const orSay = action => action.catch(error => { if (current === view) say(error.message) })
  search.onsubmit = event => {
    event.preventDefault()
    text = field.value.trim()
    items.replaceChildren()
    orSay(add())
  }
  more.onclick = () => orSay(add())
  await add()
  if (current === view) list.replaceChildren(search, items, more)
}

/** Whether the session did something since this was read. */
function setNews(isNew) {
  const refresh = byId('refresh')
  refresh.classList.toggle('has-news', isNew)
  refresh.ariaLabel = refresh.title = isNew ? 'Atualizar: houve atividade' : 'Atualizar'
}

const say = text => { byId('code-status').textContent = text }

const VIEWS = {
  changes: showChanges,
  files: () => {
    const view = current
    return showFolder(list, view.at ?? view.dir, { sessionId: view.sessionId, isCurrent: () => current === view, open: path => open('files', path), say, title: path => {
      byId('branch').textContent = projectName(path)
      byId('branch').title = path
    } })
  },
  commits: showCommits,
  commit: () => showCommit(current.at),
  tree: () => showTree(current.at),
  branches: async () => {
    const view = current
    const branch = await showBranches(list, view.dir, { load, isCurrent: () => current === view, say })
    if (current === view && branch) current.branch = byId('branch').textContent = branch
  },
}

/** `at` is the folder, the commit or the folder of a commit to show. Each opening is a new `current`, so late answers to the last one are dropped. */
async function open(name, at) {
  const view = current = { ...current, name, at }
  const isOld = name === 'commit' || name === 'tree'
  const chosen = isOld ? 'commits' : name
  for (const button of source.children) button.setAttribute('aria-pressed', button.value === chosen)
  setNews(false)
  byId('sync').hidden = name !== 'branches'
  byId('branch').title = ''
  if (name !== 'changes' && name !== 'branches') byId('branch').textContent = current.branch ?? ''
  byId('to-commits').hidden = !isOld
  say('')
  try {
    await VIEWS[name]()
  } catch (error) {
    if (current !== view) return
    byId('sync').hidden = true
    list.replaceChildren(element('p', {}, error.message))
  }
}
const refresh = () => open(current.name, current.at)

source.onclick = event => {
  const chosen = event.target.closest('button')?.value
  if (chosen) open(chosen)
}
byId('to-commits').onclick = () => open('commits')
byId('refresh').onclick = refresh

const SYNC = { fetch: ['Buscando…', 'Remoto conferido.'], pull: ['Recebendo…', 'Recebido.'], push: ['Enviando…', 'Enviado.'] }
byId('sync').onclick = async event => {
  const action = event.target.value
  if (!SYNC[action]) return
  const view = current
  const question = `Enviar os commits de ${view.branch ?? 'esta branch'} para o remoto (git push)?`
  if (action === 'push' && !await confirmed(question, 'Enviar')) return
  const [doing, done] = SYNC[action]
  const buttons = byId('sync').querySelectorAll('button')
  buttons.forEach(button => { button.disabled = true })
  say(doing)
  const failure = await send('/api/git/sync', { dir: view.dir, action })
  buttons.forEach(button => { button.disabled = false })
  // Another folder may be open by now.
  if (current?.dir !== view.dir) return
  if (!failure) await refresh()
  say(failure ?? done)
}

/**
 * Shows the folder `dir` and its repository until another one, or none, is opened.
 * `updatedAt` tells when the session last did something.
 */
export function openCode(dir, sessionId, updatedAt) {
  if (current?.dir === dir && current?.sessionId === sessionId) {
    // Not refreshed by itself: that would drop a comment being written.
    if (dir && updatedAt !== current.updatedAt) setNews(true)
    return
  }
  current = dir && { dir, sessionId, updatedAt }
  list.replaceChildren()
  byId('branch').textContent = ''
  say('')
  if (current) open('changes')
}
