/** Reads one "heard = wanted" per line. */
export const parseWords = text => text.split('\n').map(line => line.split('=').map(part => part.trim())).filter(parts => parts.length === 2 && parts[0])

/** Changes whole words that the dictation usually gets wrong. */
export function fixWords(text, words) {
  return words.reduce((fixed, [heard, wanted]) => {
    const literal = heard.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    return fixed.replace(new RegExp(`(?<![\\p{L}\\p{N}])${literal}(?![\\p{L}\\p{N}])`, 'giu'), () => wanted)
  }, text)
}
