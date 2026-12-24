import { fillMessage, goBack, openFolder, pastPrompts, promptsOnScreen } from './chat.js'
import { byId, element, failureOf, request } from './hub.js'
import { BUILT_IN, matching, typedCommand } from './slash.js'
import { dictations, forgetDictations } from './voice.js'

const menu = byId('attach-menu')
const picker = byId('picker')
const search = byId('picker-search')
const list = picker.querySelector('ul')
const status = byId('picker-status')
let find

/** Shows what `load` finds for what is typed: `{ title, detail, onPick }`. */
function pick(title, load) {
  menu.close()
  byId('picker-title').textContent = title
  search.value = ''
  list.replaceChildren()
  find = async () => {
    const asked = search.value
    try {
      const found = await load(asked.trim())
      if (asked !== search.value) return
      list.replaceChildren(...found.map(({ title: name, detail, onPick }) => element('li', {},
        element('button', { type: 'button', className: 'entry', onclick: () => { picker.close(); onPick() } },
          element('span', {}, name), ...detail ? [element('small', {}, detail)] : []))))
      status.textContent = found.length ? '' : 'Nada encontrado.'
    } catch (error) {
      status.textContent = error.message
    }
  }
  picker.showModal()
  find()
}
search.oninput = () => find()
byId('picker-close').onclick = () => picker.close()

async function load(path, params) {
  const response = await request(`${path}?${new URLSearchParams(params)}`)
  if (!response.ok) throw new Error(await failureOf(response))
  return response.json()
}

const has = (text, wanted) => text.toLowerCase().includes(wanted.toLowerCase())
const commandsOf = async dir => [...BUILT_IN, ...await load('/api/skills', { dir })]

byId('pick-dictation').onclick = () => pick('Ditados neste aparelho', async wanted => {
  const known = dictations()
  const found = known.filter(({ text }) => has(text, wanted)).map(({ at, text }) => ({
    title: text, detail: new Date(at).toLocaleString('pt-BR'), onPick: () => fillMessage(typed => [typed, text].filter(Boolean).join(' ')),
  }))
  return known.length ? [...found, { title: 'Apagar estes ditados', onPick: forgetDictations }] : []
})

byId('pick-skill').onclick = () => {
  const known = commandsOf(openFolder())
  pick('Skills e comandos', async wanted => (await known)
    .filter(({ name, description }) => has(`${name} ${description}`, wanted))
    .map(({ name, description }) => ({ title: `/${name}`, detail: description, onPick: () => fillMessage(typed => `/${name} ${typed}`) })))
}

const message = byId('message')
const options = byId('commands')
/** The commands of the folder open when the "/" was typed. */
let known
let chosen = 0

function closeCommands() {
  known = undefined
  options.hidden = true
  options.replaceChildren()
  message.removeAttribute('aria-activedescendant')
}

function choose(index) {
  const rows = [...options.children]
  chosen = (index + rows.length) % rows.length
  for (const [at, row] of rows.entries()) row.ariaSelected = at === chosen
  message.setAttribute('aria-activedescendant', rows[chosen].id)
  rows[chosen].scrollIntoView({ block: 'nearest' })
}

function useCommand(name) {
  closeCommands()
  message.value = `/${name} `
  message.dispatchEvent(new Event('input'))
  message.focus()
}

async function offerCommands() {
  const typed = typedCommand(message.value)
  // With a request open the message is the reason for the "no".
  if (typed === undefined || byId('composer').classList.contains('is-denying')) return closeCommands()
  known ??= commandsOf(openFolder()).catch(error => {
    console.warn('commands', error)
    return BUILT_IN
  })
  const asked = known
  const found = matching(await asked, typed)
  if (asked !== known || typed !== typedCommand(message.value)) return
  options.replaceChildren(...found.map(({ name, description }, index) =>
    element('li', { id: `command-${index}`, role: 'option', onclick: () => useCommand(name) }, element('strong', {}, `/${name}`), element('small', {}, description))))
  options.hidden = !found.length
  if (found.length) choose(0)
}

message.addEventListener('input', offerCommands)
message.addEventListener('blur', closeCommands)
message.addEventListener('focus', offerCommands)
// Keeps the focus, and the keyboard of the phone, in the message.
options.onpointerdown = event => event.preventDefault()
message.addEventListener('keydown', event => {
  if (options.hidden || event.isComposing) return
  const act = {
    ArrowDown: () => choose(chosen + 1),
    ArrowUp: () => choose(chosen - 1),
    Enter: () => options.children[chosen].click(),
    Tab: () => options.children[chosen].click(),
    Escape: closeCommands,
  }[event.key]
  if (!act) return
  event.preventDefault()
  event.stopPropagation()
  act()
})

byId('pick-prompt').onclick = () => pick('Mensagens anteriores', async text => (await load('/api/prompts', { dir: openFolder(), text }))
  .map(prompt => ({ title: prompt, onPick: () => fillMessage(typed => [typed, prompt].filter(Boolean).join('\n')) })))

byId('prompt-map').onclick = () => pick('Suas mensagens nesta conversa', async wanted => promptsOnScreen()
  .filter(({ text }) => has(text, wanted))
  .map(({ text, node }) => ({
    title: text,
    onPick: () => {
      node.scrollIntoView({ block: 'start' })
      node.tabIndex = -1
      node.focus({ preventScroll: true })
    },
  })))

byId('open-rewind').onclick = () => pick('Voltar para antes de…', async wanted => pastPrompts()
  .filter(({ text }) => has(text, wanted))
  .map(prompt => ({ title: prompt.text, onPick: () => goBack(prompt) })))

for (const button of menu.querySelectorAll('[data-source]')) {
  button.onclick = () => {
    menu.close()
    byId('show-code').click()
    byId('source').querySelector(`[value=${button.dataset.source}]`).click()
  }
}

byId('to-servers').onclick = () => {
  menu.close()
  location.hash = '#/pc/servers'
}
