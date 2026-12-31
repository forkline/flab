// “Allow” counts only once the end of what is asked was in sight, in the card as it is laid out now.

import type { Locator, Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asked, asks, openTalk, readAll, strip, write } from './talking.ts'

const lines = (count: number) =>
  Array.from({ length: count }, (_, at) => `echo ${at + 1}`).join('\n')

/** The agent asks for this command, and calls it by a name of so many words. */
function named(command: string, words: number): Step {
  const { request } = asks(command, 'packages/shop') as { request: object }
  const title = Array.from({ length: words }, (_, at) => `word${at + 1}`).join(' ')
  return { request: { ...request, ...(words && { title }) } }
}

async function ask(page: Page, create: (script: object) => Promise<Bench>, step: Step) {
  const bench = await create({ talk: [[step, 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toBeVisible()
  return card
}

/** Once nothing moves any more: whether “Allow once” counts, and what of the text is out of sight. */
async function settled(page: Page, card: Locator) {
  // Longer than a button waits after a move.
  await page.waitForTimeout(800)
  return card.evaluate((article) => {
    const bar = article.querySelector('.answers') as HTMLElement
    const box = (article.closest('.above') as HTMLElement).getBoundingClientRect()
    const floor = Math.min(box.bottom, bar.getBoundingClientRect().top, innerHeight)
    const hidden = [...article.querySelectorAll('pre')].filter((text) => {
      const { bottom } = text.getBoundingClientRect()
      return bottom - Number.parseFloat(getComputedStyle(text).paddingBottom) > floor + 1
    })
    const once = [...article.querySelectorAll('button')].find(
      ({ textContent }) => textContent?.trim() === 'Allow once',
    )
    return {
      counts: once?.ariaDisabled !== 'true',
      hidden: hidden.map(({ textContent }) => textContent),
      answers: bar.offsetHeight,
      text: Math.round(
        (article.querySelector('.end') as HTMLElement).getBoundingClientRect().top -
          article.getBoundingClientRect().top,
      ),
    }
  })
}

/** Whoever presses now gets nothing, reads to the end, and then it counts. */
async function hasToBeRead(page: Page, card: Locator) {
  const { counts, hidden } = await settled(page, card)
  expect(hidden).not.toEqual([])
  expect(counts).toBe(false)
  await expect(card).toContainText('Scroll to its end to allow it')
  const once = card.getByRole('button', { name: 'Allow once' })
  await once.click({ force: true })
  await page.waitForTimeout(800)
  await expect(card).toBeVisible()
  await expect(once).toHaveAttribute('aria-disabled', 'true')
  await readAll(page)
  await once.click()
  await expect(card).toHaveCount(0)
}

for (const [width, height, words, count] of [
  [390, 360, 12, 2],
  [390, 396, 24, 3],
  [390, 456, 40, 4],
  [1024, 384, 24, 2],
] as const)
  test(`${count} lines with a name of ${words} words are read to their end at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width: 390, height: 640 })
    const card = await ask(page, create, named(lines(count), words))
    await page.setViewportSize({ width, height })
    // As for somebody who opens the page at this size.
    await page.reload()
    await expect(card).toBeVisible()
    await hasToBeRead(page, card)
  })

test('what was in sight counts anew once a phone’s keyboard takes the room', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await resize(page, { width: 390, height: 400 })
  expect((await settled(page, card)).counts).toBe(false)
  await expect(card).toContainText('Scroll to its end to allow it')
  // The keyboard goes, and all of it is there again.
  await resize(page, { width: 390, height: 640 })
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await expect(card).not.toContainText('Scroll to its end')
  await resize(page, { width: 390, height: 400 })
  await hasToBeRead(page, card)
})

test('a question that grows is read to its end again', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  // Such as the name of the agent that asks, which can come later.
  await card.locator('h3 b').evaluate((name) => name.append(' and more'.repeat(80)))
  await hasToBeRead(page, card)
})

test('the line about scrolling moves neither the text nor the answers', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(60), 0))
  await expect(card).toContainText('Scroll to its end to allow it')
  const { answers, text } = await settled(page, card)
  await readAll(page)
  await expect(card).toContainText('That is all of it')
  expect(await settled(page, card)).toMatchObject({ answers, text, counts: true, hidden: [] })
  // Whoever goes back to read it once more has seen the end.
  await card.evaluate((article) => article.closest('.above')?.scrollTo(0, 0))
  const again = await settled(page, card)
  expect(again).toMatchObject({ answers, text, counts: true })
  expect(again.hidden).not.toEqual([])
})
