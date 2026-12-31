/** Work items for the tests and the screenshots. */
import { expect, type Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import type { Bench } from './bench.ts'

export const items = (page: Page) => tool(page, 'Work items')
export const item = (page: Page) => tool(page, 'Work item')
export const itemTitle = (page: Page) => item(page).getByRole('heading', { level: 2 })
/** Which items the list shows. Its words have how many there are. */
export const which = (page: Page) => items(page).getByRole('combobox', { name: 'Which work items' })
export const chosen = (page: Page) => which(page).locator('option:checked')
export const row = (page: Page, name: string | RegExp) =>
  items(page).getByRole('list', { name: 'Work items' }).getByRole('button', { name })

/** Adds one with a command, and gives back its id. */
export const add = async (bench: Bench, text: string, ...more: string[]): Promise<string> =>
  (await bench.flab('add', text, '--as-is', ...more)).ref.id

/** Writes many at once, as their files are. The newest is the last one. */
export function addMany(bench: Bench, count: number, text = (at: number) => `Item ${at}`) {
  const start = Date.parse('2026-01-01T00:00:00Z')
  for (let at = 1; at <= count; at++) {
    const line = {
      at: new Date(start + at * 60_000).toISOString(),
      type: 'work.created',
      by: { who: 'account', through: 'command' },
      text: text(at),
    }
    bench.write(`home/data/flab/work/many-${at}.jsonl`, `${JSON.stringify(line)}\n`)
  }
}

export async function openWork(page: Page, bench: Bench) {
  await bench.open(page)
  await goToWork(page)
}

export async function goToWork(page: Page) {
  await command(page, 'Go to Work')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')
}

/** Selects one in the list. */
export async function choose(page: Page, name: string | RegExp) {
  await row(page, name).click()
  await expect(row(page, name)).toHaveAttribute('aria-current', 'true')
}

export const press = (page: Page, name: string) =>
  item(page).getByRole('button', { name, exact: true }).click()

/** The day in this many days, for someone in this time zone. */
export const dayIn = (days: number, timeZone?: string) =>
  new Intl.DateTimeFormat('sv', { timeZone }).format(Date.now() + days * 86_400_000)
