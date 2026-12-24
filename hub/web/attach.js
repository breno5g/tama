import { annotate } from './annotate.js'
import { appVersion, byId, element, failureOf, request } from './hub.js'

/** Files already on the computer, by session: `{ name, path, image }`, where `image` can still be drawn on. */
const attachments = new Map()
const status = byId('composer-status')
const menu = byId('attach-menu')
let current

export const attachmentsOf = id => attachments.get(id) ?? []

export function dropAttachments(id, files) {
  attachments.set(id, attachmentsOf(id).filter(file => !files.includes(file)))
  if (id === current) showAttachments(id)
}

/** Shows those of the open session, which gets the next ones. */
export function showAttachments(id) {
  current = id
  byId('attachments').replaceChildren(...attachmentsOf(id).map(file => element('li', {}, element('span', {}, file.name),
    ...file.image ? [element('button', { type: 'button', ariaLabel: `Marcar ${file.name}`, onclick: () => mark(id, file) }, 'Marcar')] : [],
    element('button', { type: 'button', ariaLabel: `Tirar ${file.name}`, onclick: () => dropAttachments(id, [file]) }, '✕'))))
}

/** Sends the file and returns the attachment, or nothing after saying why. */
async function upload(id, file) {
  const tell = text => { if (current === id) status.textContent = text }
  tell(`Mandando ${file.name}…`)
  let failure = 'Sem conexão com o hub.'
  try {
    const response = await request(`/api/uploads?${new URLSearchParams({ name: file.name })}`, { method: 'POST', body: file })
    if (response.ok) {
      const { path } = await response.json()
      tell('')
      return { name: file.name, path, image: file.type.startsWith('image/') && file.type !== 'image/svg+xml' ? file : undefined }
    }
    failure = response.status === 413 ? 'O limite é 30 MB.' : await failureOf(response)
  } catch (error) {
    console.warn('upload', error)
  }
  tell(`${file.name} não foi: ${failure}`)
}

async function attach(id, files) {
  for (const file of files) {
    const attachment = await upload(id, file)
    if (!attachment) return
    attachments.set(id, [...attachmentsOf(id), attachment])
    if (id === current) showAttachments(id)
  }
}

async function mark(id, old) {
  const image = await annotate(old.image)
  const marked = image && await upload(id, image)
  if (!marked) return
  attachments.set(id, attachmentsOf(id).map(file => file === old ? marked : file))
  if (id === current) showAttachments(id)
}

byId('attach').onclick = () => menu.showModal()
byId('attach-close').onclick = () => menu.close()
for (const input of menu.querySelectorAll('input[type=file]')) {
  input.onchange = () => {
    const files = [...input.files]
    input.value = ''
    menu.close()
    attach(current, files)
  }
}

byId('message').addEventListener('paste', event => {
  const files = [...event.clipboardData.files]
  if (!files.length) return
  event.preventDefault()
  attach(current, files)
})

const copied = byId('attach-copied')
copied.hidden = appVersion < 6
copied.onclick = () => {
  menu.close()
  location.href = 'tama-app:paste-image'
}

/** The app answers here, with nothing when what was copied is not an image. */
window.imageFromApp = (type, base64) => {
  if (!base64) {
    status.textContent = 'Não há uma imagem copiada, ou ela é grande demais.'
    return
  }
  const bytes = Uint8Array.from(atob(base64), character => character.charCodeAt(0))
  attach(current, [new File([bytes], `copiada.${type.split('/')[1]}`, { type })])
}
