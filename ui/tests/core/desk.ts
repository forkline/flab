/**
 * A computer with a desktop and an editor that only stands in: it writes down how it was started. No
 * editor and no window ever opens, because Flab finds only the programs of the test.
 */
import { existsSync, mkdirSync, readFileSync, rmSync, symlinkSync } from 'node:fs'
import { delimiter, join } from 'node:path'
import type { Page } from '@playwright/test'
import { slot } from '../flab.ts'
import type { Bench } from './bench.ts'

/** What Flab, its agents and the stand-ins start. */
const needed = [
  'bash',
  'cat',
  'dirname',
  'env',
  'git',
  'grep',
  'mkdir',
  'seq',
  'sh',
  'sleep',
  'test',
]

/** Ends by itself, also if a test fails. */
const waits = `for i in $(seq 90); do test -e "$here/go" && break; sleep 0.02; done\n`

export interface Desk {
  /** A stand-in for the editor with this program, such as `code`. */
  editor(program: string, how?: 'opens' | 'waits' | 'fails'): void
  /** It isn't there any more. */
  without(program: string): void
  /** Lets one that waits go on. */
  go(): void
  /** What every start of an editor was for. */
  starts(): string[]
}

/** Call it before anything of the bench is served. Without a `display` there is no desktop. */
export function deskOf(bench: Bench, display: string | null = ':none'): Desk {
  mkdirSync(bench.path('programs'), { recursive: true })
  const folders = (process.env.PATH ?? '').split(delimiter)
  for (const name of needed) {
    const found = folders.map((folder) => join(folder, name)).find((file) => existsSync(file))
    if (!found) throw new Error(`${name} is missing`)
    symlinkSync(found, bench.path(`programs/${name}`))
  }
  bench.variables = {
    ...bench.variables,
    PATH: bench.path('programs'),
    DISPLAY: display ?? undefined,
    WAYLAND_DISPLAY: undefined,
    SSH_CONNECTION: undefined,
    SSH_CLIENT: undefined,
    SSH_TTY: undefined,
    WSL_DISTRO_NAME: undefined,
    WSL_INTEROP: undefined,
  }
  return {
    editor: (program, how = 'opens') =>
      bench.program(
        program,
        `here=$(dirname "$0")\nprintf '%s\\n' "\${@: -1}" >> "$here/starts"\n` +
          (how === 'waits' ? waits : how === 'fails' ? 'exit 3\n' : ''),
      ),
    without: (program) => rmSync(bench.path(`programs/${program}`)),
    go: () => bench.write('programs/go', ''),
    starts() {
      const file = bench.path('programs/starts')
      return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : []
    },
  }
}

export const opener = (page: Page, name = 'VS Code', title = 'Conversation') =>
  slot(page, title).getByRole('button', {
    name: new RegExp(`^(Open in|Opening|Opened in) ${name}`),
  })
export const trust = (page: Page, title = 'Conversation') =>
  slot(page, title).locator('.said').getByText('If your editor trusts your home folder')
export const why = (page: Page, title = 'Conversation') =>
  slot(page, title).getByRole('button', { name: 'Why the folder can’t open in your editor' })
