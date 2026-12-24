// What the user chose about this device's page. Any field with data-pref in the page changes one.
const DEFAULTS = {
  theme: '', textSize: '100%', chatFont: '', terminalFontName: '',
  opening: 'last', first: 'sessions', sort: 'recent', panes: 'tree', details: 'true', clipboard: 'false',
  swipeOne: 'window', swipeTwo: 'pane', doubleTap: 'paste',
  padTopLeft: 'Esc', padTopRight: 'Backspace', padCenter: 'Enter', padBottomLeft: 'Ctrl+C', padBottomRight: 'Tab',
}
const FONT_STORE = 'fonts'
const IMPORTED = 'Importada'
const listeners = []

const keyOf = name => `pref.${name}`
export const pref = name => localStorage.getItem(keyOf(name)) ?? DEFAULTS[name]

/** Calls `changed` now, and whenever one of the choices changes. */
export function onPrefs(changed) {
  listeners.push(changed)
  changed()
}
const tellAll = () => listeners.forEach(changed => changed())

const fields = [...document.querySelectorAll('[data-pref]')]
const isBox = field => field.type === 'checkbox'
function showChoices() {
  for (const field of fields) {
    const value = pref(field.dataset.pref)
    if (isBox(field)) field.checked = value === 'true'
    else field.value = value
  }
}
for (const field of fields) {
  field.addEventListener('change', () => {
    localStorage.setItem(keyOf(field.dataset.pref), isBox(field) ? field.checked : field.value.trim())
    tellAll()
  })
}
showChoices()

/** Forgets the choices of the fields inside `box`. */
export function forgetPrefs(box) {
  for (const field of box.querySelectorAll('[data-pref]')) localStorage.removeItem(keyOf(field.dataset.pref))
  showChoices()
  tellAll()
}

onPrefs(() => {
  const { style, dataset } = document.documentElement
  // Without a choice the styles follow the system.
  if (pref('theme')) dataset.theme = pref('theme')
  else delete dataset.theme
  style.colorScheme = pref('theme')
  style.fontSize = pref('textSize')
  style.setProperty('--chat-font', pref('chatFont') || 'inherit')
  style.setProperty('--terminal-font', `${pref('terminalFontName') || "'JetBrains Mono'"}, 'Terminal symbols', 'Terminal icons', monospace`)
})

/** Fonts are too big for localStorage. */
function fontStore(mode, act) {
  return new Promise((resolve, reject) => {
    const opening = indexedDB.open('tama', 1)
    opening.onupgradeneeded = () => opening.result.createObjectStore(FONT_STORE)
    opening.onerror = () => reject(opening.error)
    opening.onsuccess = () => {
      const work = act(opening.result.transaction(FONT_STORE, mode).objectStore(FONT_STORE))
      work.onsuccess = () => resolve(work.result)
      work.onerror = () => reject(work.error)
    }
  })
}

async function useFont(content) {
  const font = await new FontFace(IMPORTED, content).load()
  for (const old of [...document.fonts].filter(({ family }) => family === IMPORTED)) document.fonts.delete(old)
  document.fonts.add(font)
}

const picker = document.getElementById('import-font')
const status = document.getElementById('look-status')
picker.onchange = async () => {
  const [file] = picker.files
  picker.value = ''
  if (!file) return
  try {
    const content = await file.arrayBuffer()
    await useFont(content)
    await fontStore('readwrite', store => store.put(content, IMPORTED))
    localStorage.setItem(keyOf('terminalFontName'), IMPORTED)
    showChoices()
    tellAll()
    status.textContent = `${file.name} está no terminal. Para usar no chat, escolha "Importada".`
  } catch (error) {
    console.warn('font', error)
    status.textContent = 'Este arquivo não é uma fonte que o navegador leia (TTF, OTF ou WOFF).'
  }
}
fontStore('readonly', store => store.get(IMPORTED)).then(saved => saved && useFont(saved)).catch(error => console.warn('font', error))
