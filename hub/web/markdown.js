// The Markdown Claude writes, as DOM nodes. `parse` and `parseInline` are pure.
import { highlight } from './highlight.js'

const FENCE = /^\s*(`{3,}|~{3,})/
const HEADING = /^(#{1,6})\s+(.*)/
const ITEM = /^(\s*)([-*+]|\d+[.)])\s+(.*)/
const TABLE_RULE = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/
const RULE = /^\s*([-*_])(\s*\1){2,}\s*$/
const INLINE = /(`+)(.+?)\1|\*\*(.+?)\*\*|!?\[([^\]]+)\]\((https?:\/\/[^\s)]+|[^\s):]+(?::[\d:-]+)?)\)|(https?:\/\/[^\s<>)\]]*[^\s<>)\].,;:!?'"])|(?<![\w*])\*([^\s*](?:[^*]*[^\s*])?)\*(?![\w*])/

/** "src/a.rs", "a.rs:12" or "~/x/notes": a slash or a known extension, and nothing else. */
const FILE = /^(?!\/\/)(?:~\/|\/|\.{1,2}\/)?(?:[\w@.+-]+\/)*[\w@.+-]*\.(\w{1,10})(?::\d+)?(?::\d+|-\d+)?$/
const EXTENSIONS = new Set(('c cc cfg conf cpp cs css csv env gif go gradle h hpp html ini java jpeg jpg js json jsonl jsx kt kts lock log lua '
  + 'md mdx mjs php png properties py rb rs scss sh sql svelte svg swift toml ts tsx txt vue webp xml yaml yml zsh').split(' '))
const IMAGE = /\.(gif|jpe?g|png|webp)$/i
export const isFile = text => EXTENSIONS.has(text.match(FILE)?.[1])

const isTableStart = (lines, index) => lines[index].includes('|') && lines[index + 1]?.includes('-') && TABLE_RULE.test(lines[index + 1])
const cells = line => line.trim().replace(/^\||\|$/g, '').split(/(?<!\\)\|/).map(cell => cell.trim().replaceAll('\\|', '|'))

