// Added by tama to the pages it previews: lets the user point at an element.
(() => {
  if (window.parent === window) return
  const MAX_TEXT = 200
  let box

  function selectorOf(element) {
    const parts = []
    for (let node = element; node?.nodeType === 1 && parts.length < 6; node = node.parentElement) {
      if (node.id) {
        parts.unshift(`#${CSS.escape(node.id)}`)
        break
      }
      const name = node.localName
      const same = [...node.parentElement?.children ?? []].filter(each => each.localName === name)
      parts.unshift(same.length > 1 ? `${name}:nth-of-type(${same.indexOf(node) + 1})` : name)
    }
    return parts.join(' > ')
  }

  const at = event => document.elementsFromPoint(event.clientX, event.clientY).find(element => element !== box)

  function point(event) {
    const area = at(event)?.getBoundingClientRect()
    if (area) Object.assign(box.style, { left: `${area.left}px`, top: `${area.top}px`, width: `${area.width}px`, height: `${area.height}px` })
  }

  function pick(event) {
    event.preventDefault()
    event.stopImmediatePropagation()
    const element = at(event)
    stop()
    if (!element) return
    const text = (element.innerText ?? '').replace(/\s+/g, ' ').trim().slice(0, MAX_TEXT)
    window.parent.postMessage({ tama: 'picked', selector: selectorOf(element), text, path: location.pathname + location.search }, '*')
  }

  function hold(event) {
    event.preventDefault()
    event.stopImmediatePropagation()
  }

  const HELD = ['pointerdown', 'pointerup', 'mousedown', 'mouseup']
  function start() {
    stop()
    box = document.createElement('div')
    box.style.cssText = 'position:fixed;z-index:2147483647;pointer-events:none;outline:3px solid #f80;background:#f803;width:0;height:0'
    document.documentElement.append(box)
    addEventListener('pointerdown', point, true)
    addEventListener('pointermove', point, true)
    HELD.forEach(kind => addEventListener(kind, hold, true))
    addEventListener('click', pick, true)
  }

  function stop() {
    box?.remove()
    box = undefined
    removeEventListener('pointerdown', point, true)
    removeEventListener('pointermove', point, true)
    HELD.forEach(kind => removeEventListener(kind, hold, true))
    removeEventListener('click', pick, true)
  }

  addEventListener('message', event => {
    if (event.source !== window.parent) return
    if (event.data?.tama === 'pick') start()
    if (event.data?.tama === 'cancel') stop()
  })
})()
