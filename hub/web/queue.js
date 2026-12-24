/**
 * What the user wrote and Claude has not read yet, after a `queue` entry of the conversation.
 * Claude Code's own notices wait there too, but never ahead of these, and come here without a text.
 */
export function queueAfter(queue, { operation, text }) {
  if (operation === 'enqueue') return [...queue, text]
  if (operation === 'dequeue') return queue.slice(1)
  if (operation === 'remove') return queue.filter((_, index) => index !== queue.indexOf(text))
  return []
}
