// What a tool does, in words. Nothing of a request may be left out: what is not known here is listed as it came.

const KINDS = {
  Read: ['Lendo', 'leu', 'arquivo', 'arquivos'],
  Edit: ['Editando', 'editou', 'arquivo', 'arquivos'],
  Bash: ['Rodando', 'rodou', 'comando', 'comandos'],
  Grep: ['Buscando', 'fez', 'busca', 'buscas'],
  Agent: ['Chamando um subagente:', 'chamou', 'subagente', 'subagentes'],
  WebFetch: ['Abrindo', 'abriu', 'página', 'páginas'],
}
const SAME = { MultiEdit: 'Edit', Write: 'Edit', NotebookEdit: 'Edit', Glob: 'Grep', WebSearch: 'Grep', Task: 'Agent' }
const kindOf = tool => SAME[tool] ?? tool

const capital = text => text[0].toUpperCase() + text.slice(1)
const joined = parts => parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} e ${parts.at(-1)}`

export const isEdit = tool => kindOf(tool) === 'Edit'

/** "mcp__jira__search" → "search (jira)" */
export function toolName(tool) {
  const [, server, name] = tool.match(/^mcp__(.+?)__(.+)$/) ?? []
  return server ? `${name} (${server})` : tool
}

/** What is going on now: "Editando src/total.js". */
/** Going to a folder first says nothing of what a command does. The whole command is there when its line opens. */
const gist = (tool, detail) => kindOf(tool) === 'Bash' ? detail.replace(/^\s*cd\s+[^\s;&|]+\s*(?:&&|;|\n)\s*(?=\S)/, '') : detail

export function doing(tool, detail) {
  const [now] = KINDS[kindOf(tool)] ?? [`Usando ${toolName(tool)}`]
  return `${now} ${gist(tool, detail)}`.trim()
}

/** What was done, given the tools used, in order: "Leu 3 arquivos e rodou 1 comando". */
export function sumUp(tools) {
  const parts = [...Map.groupBy(tools, kindOf)].map(([kind, { length }]) => {
    const [, did, one, many] = KINDS[kind] ?? []
    return did ? `${did} ${length} ${length === 1 ? one : many}` : `usou ${toolName(kind)}${length === 1 ? '' : ` ${length} vezes`}`
  })
  return capital(joined(parts))
}

/** One thing done: "Leu src/total.js". */
export const did = (tool, detail) => `${capital(KINDS[kindOf(tool)]?.[1] ?? `usou ${toolName(tool)}`)} ${gist(tool, detail)}`.trim()

/** A path as seen from `folder`; whole when it is elsewhere. */
export const shortPath = (path, folder) => folder && path.startsWith(`${folder}/`) && !path.includes('/../') ? path.slice(folder.length + 1) : path

const linesOf = (text, sign) => text ? text.split('\n').map(line => ({ sign, text: line })) : []

// shortcut: one changed stretch per edit, the lines between two far changes show as removed and added; compare lines if edits get long
export function changedLines(before, after) {
  const [old, now] = [linesOf(before, '-'), linesOf(after, '+')]
  const isSame = (a, b) => a !== undefined && a.text === b?.text
  let start = 0
  while (isSame(old[start], now[start])) start += 1
  let end = 0
  while (end < Math.min(old.length, now.length) - start && isSame(old.at(-1 - end), now.at(-1 - end))) end += 1
  const kept = lines => lines.map(({ text }) => ({ sign: ' ', text }))
  return [...kept(old.slice(0, start)), ...old.slice(start, old.length - end), ...now.slice(start, now.length - end), ...kept(old.slice(old.length - end))]
}

const isText = value => typeof value === 'string'
const PROPOSALS = {
  Bash: ({ command, description }) => isText(command) && {
    title: ['Rodar este comando?'], why: isText(description) ? `O Claude diz: ${description}` : '', text: command, allow: 'Permitir comando', known: ['command', 'description'],
  },
  Edit: ({ file_path: path, old_string: before, new_string: after, replace_all: isAll }) => [path, before, after].every(isText) && {
    title: ['Editar ', path, '?'], why: isAll === true ? 'Troca todas as vezes que este trecho aparece.' : '', lines: changedLines(before, after),
    allow: 'Permitir edição', known: ['file_path', 'old_string', 'new_string', ...typeof isAll === 'boolean' ? ['replace_all'] : []],
  },
  Write: ({ file_path: path, content }) => [path, content].every(isText) && {
    title: ['Escrever ', path, '?'], why: 'Se o arquivo já existe, tudo o que há nele é trocado por isto.', lines: linesOf(content, '+'), allow: 'Permitir escrita', known: ['file_path', 'content'],
  },
  Read: ({ file_path: path }) => isText(path) && { title: ['Ler ', path, '?'], allow: 'Permitir leitura', known: ['file_path'] },
  WebFetch: ({ url }) => isText(url) && { title: ['Abrir esta página da internet?'], text: url, allow: 'Permitir', known: ['url'] },
  WebSearch: ({ query }) => isText(query) && { title: ['Buscar isto na internet?'], text: query, allow: 'Permitir', known: ['query'] },
}

/**
 * A request in words: `title` (what is at odd places is code), `why`, the `lines` or `text` to judge it by, and in
 * `rest` whatever else came, as `[name, value]`.
 */
export function proposal({ tool_name: tool, tool_input: input, cwd }) {
  const { known, ...about } = PROPOSALS[tool]?.(input) || { title: ['Usar ', toolName(tool), '?'], allow: 'Permitir', known: [] }
  const title = about.title.map((part, index) => index % 2 && known.length ? shortPath(part, cwd) : part)
  const rest = Object.entries(input).filter(([name]) => !known.includes(name))
    .map(([name, value]) => [name.replaceAll('_', ' '), isText(value) ? value : JSON.stringify(value, null, 2)])
  return { ...about, title, rest }
}
