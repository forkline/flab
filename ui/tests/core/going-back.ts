/** Conversations with an engine whose history Flab can copy: OpenCode itself, and a model that follows a script. */
import { spawn } from 'node:child_process'
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import { createInterface } from 'node:readline'
import type { Page } from '@playwright/test'
import type { Bench } from './bench.ts'
import { ended, openTalk, talk, write } from './talking.ts'

const ui = join(import.meta.dirname, '../..')
const program = join(process.env.FLAB_TARGET ?? join(ui, '../target'), 'debug/examples/fake-model')

export type Reply = (
  | { text: string }
  | { tool: [name: string, values: object]; text?: undefined }
) & { after_ms?: number }

const shell = (command: string): Reply => ({ tool: ['shell', { command, description: 'Write' }] })

/** Each message makes one file. */
export const three: Reply[] = ['one', 'two', 'three'].flatMap((name) => [
  shell(`echo ${name} > ${name}.txt`),
  { text: `The file ${name}.txt is there now.` },
])

/** Gives back what ends the model. */
export async function withOpenCode(bench: Bench, script: Reply[]) {
  const model = spawn(program, [JSON.stringify(script)], { stdio: ['pipe', 'pipe', 'inherit'] })
  const ended = new Promise<void>((resolve) => model.once('exit', () => resolve()))
  const [line] = await new Promise<[string]>((resolve) =>
    createInterface(model.stdout).once('line', (line) => resolve([line])),
  )
  bench.write(
    'home/config/opencode/opencode.json',
    JSON.stringify({ ...JSON.parse(line), model: 'mock/m', permission: { '*': 'allow' } }),
  )
  // The one of this computer, in a home folder of its own, which reaches nothing but the model.
  rmSync(bench.path('programs/opencode'), { force: true })
  const nowhere = 'http://127.0.0.1:1'
  for (const name of ['HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY'])
    for (const one of [name, name.toLowerCase()]) bench.variables[one] = nowhere
  for (const name of ['NO_PROXY', 'no_proxy']) bench.variables[name] = '127.0.0.1,localhost'
  bench.changeSettings({ engines: {} })
  return () => {
    model.stdin.end()
    return ended
  }
}

export async function withTurns(page: Page, bench: Bench, messages = ['one', 'two', 'three']) {
  await openTalk(page, bench)
  for (const [at, name] of messages.entries()) {
    await write(page, `Make ${name}`)
    await ended(bench, at + 1)
  }
  await talk(page)
    .getByText(`The file ${messages.at(-1)}.txt is there now.`)
    .waitFor()
}

export const messageOf = (page: Page, text: string, title?: string) =>
  talk(page, title).locator('article.message').filter({ hasText: text })
