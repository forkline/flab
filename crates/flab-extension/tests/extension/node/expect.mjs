// What Node gives for each case of `cases.mjs`, for the tests in `../node.rs`. After a change of the
// cases, with Node 26, in this folder:
//
//   node expect.mjs > expected.json
//
// The keys are published ones for tests, see `published-keys.json`.
import { readFileSync } from 'node:fs'
import cases from './cases.mjs'

const KEYS = JSON.parse(readFileSync(new URL('./published-keys.json', import.meta.url)))
const AsyncFunction = (async () => {}).constructor
/** The same names as in `../node.rs`. */
const bad = async (run) => {
  try {
    await run()
    return 'no error'
  } catch (error) {
    return error.name
  }
}
const coded = async (run) => {
  try {
    await run()
    return 'no error'
  } catch (error) {
    return error.name + (typeof error.code === 'string' ? ` ${error.code}` : '')
  }
}
const createJwk = () => KEYS.jwk

const all = {}
for (const [group, list] of Object.entries(cases)) {
  all[group] = []
  for (const source of list) {
    // `import` in code from a text has no file to start from, so it goes through here.
    const body = `return (${source.replaceAll('await import(', 'await load(')})`
    const run = new AsyncFunction('load', 'bad', 'coded', 'KEYS', 'createJwk', body)
    const value = await run((name) => import(name), bad, coded, KEYS, createJwk)
    all[group].push([source, JSON.stringify(value)])
  }
}
console.log(JSON.stringify(all, null, 1))
