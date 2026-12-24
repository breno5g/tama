import { appVersion, byId } from './hub.js'

const dialog = byId('paste')
const text = byId('paste-text')
let deliver

function review(content) {
  text.value = content
  dialog.returnValue = ''
  dialog.showModal()
}

dialog.onclose = () => {
  if (dialog.returnValue === 'yes' && text.value) deliver(text.value)
  text.value = ''
}

/** The app answers here: a page without HTTPS cannot read the clipboard by itself. */
window.pasteFromApp = content => {
  if (!deliver) return
  // Several lines may run as several commands: seen first.
  if (!content || content.includes('\n')) review(content)
  else deliver(content)
}

/** Gives the clipboard to `onText`, after the user sees it when it is long or cannot be read directly. */
export function paste(onText) {
  deliver = onText
  if (appVersion >= 3) location.href = 'tama-app:paste'
  else review('')
}
