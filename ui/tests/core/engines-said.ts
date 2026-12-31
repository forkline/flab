/** Engines that wait, fail and say things about themselves, for the tests and for the pictures. */
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import type { Bench } from './bench.ts'

/**
 * Starts once the file `name` is there, or by itself after a while, so that nothing stays behind.
 * Writes its name into `waiting.log` as soon as Flab starts it.
 */
export const waiting = (bench: Bench, name: string) => [
  'sh',
  '-c',
  `echo '${name}' >> '${bench.path('waiting.log')}'; for i in $(seq 1200); do test -e '${bench.path(name)}' && break; sleep 0.02; done; exec "$@"`,
  'sh',
  ...bench.engine(name, []),
]

/** Settings with these engines and no others. The factory asks for OpenCode, so none of its own is missing. */
export function withEngines(bench: Bench, engines: Record<string, string[]>, usual?: string) {
  for (const worker of ['builder', 'reviewer'])
    bench.write(
      `flab/factories/feature/workers/${worker}.md`,
      `---\nengine: opencode\nmodel: fake/m\n---\nYou are the ${worker}.\n`,
    )
  bench.commit('flab')
  const conversation = usual === undefined ? undefined : { engine: usual }
  bench.changeSettings({ engines, conversation, tool_maker: undefined })
}

/** An installed Claude Code, which Flab finds by itself, and which answers. */
export function withClaude(bench: Bench) {
  const target = process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target')
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = join(target, 'debug/examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify({ turns: [] }))
}

/** Never answers, and writes a line for each start. */
export const broken = (bench: Bench) => [
  'sh',
  '-c',
  `echo started >> '${bench.path('broken.log')}'; echo this one is broken >&2; exit 1`,
]

/** What each engine says, by its name in the settings. */
export const answers: Record<string, object | null> = {
  tried: {
    name: 'Tried',
    sign_in_with: 'tried',
    version: '1.2.0',
    tried: { state: 'tried', versions: ['1.2.0'] },
    signed_in: true,
  },
  other: {
    name: 'Other',
    sign_in_with: 'other login',
    version: '2.0.0-nightly.20261231',
    tried: { state: 'other', versions: ['1.8.0', '1.9.4'] },
    signed_in: false,
  },
  unsure: {
    name: 'Unsure',
    sign_in_with: 'unsure',
    version: '3.1.4',
    tried: { state: 'unknown', versions: [] },
    signed_in: null,
  },
  kept: {
    name: 'Kept',
    sign_in_with: 'kept',
    version: null,
    tried: { state: 'unknown', versions: [] },
    signed_in: true,
    signed_in_at: '2026-12-31T12:40:57.972423894Z',
  },
  silent: null,
}

/** One engine for each of the answers above. The page gets them, and never asks a program. */
export async function saying(page: Page, bench: Bench) {
  const names = Object.keys(answers)
  const engines = names.map((name) => [name, bench.engine(name, [])])
  withEngines(bench, Object.fromEntries(engines), 'tried')
  await page.route(/\/api\/engines\/[a-z]+$/, async (route) => {
    const name = new URL(route.request().url()).pathname.split('/').at(-1) ?? ''
    if (name in answers) await route.fulfill({ json: answers[name] })
    else await route.fallback()
  })
}
