/** The page that makes a tool in a conversation, for the tests and the pictures. */
import { expect, type Page } from '@playwright/test'
import { pressToOpen, untilItCounts } from '../flab.ts'
import type { Bench, Step } from './bench.ts'
import { dialog, goTo } from './forms.ts'

/** The field for a message. It isn't one of a panel, so its number is Flab's own. */
export const wish = (page: Page) => page.locator('#talk--1')
/** The side with what the agent makes. */
export const stage = (page: Page) => page.getByRole('region', { name: 'What it makes' })
/** The tool in it. */
export const madeTool = (page: Page) => stage(page).frameLocator('iframe')
/** What was said, on the other side. */
export const talked = (page: Page) =>
  page.locator('.workspace:visible .talk').frameLocator('iframe').first()
/** In a narrow window, one side is behind the other. */
export const side = (page: Page, name: 'Talk' | 'Look') =>
  page.getByRole('group', { name: 'What to see', exact: true }).getByRole('button', { name })

/** The agent hands Flab the files of a tool, and says nothing about it. */
export const shows = (name: string, files: Record<string, string>): Step => ({
  flab_quietly: ['show_tool', { name, files }],
})

export async function openMaking(page: Page) {
  await goTo(page, 'tools')
  await page.getByRole('link', { name: 'Ask an agent', exact: true }).click()
  await expect(wish(page)).toBeFocused()
}

export async function send(page: Page, text: string) {
  await wish(page).fill(text)
  const button = page.getByRole('button', { name: 'Send', exact: true })
  await untilItCounts(button)
  await button.click()
  await expect(wish(page)).toHaveValue('')
}

/** The id of the conversation that the address names. */
export async function idOfMaking(page: Page) {
  await page.waitForURL(/#tools\/make\/.+/)
  return decodeURIComponent(new URL(page.url()).hash.split('/')[2] ?? '')
}

/** Waits until this conversation has ended so many turns. */
export async function endedTurns(bench: Bench, id: string, turns: number) {
  const now = async () => {
    const { state, turn, waiting = [] } = await bench.flab('show', id)
    return { state, turn, waiting: waiting.length }
  }
  await expect.poll(now, { timeout: 30_000 }).toEqual({ state: 'ready', turn: turns, waiting: 0 })
}

/** Presses “Keep” and says yes to the plan. */
export async function keepMade(page: Page) {
  const button = stage(page).getByRole('button', { name: 'Keep', exact: true })
  await untilItCounts(button)
  await pressToOpen(button, dialog(page))
  await dialog(page).getByRole('button', { name: 'Keep it' }).click()
  await expect(dialog(page)).toHaveCount(0)
}
