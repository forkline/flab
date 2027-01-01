/**
 * What the page says about where the person looks, so that no notification comes for it, and the
 * switch for them. What Flab does with it is in `crates/flab/tests/runs/notify.rs`.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'
import { choose, field, openTalk, talk, write } from './talking.ts'

interface Word {
  page: string
  conversations: string[]
}

/** Everything that this page says, as it comes. */
function wordsOf(page: Page): Word[] {
  const words: Word[] = []
  page.on('request', (request) => {
    if (request.url().endsWith('/api/looking')) words.push(request.postDataJSON())
  })
  return words
}

const last = (words: Word[]) => words.at(-1)?.conversations

/** As if the window were hidden, or another program had the keyboard. */
async function away(page: Page, how: 'hidden' | 'unfocused', is: boolean) {
  await page.evaluate(
    ([how, is]) => {
      if (how === 'hidden') {
        const state = is ? 'hidden' : 'visible'
        Object.defineProperty(document, 'visibilityState', { value: state, configurable: true })
        document.dispatchEvent(new Event('visibilitychange'))
      } else {
        document.hasFocus = () => !is
        window.dispatchEvent(new Event(is ? 'blur' : 'focus'))
      }
    },
    [how, is] as const,
  )
}

/** Two conversations that have answered, with the first one open. */
async function two(page: Page, bench: Bench) {
  await bench.serve()
  const first = await bench.talk('Round each line')
  const second = await bench.talk('Send the letter')
  await openTalk(page, bench)
  await choose(page, /Round each/)
  await expect(talk(page).locator('main')).toContainText('It rounds.')
  return { first, second }
}

// One for each conversation: the engine goes on with its script in the next one.
const turns = { talk: [[{ say: 'It rounds.' }], [{ say: 'It rounds.' }]] }

test('the page says which conversation somebody looks at, and when nobody does', async ({
  page,
  create,
}) => {
  const words = wordsOf(page)
  const { first, second } = await two(page, await create(turns))
  await expect.poll(() => last(words)).toEqual([first])
  await choose(page, /Send the/)
  await expect.poll(() => last(words)).toEqual([second])

  for (const how of ['hidden', 'unfocused'] as const) {
    await away(page, how, true)
    await expect.poll(() => last(words)).toEqual([])
    await away(page, how, false)
    await expect.poll(() => last(words)).toEqual([second])
  }

  await page.getByRole('link', { name: 'Today' }).click()
  await expect.poll(() => last(words)).toEqual([])
  expect(new Set(words.map(({ page }) => page)).size).toBe(1)
})

test('who reads or types in a tool’s frame looks at it', async ({ page, create }) => {
  test.slow()
  const words = wordsOf(page)
  const { first } = await two(page, await create(turns))
  await field(page).click()
  await expect.poll(() => last(words)).toEqual([first])

  // Now the frame has the keyboard, and not Flab's page.
  await talk(page).getByText('It rounds.').first().click()
  await page.keyboard.press('ArrowDown')
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).toBe('IFRAME')
  const before = words.length
  // It is said again every 15 seconds, and never that nobody looks.
  await expect.poll(() => words.length, { timeout: 40_000 }).toBeGreaterThan(before + 1)
  for (const word of words.slice(before)) expect(word.conversations).toEqual([first])
})

test('two tabs each speak for themselves', async ({ page, context, create }) => {
  const words = wordsOf(page)
  const bench = await create(turns)
  const { first, second } = await two(page, bench)
  await expect.poll(() => last(words)).toEqual([first])

  const other = await context.newPage()
  const others = wordsOf(other)
  await bench.open(other)
  await openTalk(other, bench)
  await choose(other, /Send the/)
  await expect.poll(() => last(others)).toEqual([second])
  expect(others[0]?.page).not.toBe(words[0]?.page)
})

test('a conversation that begins is looked at from its first message', async ({ page, create }) => {
  const words = wordsOf(page)
  const bench = await create(turns)
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Round each line')
  await expect(talk(page).locator('main')).toContainText('It rounds.')
  await expect.poll(() => last(words)).toHaveLength(1)
})

test('notifications are switched off in Settings, where there can be any', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/day')
  const part = page.locator('#setting-notifications')
  // The tests have no desktop.
  await expect(part).toContainText(/without a desktop|over SSH|runs in WSL/)
  await expect(part.getByRole('checkbox')).toHaveCount(0)

  await page.route('**/api/ready', async (route) => {
    const answer = await route.fetch()
    await route.fulfill({ response: answer, json: { ...(await answer.json()), no_notifications: null } })
  })
  await page.reload()
  const box = part.getByRole('checkbox', { name: 'Notifications' })
  await expect(box).toBeChecked()
  const kept = () =>
    JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8')).notifications
  await box.uncheck()
  await expect(part.getByRole('status')).toContainText('Saved')
  expect(kept()).toBe(false)
  await part.getByRole('button', { name: /^Undo/ }).click()
  await expect(box).toBeChecked()
  await expect.poll(kept).toBeUndefined()
})
