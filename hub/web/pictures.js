const SENT = /(?:^|\s)@(\S+\.(?:avif|gif|jpe?g|png|svg|webp))(?=\s|$)/gi
const nameOf = path => path.split('/').pop()

/** What the pictures of an entry of the conversation are. `linkedIn` finds those a message of Claude shows. */
function picturesIn(entry, linkedIn, isPicture) {
  if (entry.kind === 'image') {
    const { at, index, tool_id: tool } = entry
    return [{ kind: tool ? 'tool' : 'sent', key: `${at}-${index}`, at, index, title: tool ? 'Imagem da ferramenta' : 'Imagem enviada' }]
  }
  if (entry.kind === 'user') return [...entry.text.matchAll(SENT)].map(([, path]) => ({ kind: 'sent', key: path, path, title: nameOf(path) }))
  if (entry.kind === 'assistant') return linkedIn(entry.text).map(({ path, text }) => ({ kind: 'claude', key: path, path, title: text || nameOf(path) }))
  return entry.shown.filter(({ show }) => isPicture(show)).map(({ show, text }) => ({ kind: 'claude', key: show, path: show, title: text }))
}

/**
 * The pictures of a conversation, the latest first. `from` is the prompt each one came after, and
 * `later` how many with the same key came after it: the start of a conversation may not be on screen.
 */
export function picturesOf(items, linkedIn, isPicture) {
  const seen = new Map()
  return items.flatMap(({ from, entry }) => picturesIn(entry, linkedIn, isPicture).map(picture => ({ ...picture, from }))).reverse().map(picture => {
    const later = seen.get(picture.key) ?? 0
    seen.set(picture.key, later + 1)
    return { ...picture, later }
  })
}
