/** The dialogs in the order they opened: the last one is on top. */
let opened = []
document.addEventListener('beforetoggle', ({ target, newState }) => {
  if (target.localName !== 'dialog') return
  opened = opened.filter(dialog => dialog !== target)
  if (newState === 'open') opened.push(target)
}, true)

/** Nothing closes the list of a select by name, but only one popover stays open at a time. */
function closeList() {
  const other = document.createElement('div')
  other.popover = 'auto'
  document.body.append(other)
  other.showPopover()
  other.remove()
}

/**
 * The back gesture of the phone, which the app hands over: closes what is on top, or goes up one level.
 * False on the list, where it leaves the app. History cannot tell: after opening straight on a
 * conversation it is empty, and dialogs are not in it.
 */
export function stepBack(canGoBack) {
  const top = opened.at(-1)
  if (document.querySelector('select:open')) closeList()
  // A page being previewed may have gone further inside its frame.
  else if (top?.id === 'preview' && canGoBack) history.back()
  else if (top) top.requestClose()
  else if (/^#?\/?$/.test(location.hash)) return false
  else location.replace(document.getElementById('back').getAttribute('href'))
  return true
}
globalThis.stepBack = stepBack
