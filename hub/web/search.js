import { byId } from './hub.js'

const field = byId('search')
const plain = text => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase()

/** Whether every word searched for is in one of these texts. Accents and capitals do not matter. */
export function matches(...texts) {
  const content = plain(texts.filter(Boolean).join('\n'))
  return plain(field.value).split(/\s+/).every(word => content.includes(word))
}

export const isSearching = () => Boolean(field.value.trim())

export function onSearch(changed) {
  field.oninput = changed
}
