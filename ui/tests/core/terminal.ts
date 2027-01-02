/** The terminal of a conversation, as a person finds it. */
import { expect, type Page } from '@playwright/test'
import { slot } from '../flab.ts'
import type { Bench } from './bench.ts'
import { choose, ended, openTalk } from './talking.ts'

const here = (page: Page) => slot(page, 'Conversation')
/** The button above the conversation. */
export const button = (page: Page) => here(page).locator('[data-terminal]')
export const pane = (page: Page) => here(page).getByRole('region', { name: 'Terminal' })
/** What is written on the screen in front. */
export const rows = (page: Page) => pane(page).locator('[data-front] .xterm-rows')
export const keys = (page: Page) => pane(page).locator('[data-front] textarea')
export const tabs = (page: Page) => pane(page).getByRole('tab')
/** The line about what still runs. */
export const still = (page: Page) => here(page).locator('.still:visible')

/** A conversation that has ended its turn, with a shell that is the same on every computer. */
export async function begin(page: Page, bench: Bench) {
  bench.variables = { SHELL: '/bin/sh', PS1: '$ ', ENV: undefined }
  await bench.talk('Why is it wrong?', 'shop')
  await ended(bench, 1)
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, /^Why is it wrong/)
}

/** Shows it, and waits until the shell says that it can be typed into. */
export async function show(page: Page) {
  await button(page).click()
  await expect(rows(page)).toContainText('$')
  await expect(keys(page)).toBeFocused()
}

export async function run(page: Page, line: string) {
  await page.keyboard.type(line)
  await page.keyboard.press('Enter')
}
