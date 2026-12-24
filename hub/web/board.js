import { appVersion, byId, element } from './hub.js'

const dialog = byId('board')
const columns = byId('board-columns')

/** Only the app can keep the screen on: in a browser that needs HTTPS. */
const keepAwake = isOn => { if (appVersion >= 8) location.href = `tama-app://awake?${new URLSearchParams({ on: isOn })}` }

/** `groups` are `[title, items]`, one column each. */
export function showBoard(groups) {
  if (!dialog.open) return
  // On a phone, empty columns would push the others off the screen.
  const busy = groups().filter(([, items]) => items.length)
  columns.replaceChildren(...busy.map(([title, items]) =>
    element('section', { ariaLabel: title }, element('h3', { className: 'nav-section' }, `${title} (${items.length})`), element('div', { className: 'list' }, ...items))))
  if (!busy.length) columns.append(element('p', {}, 'Nenhuma conversa agora.'))
}

export function followBoard(groups) {
  byId('open-board').onclick = () => {
    dialog.showModal()
    showBoard(groups)
    keepAwake(true)
  }
}
dialog.onclose = () => keepAwake(false)
byId('board-close').onclick = () => dialog.close()
columns.onclick = event => { if (event.target.closest('a')) dialog.close() }
