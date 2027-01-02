/** Questions of an engine about files that are really there, each of another kind. */
import { readFileSync, symlinkSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { expect } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asked, choosePlace, letItAsk, openTalk, strip, write } from './talking.ts'

export const lines = Array.from({ length: 60 }, (_, at) => `line ${at + 1}`)
export const file = `${lines.join('\n')}\n`

/** A change to one file, with all of its text before and after. */
const diffOf = (path: string, before: string | null, after: string) => ({
  type: 'diff',
  path,
  newText: after,
  ...(before !== null && { oldText: before }),
  _meta: { 'flab/part': false },
})

/** As the adapter for Claude Code asks for a change to one file. */
export const edit = (
  path: string,
  before: string | null,
  after: string,
  input: object = {},
): Step => ({
  request: {
    toolCallId: '1',
    name: 'Edit',
    kind: 'edit',
    title: `Edit ${path}`,
    locations: [{ path }],
    rawInput: { file_path: path, ...input },
    content: [diffOf(path, before, after)],
  },
})

/** A change of which nobody knows where in the file it is. */
export function partOf(path: string, before = 'one', after = 'two'): Step {
  const input = { file_path: path, old_string: before, new_string: after }
  const content = [{ type: 'diff', path, oldText: before, newText: after }]
  const call = { toolCallId: '1', name: 'Edit', kind: 'edit', title: 'Edit', content }
  return { request: { ...call, locations: [{ path }], rawInput: input } }
}

export const remove = (paths: string[]): Step => ({
  request: {
    toolCallId: '1',
    name: 'remove',
    kind: 'delete',
    title: 'remove',
    locations: paths.map((path) => ({ path })),
  },
})

/**
 * A conversation in the person's own folder `shop`, which asks for this in its first turn. Gives the
 * card with the question.
 */
export async function askInShop(
  page: Page,
  create: typeof Bench.create,
  step: (bench: Bench) => Step,
) {
  const bench = await create({ talk: [['answered']] })
  bench.write('shop/src/receipt.ts', file)
  bench.write('another/settings.json', '{}\n')
  symlinkSync(bench.path('another'), bench.path('shop/linked'))
  const settings = JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  bench.changeSettings({
    engines: { ...settings.engines, opencode: bench.engine('talk', [[step(bench), 'answered']]) },
  })
  await bench.serve(undefined, [])
  await openTalk(page, bench)
  await letItAsk(page)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'Change it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toBeVisible()
  return { bench, card }
}

const short = `${lines.slice(0, 12).join('\n')}\n`

/** Each kind, and words that stand last in it. */
export const kinds: [what: string, last: string, step: (bench: Bench) => Step][] = [
  [
    'a change at two places of a file',
    'row 12',
    (bench) =>
      edit(
        bench.path('shop/src/receipt.ts'),
        short,
        short.replace('line 1\n', 'row 1\n').replace('line 12', 'row 12'),
        { replace_all: true },
      ),
  ],
  [
    'changes of several files',
    '"on": true',
    (bench) => {
      const one = bench.path('shop/src/receipt.ts')
      const other = bench.path('another/settings.json')
      const content = [diffOf(one, 'one\n', 'two\n'), diffOf(other, '{}\n', '{ "on": true }\n')]
      const locations = [{ path: one }, { path: other }]
      const call = { toolCallId: '1', name: 'patch', kind: 'edit', title: 'patch' }
      return { request: { ...call, content, locations, rawInput: {} } }
    },
  ],
  [
    'a file behind a link that leads out of the folder',
    '"on": true',
    (bench) => {
      const settings = Array.from({ length: 8 }, (_, at) => `  "setting-${at + 1}": ${at},\n`)
      const after = `{\n${settings.join('')}  "on": true }\n`
      return edit(bench.path('shop/linked/settings.json'), '{}\n', after)
    },
  ],
  [
    'a part of a file',
    'two 4',
    (bench) => {
      const all = (word: string) =>
        lines
          .slice(0, 4)
          .map((_, at) => `${word} ${at + 1}`)
          .join('\n')
      return partOf(bench.path('shop/src/receipt.ts'), all('one'), all('two'))
    },
  ],
  [
    'a file that stays as it is',
    'The file stays as it is.',
    (bench) => {
      const same = `${lines.slice(0, 24).join('\n')}\n`
      return edit(bench.path('shop/src/receipt.ts'), same, same, { content: same })
    },
  ],
  [
    'files that are deleted',
    'settings.json',
    (bench) => {
      const more = ['one', 'two', 'three'].map((name) => `shop/src/${name}.ts`)
      for (const name of more) bench.write(name, file)
      const all = ['shop/src', 'shop/src/receipt.ts', ...more, 'another/settings.json']
      return remove(all.map((name) => bench.path(name)))
    },
  ],
  [
    'a command with settings and what Flab doesn’t know',
    '"CI": "1"',
    () => {
      const input = { command: 'pnpm test', cwd: 'unknown', timeout: 120_000, env: { CI: '1' } }
      const call = { toolCallId: '1', name: 'run', kind: 'execute', title: 'Run the tests' }
      return { request: { ...call, rawInput: input } }
    },
  ],
]
