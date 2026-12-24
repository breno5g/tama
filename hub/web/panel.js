import { byId, element, send } from './hub.js'
import { paneAt } from './panes.js'

const dialog = byId('panel')
const status = byId('panel-status')
let path
let press

/** Through the hub, so tmux's own prefix and key bindings do not matter. */
const TMUX = [
  ['Janela nova', 'new_window'], ['Dividir embaixo', 'split'], ['Dividir ao lado', 'split_beside'], ['Zoom no painel', 'zoom'], ['Painel em janela própria', 'break'],
]
const CLAUDE = [
  ['Iniciar o Claude aqui', { text: 'claude', enter: true }], ['Continuar a última conversa', { text: 'claude --continue', enter: true }],
  ['Trocar o modo (Shift+Tab)', { key: 'BTab' }], ['Ver tudo (Ctrl+O)', { key: 'C-o' }], ['Mandar para o fundo (Ctrl+B)', { key: 'C-b' }],
  ['Parar (Esc)', { key: 'Escape' }], ['Tarefas (Ctrl+T)', { key: 'C-t' }], ['/compact', { text: '/compact', enter: true }], ['/clear', { text: '/clear', enter: true }],
  ['/model', { text: '/model', enter: true }], ['/resume', { text: '/resume', enter: true }], ['/context', { text: '/context', enter: true }],
]

async function arrange(change) {
  const pane = paneAt(path)
  status.textContent = pane ? await send(`/api/panes/${pane.id}/arrange`, { change }) ?? 'Feito.' : 'Não achei este painel no tmux.'
}

function type({ key, text, enter }) {
  if (key) press({ key })
  if (text) press({ text })
  if (enter) press({ key: 'Enter' })
  dialog.close()
}

function show(tab) {
  const parts = tab === 'tmux' ? TMUX.map(([label, change]) => [label, () => arrange(change)]) : CLAUDE.map(([label, keys]) => [label, () => type(keys)])
  status.textContent = ''
  dialog.querySelector('.choices').replaceChildren(...parts.map(([label, onclick]) => element('button', { type: 'button', onclick }, label)))
}
for (const tab of dialog.querySelectorAll('[name=panel-tab]')) tab.onchange = () => show(tab.value)
byId('panel-close').onclick = () => dialog.close()

export function openPanel(where, pressIn) {
  ;[path, press] = [where, pressIn]
  show(dialog.querySelector('[name=panel-tab]:checked').value)
  dialog.showModal()
}
