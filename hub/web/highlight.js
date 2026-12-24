// Colours code by its shape: comments, texts, numbers and common words. Not a parser of any language.
const KEYWORDS = new Set(('abstract and as assert async await base begin bool boolean break case catch char class const continue crate data def default defer del delete do double '
  + 'done elif else end enum esac except export extends extern false fi final finally float fn for foreach from fun func function global go goto if impl implements import in include '
  + 'inline instanceof int interface internal is lambda let local long loop match mod module move mut namespace new nil none not null object of on or override package pass private '
  + 'protected pub public raise readonly ref require return self sealed select short static string struct super suspend switch template then this throw throws trait true try type '
  + 'typedef typeof undefined union unless unsafe unsigned until use using val var virtual void volatile when where while with yield').split(' '))
const FAMILIES = {
  slash: 'c cc cpp cs go gradle h hpp java js json jsonl jsx kt kts mjs php rs rust scss svelte swift ts tsx typescript javascript kotlin vue',
  css: 'css',
  hash: 'bash cfg conf dockerfile env ini makefile properties py python rb ruby sh shell toml yaml yml zsh',
  dash: 'lua sql',
  markup: 'html svg xml',
}
const FAMILY = new Map(Object.entries(FAMILIES).flatMap(([family, names]) => names.split(' ').map(name => [name, family])))
const COMMENT = {
  slash: '\\/\\/.*|\\/\\*[\\s\\S]*?(?:\\*\\/|$)', css: '\\/\\*[\\s\\S]*?(?:\\*\\/|$)', hash: '(?<![^\\s])#.*', dash: '--.*', markup: '<!--[\\s\\S]*?(?:-->|$)',
}
const TEXT = '"""[\\s\\S]*?"""|"(?:\\\\.|[^"\\\\\\n])*"'
const SINGLE = "'(?:\\\\.|[^'\\\\\\n])*'"
// In Rust, a lone ' starts a lifetime.
const RUST_CHAR = "'(?:\\\\[^']+|[^'\\\\\\n])'"
const TEMPLATE = '`(?:\\\\.|[^`\\\\])*`'
/** More than this would make the page slow. */
const LONGEST = 200_000

function patternOf(language) {
  const family = FAMILY.get(language)
  if (!family) return undefined
  const isRust = ['rs', 'rust'].includes(language)
  const texts = [TEXT, isRust ? RUST_CHAR : SINGLE, ...(family === 'slash' && !isRust ? [TEMPLATE] : [])].join('|')
  const words = family === 'markup' ? '<\\/?[\\w:-]+|\\/?>' : '[\\p{L}_$][\\p{L}\\d_$]*'
  return new RegExp(`(?<comment>${COMMENT[family]})|(?<text>${texts})|(?<number>(?<![\\w])\\d[\\w.]*)|(?<word>${words})`, 'gu')
}

/** The lines of `code`, each as texts and `[kind, text]`. */
export function highlight(code, language = '') {
  const pattern = code.length <= LONGEST && patternOf(language.toLowerCase())
  const lines = [[]]
  const add = (kind, text) => text.split('\n').forEach((part, index) => {
    if (index) lines.push([])
    if (part) lines.at(-1).push(kind ? [kind, part] : part)
  })
  let end = 0
  for (const { 0: found, index, groups } of pattern ? code.matchAll(pattern) : []) {
    const kind = groups.word === undefined ? Object.keys(groups).find(name => groups[name] !== undefined)
      : KEYWORDS.has(found) || found.startsWith('<') || found.endsWith('>') ? 'keyword' : undefined
    if (!kind) continue
    add(undefined, code.slice(end, index))
    add(kind, found)
    end = index + found.length
  }
  add(undefined, code.slice(end))
  return lines
}

/** The same for the lines of a diff, `{ sign, text }`: the old and the new code are each coloured as a whole. */
export function highlightDiff(lines, path) {
  const language = path.slice(path.lastIndexOf('/') + 1).split('.').pop()
  const coloured = lines.map(({ text }) => [text])
  const colour = indexes => highlight(indexes.map(index => lines[index].text).join('\n'), language)
    .forEach((line, index) => { if (indexes.length) coloured[indexes[index]] = line })
  let [before, after] = [[], []]
  const end = () => {
    colour(before)
    colour(after)
    ;[before, after] = [[], []]
  }
  lines.forEach(({ sign }, index) => {
    if (sign === '@') return end()
    if (sign !== '+') before.push(index)
    if (sign !== '-') after.push(index)
  })
  end()
  return coloured
}