export function parse(text) {
  const lines = text.split('\n')
  const blocks = []
  let index = 0
  const takeWhile = test => {
    const start = index
    while (index < lines.length && test(lines[index])) index += 1
    return lines.slice(start, index)
  }
  while (index < lines.length) {
    const line = lines[index]
    const fence = line.match(FENCE)?.[1]
    if (!line.trim()) {
      index += 1
    } else if (fence) {
      index += 1
      const language = line.trim().slice(fence.length).trim().split(/[\s,{]/)[0].toLowerCase()
      blocks.push({ type: 'code', language, text: takeWhile(each => !each.trim().startsWith(fence)).join('\n') })
      index += 1
    } else if (HEADING.test(line)) {
      const [, marks, title] = line.match(HEADING)
      blocks.push({ type: 'heading', level: marks.length, text: title })
      index += 1
    } else if (RULE.test(line)) {
      blocks.push({ type: 'rule' })
      index += 1
    } else if (isTableStart(lines, index)) {
      const head = cells(line)
      index += 2
      blocks.push({ type: 'table', head, rows: takeWhile(each => each.includes('|')).map(cells) })
    } else if (/^\s*>/.test(line)) {
      const quoted = takeWhile(each => /^\s*>/.test(each)).map(each => each.replace(/^\s*> ?/, ''))
      blocks.push({ type: 'quote', blocks: parse(quoted.join('\n')) })
    } else if (ITEM.test(line)) {
      blocks.push(parseList(takeWhile(each => ITEM.test(each) || /^\s+\S/.test(each) || (!each.trim() && continuesList(lines, index)))))
    } else {
      const start = index
      index += 1
      takeWhile(each => each.trim() && !FENCE.test(each) && !HEADING.test(each) && !ITEM.test(each) && !/^\s*>/.test(each) && !isTableStart(lines, index))
      blocks.push({ type: 'paragraph', text: lines.slice(start, index).join('\n') })
    }
  }
  return blocks
}

const continuesList = (lines, index) => /^\s+\S/.test(lines[index + 1] ?? '') || ITEM.test(lines[index + 1] ?? '')

function parseList(lines) {
  const [, indent, marker] = lines[0].match(ITEM)
  const items = []
  for (const line of lines) {
    const item = line.match(ITEM)
    if (item && item[1].length <= indent.length) items.push([item[3]])
    else items.at(-1).push(line)
  }
  const start = parseInt(marker, 10)
  return { type: 'list', start: Number.isNaN(start) ? undefined : start, items: items.map(item => parse(dedent(item))) }
}

function dedent([first, ...rest]) {
  const width = Math.min(...rest.filter(line => line.trim()).map(line => line.search(/\S/)))
  return [first, ...rest.map(line => line.slice(width))].join('\n')
}

export function parseInline(text) {
  const parts = []
  let rest = text
  for (let match = rest.match(INLINE); match; match = rest.match(INLINE)) {
    const [whole, , code, strong, label, href, url, emphasis] = match
    if (match.index) parts.push(rest.slice(0, match.index))
    const isWeb = /^https?:/.test(href ?? url)
    if (code) parts.push(isFile(code) ? { type: 'file', path: code, text: code } : { type: 'code', text: code })
    else if (strong) parts.push({ type: 'strong', parts: parseInline(strong) })
    else if (emphasis) parts.push({ type: 'em', parts: parseInline(emphasis) })
    else if (isWeb) parts.push({ type: 'link', href: href ?? url, text: label ?? url })
    else if (whole.startsWith('!') && IMAGE.test(href)) parts.push({ type: 'picture', path: href, text: label })
    else if (isFile(href)) parts.push({ type: 'file', path: href, text: label })
    else parts.push(whole)
    rest = rest.slice(match.index + whole.length)
  }
  if (rest) parts.push(rest)
  return parts
}

function node(tag, props, ...children) {
  const made = Object.assign(document.createElement(tag), props)
  made.append(...children)
  return made
}

const VISUALS = new Set(['html', 'svg'])

/** The nodes of one line of code. */
export const colouredLine = parts => parts.map(part => typeof part === 'string' ? part : node('span', { className: `code-${part[0]}` }, part[1]))
const coloured = (text, language) => highlight(text, language).flatMap((line, index) => index ? ['\n', ...colouredLine(line)] : colouredLine(line))

const inline = text => parseInline(text).map(renderInline)

function renderInline(part) {
  if (typeof part === 'string') return part
  if (part.type === 'code') return node('code', {}, part.text)
  // Whoever shows the message opens it.
  if (part.type === 'file') return node('button', { type: 'button', className: 'file-link', value: part.path }, part.text)
  if (part.type === 'picture') return node('button', { type: 'button', className: 'file-link picture-link', value: part.path }, part.text)
  if (part.type === 'link') return node('a', { href: part.href, target: '_blank', rel: 'noopener noreferrer' }, part.text)
  return node(part.type, {}, ...part.parts.map(renderInline))
}

function renderBlock(block) {
  switch (block.type) {
    case 'code': {
      const code = node('pre', { tabIndex: 0 }, node('code', {}, ...coloured(block.text, block.language)))
      if (!VISUALS.has(block.language)) return code
      return node('div', {}, code, node('button', { type: 'button', className: 'visual-link', value: block.text }, 'Ver pronto'))
    }
    // The page already has an h1 and section titles above the message.
    case 'heading': return node(`h${Math.min(block.level + 2, 6)}`, {}, ...inline(block.text))
    case 'rule': return node('hr')
    case 'quote': return node('blockquote', {}, ...block.blocks.map(renderBlock))
    case 'list': {
      const items = block.items.map(item => node('li', {}, ...item.flatMap(renderItem)))
      return block.start === undefined ? node('ul', {}, ...items) : node('ol', { start: block.start }, ...items)
    }
    case 'table': {
      const row = (tag, texts) => node('tr', {}, ...texts.map(text => node(tag, {}, ...inline(text))))
      return node('div', { className: 'table', tabIndex: 0 },
        node('table', {}, node('thead', {}, row('th', block.head)), node('tbody', {}, ...block.rows.map(texts => row('td', texts)))))
    }
    default: return node('p', {}, ...inline(block.text))
  }
}

const renderItem = block => block.type === 'paragraph' ? inline(block.text) : [renderBlock(block)]

export const markdown = text => parse(text).map(renderBlock)
