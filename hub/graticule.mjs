// Copies Graticule, the design system, into the page: node graticule.mjs <folder of the design system>
// The copy differs in what this page needs: its own fonts, sizes that follow the text size, and the system's theme.
import { readFileSync, writeFileSync } from 'node:fs'

const [from] = process.argv.slice(2)
if (!from) throw new Error('usage: node graticule.mjs <design-system>')
const read = name => readFileSync(`${from}/${name}`, 'utf8')
const write = (name, text) => writeFileSync(new URL(`web/${name}`, import.meta.url), text)

const FONTS = [
  ['Hanken Grotesk', 'hanken-grotesk', 'normal', '400 700'], ['JetBrains Mono', 'jetbrains-mono', 'normal', '400 700'],
  ['Newsreader', 'newsreader', 'normal', '500'], ['Newsreader', 'newsreader-italic', 'italic', '500'],
].map(([family, file, style, weight]) =>
  `@font-face { font-family: '${family}'; font-style: ${style}; font-weight: ${weight}; font-display: swap; src: url(${file}.woff2) format('woff2'); }`)

const rem = text => text.replace(/([\d.]+)px/g, (_, px) => `${Number(px) / 16}rem`)
const withRem = css => css
  .replace(/(font(?:-size)?|line-height|--text-[a-z]+):[^;}]*/g, rem)

const tokens = read('tokens.css').replace(/@import[^\n]*\n/, '')
const light = tokens.match(/\[data-theme="light"\] (\{[^}]*\})/)[1]
write('graticule.css', `/* Made by hub/graticule.mjs from the design system. Change it there. */
${FONTS.join('\n')}
${withRem(tokens)}
@media (prefers-color-scheme: light) { :root:not([data-theme="dark"]) ${light} }
${withRem(read('components.css'))}`)

const script = (text, ...names) => `// Made by hub/graticule.mjs from the design system. Change it there.\n${names.reduce((all, name) => all.replace(new RegExp(`^(function|const) ${name}\\b`, 'm'), 'export $&'), text)}`
write('pet.js', script(read('pet.js').replace(/\n\/\*\* Loops a state[\s\S]*$/, ''), 'PET', 'paintPet'))
// The page's policy refuses inline styles.
write('dots.js', script(read('dots.js').replace(/ style="[^"]*"/, '').replace(/\n\/\*\* Fills every[\s\S]*$/, ''), 'dotsSvg'))
write('state-symbol.js', script(read('state-symbol.js'), 'stateSymbolSvg'))
