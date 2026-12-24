import { request } from './hub.js'

const REST_MS = 3_000
let heads = {}
let wanted
let asked
let isAsking = false

/** The branch of a folder and whether something in it is not committed, or nothing outside git. */
export const headOf = cwd => heads[cwd]

/** Asks again when `mark` changes, one question at a time. */
export async function followHeads(mark, changed) {
  wanted = mark
  if (isAsking) return
  isAsking = true
  while (asked !== wanted) {
    asked = wanted
    const response = await request('/api/git/heads').catch(() => undefined)
    if (response?.ok) {
      heads = await response.json()
      changed()
    }
    await new Promise(resolve => { setTimeout(resolve, REST_MS) })
  }
  isAsking = false
}
