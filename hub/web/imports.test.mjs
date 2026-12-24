import assert from 'node:assert/strict'
import { readdirSync, readFileSync } from 'node:fs'
import { test } from 'node:test'

const read = name => readFileSync(new URL(name, import.meta.url), 'utf8')
const page = read('index.html')
const served = ['page', 'preview'].map(name => read(`../src/${name}.rs`)).join()
const modules = readdirSync(new URL('.', import.meta.url)).filter(name => name.endsWith('.js'))

// One wrong name stops the whole page, and only in the browser.
test('imports only what exists, and looks only for elements in the page', () => {
  for (const name of modules) {
    const code = read(name)
    for (const [, names, from] of code.matchAll(/import \{([^}]+)\} from '\.\/([^']+)'/g)) {
      for (const imported of names.split(',').map(each => each.trim()).filter(Boolean)) {
        assert.match(read(from), new RegExp(`export (async )?(function|const|let) ${imported}\\b`), `${name} imports ${imported} from ${from}`)
      }
    }
    for (const [, id] of code.matchAll(/byId\('([\w-]+)'\)/g)) assert.ok(page.includes(`id="${id}"`), `${name} looks for #${id}`)
    assert.ok(served.includes(`web/${name}"`), `${name} is not served`)
  }
})
