/** The commands of Claude Code itself that are of use from afar. The hub finds the others in files.
 * Not here: /usage and others that only open a menu in the terminal. */
export const BUILT_IN = [
  { name: 'compact', description: 'Resume a conversa para liberar contexto' },
  { name: 'clear', description: 'Começa do zero, com o contexto vazio' },
  { name: 'context', description: 'Mostra o que ocupa o contexto' },
  { name: 'model', description: 'Troca o modelo: /model opus' },
  { name: 'effort', description: 'Muda o quanto o Claude pensa: /effort high' },
  { name: 'goal', description: 'Dá um objetivo para ele seguir até cumprir' },
  { name: 'loop', description: 'Repete um pedido de tempos em tempos' },
  { name: 'recap', description: 'Resume o que aconteceu até aqui' },
  { name: 'rename', description: 'Muda o nome da conversa' },
  { name: 'code-review', description: 'Procura erros nas alterações' },
  { name: 'simplify', description: 'Simplifica o código alterado' },
  { name: 'security-review', description: 'Procura falhas de segurança nas alterações' },
  { name: 'init', description: 'Cria o CLAUDE.md do projeto' },
]

/** The command being typed, without the "/", while the message is nothing else. */
export const typedCommand = message => message.match(/^\/([^\s/]*)$/)?.[1]

/** Those that `typed` may be: first the names that start with it, then a part of the name, like "plugin:part". */
export function matching(commands, typed) {
  const wanted = typed.toLowerCase()
  const rank = ({ name }) => {
    const at = name.toLowerCase().indexOf(wanted)
    if (at < 1) return at
    return /[:-]/.test(name[at - 1]) ? 1 : 2
  }
  // One of the user's own takes the place of one of the same name.
  const byName = new Map(commands.map(command => [command.name, command]))
  return [...byName.values()].map(command => ({ command, at: rank(command) })).filter(({ at }) => at >= 0).sort((a, b) => a.at - b.at).map(({ command }) => command)
}
