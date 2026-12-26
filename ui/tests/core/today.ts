/** A day of somebody for the tests and the screenshots. */
import { expect, type Page } from '@playwright/test'
import { pressUntil, slot, tool } from '../flab.ts'
import type { Bench, Step } from './bench.ts'
import { dayIn } from './work.ts'

export const parts = {
  needs: 'Needs you',
  agenda: 'Agenda',
  now: 'Now',
  again: 'Look again today',
  finished: 'Since you looked',
  waiting: 'Waiting',
  end: 'End of the day',
} as const
export const part = (page: Page, name: keyof typeof parts) => tool(page, parts[name])
/** The rows of a part, as buttons. */
export const rows = (page: Page, name: keyof typeof parts, label: string = parts[name]) =>
  part(page, name).getByRole('list', { name: label }).locator('button.flab-item')
/** Below the agenda: which file it's from. */
export const fileOf = (page: Page) =>
  slot(page, parts.agenda).getByRole('region', { name: 'Your daily file' })

/** The agent wants to run a command, and waits until a person says yes or no. */
export const asksFirst = (command: string): Step[] => [
  // Then Flab knows that it's done as soon as it's done.
  { busy: false },
  {
    request: {
      toolCallId: '1',
      name: 'shell',
      kind: 'execute',
      title: command,
      locations: [{ path: '/copy' }],
      rawInput: { command, cwd: '/copy' },
    },
  },
  'answered',
]

/** Every file name is made up, and is in the home folder of the bench. */
export const setting = '~/notes/{year}-{month}-{day}.md'
export function writeDay(bench: Bench, text: string, days = 0, timeZone?: string) {
  bench.write(`home/notes/${dayIn(days, timeZone)}.md`, text)
  bench.changeSettings({ daily_file: setting })
}

/** Writes the file of a work item, as Flab does, with changes at these moments. */
export function writeItem(
  bench: Bench,
  id: string,
  text: string,
  at: number,
  fields: Record<string, unknown> = {},
) {
  const line = {
    at: new Date(at).toISOString(),
    type: 'work.created',
    by: { who: 'account', through: 'command' },
    text,
    ...fields,
  }
  bench.write(`home/data/flab/work/${id}.jsonl`, `${JSON.stringify(line)}\n`)
}

/** Another time on the clock of this computer, and everybody looks at it. */
export async function setClock(page: Page, time: number) {
  await page.clock.setFixedTime(time)
  for (const frame of page.frames()) {
    await frame.evaluate(() => {
      document.dispatchEvent(new Event('visibilitychange'))
      window.dispatchEvent(new Event('focus'))
    })
  }
}

/** Opens the draft, which is there by itself in the evening. */
export async function openDraft(page: Page) {
  const draft = part(page, 'end').getByRole('textbox', { name: 'Draft of the day' })
  const start = part(page, 'end').getByRole('button', { name: 'Write it now' })
  await pressUntil(start, () => expect(draft).toBeVisible({ timeout: 500 }))
  return draft
}

/** All seven panels have something to say. */
export async function allLoaded(page: Page) {
  for (const name of Object.keys(parts) as (keyof typeof parts)[]) {
    await expect(part(page, name).locator('body')).not.toBeEmpty()
    await expect(part(page, name).getByText('Loading…')).toHaveCount(0)
  }
}
