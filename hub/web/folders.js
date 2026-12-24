import { addToDraft } from './chat.js'
import { appVersion, byId, confirmed, copyText, element, failureOf, isApp, request, send } from './hub.js'
import { kindOf } from './file-kind.js'
import { icon } from './graphics.js'
import { openFile } from './viewer.js'

const UNITS = ['B', 'KB', 'MB', 'GB']
const dialog = byId('file-actions')
const status = byId('file-actions-status')
let chosen

/** The letters of its extension in a square, or a drawing. The name next to it says the same. */
export function badge({ name, is_folder: isFolder }) {
  const { letters, kind } = isFolder ? { kind: 'other' } : kindOf(name)
  const node = element('span', { className: `badge is-${kind}` }, letters || icon(isFolder ? 'folder' : 'file'))
  node.setAttribute('aria-hidden', true)
  return node
}

export function sizeText(bytes) {
  const unit = Math.min(UNITS.length - 1, bytes && Math.floor(Math.log2(bytes) / 10))
  return `${(bytes / 1024 ** unit).toLocaleString('pt-BR', { maximumFractionDigits: unit ? 1 : 0 })} ${UNITS[unit]}`
}

/** Android's downloader, or the browser's, takes it from here with a link of its own. */
async function download(path) {
  if (isApp && appVersion < 4) return 'Atualize o app para baixar arquivos.'
  const response = await request('/api/downloads', { method: 'POST', body: JSON.stringify({ path }) }).catch(() => undefined)
  if (!response?.ok) return response ? failureOf(response) : 'Sem conexão com o hub.'
  element('a', { href: (await response.json()).url, download: '' }).click()
  return 'Baixando…'
}

function showActions(entry, path, sessionId, refresh) {
  chosen = { entry, path, sessionId, refresh }
  status.textContent = ''
  byId('file-actions-title').textContent = entry.name
  byId('file-path').textContent = path
  byId('file-download').textContent = entry.is_folder ? 'Baixar como zip' : 'Baixar'
  byId('file-mention').hidden = !sessionId
  byId('file-name').value = entry.name
  dialog.showModal()
}

byId('file-actions-close').onclick = () => dialog.close()
byId('file-download').onclick = async () => { status.textContent = await download(chosen.path) }
byId('file-copy').onclick = () => { status.textContent = copyText(chosen.path) ? 'Caminho copiado.' : 'Não consegui copiar.' }
byId('file-mention').onclick = () => {
  // Claude ends a mention at a space.
  addToDraft(chosen.sessionId, /\s/.test(chosen.path) ? `"${chosen.path}"` : `@${chosen.path}`)
  status.textContent = 'Está na mensagem do Chat.'
}
byId('file-trash').onclick = async () => {
  const { entry, path, refresh } = chosen
  const what = entry.is_folder ? `a pasta ${path} e tudo o que há nela` : path
  if (!await confirmed(`Excluir ${what}? Vai para a lixeira do PC, de onde dá para restaurar.`, 'Excluir')) return
  const failure = await send('/api/files/trash', { path })
  if (failure) {
    status.textContent = failure
    return
  }
  dialog.close()
  refresh()
}
byId('file-rename').onsubmit = async event => {
  event.preventDefault()
  const { path, refresh } = chosen
  const failure = await send('/api/files/rename', { path, name: byId('file-name').value.trim() })
  if (failure) {
    status.textContent = failure
    return
  }
  dialog.close()
  refresh()
}

async function upload(files, folder, say) {
  const failures = []
  for (const [index, file] of files.entries()) {
    say(`Enviando ${index + 1} de ${files.length}: ${file.name}…`)
    const response = await request(`/api/folders/files?${new URLSearchParams({ path: folder, name: file.name })}`, { method: 'POST', body: file }).catch(() => undefined)
    if (!response?.ok) failures.push(`${file.name}: ${response ? await failureOf(response) : 'sem conexão com o hub.'}`)
  }
  return failures.join(' ') || (files.length === 1 ? 'Arquivo enviado.' : `${files.length} arquivos enviados.`)
}

/** Shows the folder `path` in `box`. `open` is called to show another; `say` tells how things went. */
export async function showFolder(box, path, { sessionId, isCurrent, open, say, title }) {
  const response = await request(`/api/folders?${new URLSearchParams({ path })}`)
  if (!response.ok) throw new Error(await failureOf(response))
  const folder = await response.json()
  if (!isCurrent()) return
  const inFolder = name => `${folder.path === '/' ? '' : folder.path}/${name}`
  const refresh = () => open(folder.path)

  const showsHidden = localStorage.getItem('showsHidden') === 'true'
  const hidden = element('input', { type: 'checkbox', checked: showsHidden, onchange: () => {
    localStorage.setItem('showsHidden', hidden.checked)
    refresh()
  } })
  const picker = element('input', { type: 'file', multiple: true, ariaLabel: 'Enviar arquivos para esta pasta', onchange: async () => {
    const files = [...picker.files]
    if (!files.length || !await confirmed(`Enviar ${files.map(file => file.name).join(', ')} para ${folder.path}?`, 'Enviar')) return
    const outcome = await upload(files, folder.path, say)
    if (!isCurrent()) return
    await refresh()
    say(outcome)
  } })

  const entries = folder.entries.filter(({ name }) => showsHidden || !name.startsWith('.'))
  const item = entry => {
    const about = entry.is_folder ? '' : `${sizeText(entry.size)} · ${new Date(entry.modified_at * 1000).toLocaleDateString('pt-BR')}`
    const enter = () => entry.is_folder ? open(inFolder(entry.name)) : openFile(folder.path, inFolder(entry.name), true)
    return element('li', {},
      element('button', { type: 'button', className: 'entry', onclick: enter }, badge(entry), element('strong', {}, entry.name), ...(about ? [element('small', {}, about)] : [])),
      element('button', { type: 'button', className: 'icon-btn touch bare', ariaLabel: `Ações de ${entry.name}`, onclick: () => showActions(entry, inFolder(entry.name), sessionId, refresh) }, icon('more')))
  }
  title(folder.path)
  box.replaceChildren(
    element('div', { className: 'row' },
      element('button', { type: 'button', className: 'icon-btn touch', ariaLabel: 'Pasta acima', title: 'Pasta acima', disabled: !folder.parent, onclick: () => open(folder.parent) }, icon('up')),
      element('label', { className: 'button' }, picker, 'Enviar para cá'),
      element('label', {}, hidden, ' Mostrar ocultos')),
    element('ul', { className: 'entries' }, ...entries.map(item)))
  if (!entries.length) box.append(element('p', {}, 'Nada para mostrar nesta pasta.'))
}
