import { appVersion, byId, element } from './hub.js'

const dialog = byId('board')
const columns = byId('board-columns')
/** The empty side of a wide screen, with the board while no conversation is open there. */
const side = byId('nothing')

/** Only the app can keep the screen on: in a browser that needs HTTPS. */
const keepAwake = isOn => { if (appVersion >= 8) location.href = `tama-app://awake?${new URLSearchParams({ on: isOn })}` }

/** Fills `box` with the groups that have something: on a phone, empty columns would push the others off the screen. */
function fill(box, groups) {
  const busy = groups().filter(([, items]) => items.length)
  box.replaceChildren(...busy.map(([title, items]) =>
    element('section', { ariaLabel: title }, element('h3', { className: 'nav-section' }, `${title} (${items.length})`), element('div', { className: 'list' }, ...items))))
  return busy.length > 0
}

/** `groups` gives `[title, items]`, one column each. */
export function showBoard(groups) {
  if (dialog.open && !fill(columns, groups)) columns.append(element('p', {}, 'Nenhuma conversa agora.'))
  if (!side.hidden) side.classList.toggle('has-board', fill(byId('side-columns'), groups))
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
