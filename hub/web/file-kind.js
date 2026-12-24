// What a file is for, by its extension. The colours stay away from those that already tell a state.
const KINDS = {
  code: 'c cc cpp cs go gradle h hpp java js jsx kt kts lua mjs php py rb rs sh sql swift ts tsx vue svelte zsh bash',
  look: 'css html less scss xml',
  data: 'conf csv env ini json jsonl lock toml yaml yml',
  text: 'doc docx md pdf txt',
  image: 'avif gif ico jpeg jpg mov mp4 png svg webm webp',
}
const KIND = new Map(Object.entries(KINDS).flatMap(([kind, names]) => names.split(' ').map(name => [name, kind])))
const LETTERS = 4

/** The letters and the kind of a file. Without an extension there are no letters. */
export function kindOf(name) {
  const [, extension = ''] = name.match(/[^.].*\.([a-z\d]+)$/i) ?? []
  return { letters: extension.slice(0, LETTERS).toUpperCase(), kind: KIND.get(extension.toLowerCase()) ?? 'other' }
}
