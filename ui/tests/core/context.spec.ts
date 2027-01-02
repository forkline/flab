/** How full the context of a conversation is, and what the commands of its engine do. */
import type { Locator, Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { line, offers, unsure, uses, whatTheyDo } from './contexts.ts'
import { withModels } from './setup-states.ts'
import {
  asked,
  asks,
  choice,
  click,
  ended,
  field,
  menu,
  modeButton,
  openChoice,
  openTalk,
  press,
  silent,
  strip,
  talk,
  write,
} from './talking.ts'

/**
 * How many pixels of its height nobody can see. The browser takes the part in view in whole pixels,
 * and lines of text can end between two. So something that is wholly there can miss less than one.
 */
const hiddenHeight = (what: Locator) =>
  what.evaluate(
    (element) =>
      new Promise<number>((done) => {
        const observer = new IntersectionObserver(([seen]) => {
          if (!seen) return
          observer.disconnect()
          done((1 - seen.intersectionRatio) * seen.boundingClientRect.height)
        })
        observer.observe(element)
      }),
  )

const sizes = [
  [1280, 800],
  [390, 844],
  [320, 640],
] as const

/** An engine that also says which models it has. */
function engine(bench: Bench, turns: Turns) {
  bench.changeSettings({ engines: { opencode: withModels(bench, 'opencode', turns) } })
}

const close = async (page: Page) => {
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
}

/** Nothing of it is cut off at a side, and the page is no wider than its window. */
async function fits(page: Page, part: Locator) {
  await part.scrollIntoViewIfNeeded()
  await expect(part).toBeInViewport({ ratio: 1 })
  expect(await part.evaluate((it) => it.scrollWidth - it.clientWidth)).toBeLessThanOrEqual(0)
  const wider = () => document.documentElement.scrollWidth - innerWidth
  expect(await page.evaluate(wider)).toBeLessThanOrEqual(0)
}

test('the list of the engine says how full the context is, and a line comes only from 80 % on', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, [
    [{ say: 'One.' }, uses(64_200)],
    [{ say: 'Two.' }, uses(79_999)],
    [{ say: 'Three.' }, uses(82_000), Bench.until('go')],
    // As after a summary of its own.
    [{ say: 'Four.' }, uses(12_000)],
  ])
  await bench.serve()
  await openTalk(page, bench)
  // Without a conversation, there is nothing to say.
  await openChoice(page)
  await expect(menu(page)).not.toContainText('Context')
  await close(page)

  await write(page, 'First')
  await ended(bench, 1)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: 64% full')
  await expect(menu(page)).toContainText('OpenCode says that 64,200 of 100,000 tokens are used.')
  // The keyboard is in the search, so the list itself has to tell a screen reader.
  await expect(menu(page)).toHaveAccessibleDescription(/^Context: 64% full OpenCode says that /)
  await close(page)
  await write(page, 'Second')
  await ended(bench, 2)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: 79% full')
  await close(page)
  await expect(line(page)).toHaveCount(0)

  await write(page, 'Third')
  await expect(line(page)).toHaveText(
    'The context was 82% full when OpenCode last said it. OpenCode may soon sum up what was said earlier, and details can get lost.',
  )
  // At each width, with the room that it takes while the turn works.
  const heights: (number | undefined)[] = []
  const heightAt = async ([width, height]: (typeof sizes)[number]) => {
    await resize(page, { width, height })
    return (await line(page).locator('..').boundingBox())?.height
  }
  for (const size of sizes) heights.push(await heightAt(size))
  await resize(page, { width: 1280, height: 800 })
  await openChoice(page)
  await expect(menu(page)).toContainText('That is from when OpenCode last said it')
  await close(page)
  bench.let('go')
  await expect(line(page)).toHaveText(/^The context is 82% full\. OpenCode may soon sum up/)
  // A screen reader hears that it gets full, and not each number.
  const heard = strip(page).getByRole('status').filter({ hasText: 'The context gets full.' })
  await expect(heard).toHaveCount(1)
  for (const [index, [width, height]] of sizes.entries()) {
    // The same as while it worked, so that the field stays where it is.
    expect(await heightAt([width, height] as (typeof sizes)[number])).toBe(heights[index])
    await fits(page, line(page))
    await expect(field(page)).toBeInViewport({ ratio: 1 })
    await expect(press(page, 'Send')).toBeInViewport({ ratio: 1 })
  }
  // Above the keyboard of a phone, the field needs the room.
  await resize(page, { width: 390, height: 420 })
  await expect(line(page)).toBeHidden()
  await resize(page, { width: 1280, height: 800 })

  await write(page, 'Fourth')
  await expect(line(page)).toHaveCount(0)
  await expect(heard).toHaveCount(0)
})

test('after a turn that was cut off, the number is said to be an old one until the engine says a new one', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, [
    [{ say: 'One.' }, uses(82_000)],
    [{ say: 'Half' }, { exit: 1 }],
    [{ say: 'Three.' }, uses(85_000)],
  ])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await expect(line(page)).toHaveText(/^The context is 82% full\./)

  await write(page, 'Second')
  await expect(talk(page).getByText(/^It was interrupted/)).toBeVisible()
  await expect(line(page)).toHaveText(/^The context was 82% full when OpenCode last said it\./)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: 82% full')
  await expect(menu(page)).toContainText('That is from when OpenCode last said it')
  await close(page)

  await write(page, 'Third')
  await expect(line(page)).toHaveText(/^The context is 85% full\./)
})

test('a size that is not certain gives no share and no line, and an unknown one no number', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [{ say: 'One.' }, ...unsure(190_000)],
      [{ say: 'Two.' }, uses(0, 0)],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: 190,000 tokens used')
  await expect(menu(page)).toContainText('How much room there is isn’t certain.')
  await expect(menu(page)).not.toContainText('% full')
  await close(page)
  await expect(line(page)).toHaveCount(0)

  await write(page, 'Second')
  await ended(bench, 2)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: not known')
  await expect(menu(page)).not.toContainText('190,000')
  await expect(line(page)).toHaveCount(0)
})

test('once another model is chosen, nothing is said of the one before', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, [[{ say: 'One.' }, uses(90_000)], [{ say: 'Two.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(line(page)).toBeVisible()
  await ended(bench, 1)
  await openChoice(page)
  await menu(page)
    .getByRole('option', { name: /^Local Large/ })
    .click()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Local Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await expect(line(page)).toHaveCount(0)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: not known')
  await close(page)
  // The new one answers, and says nothing of its context.
  await write(page, 'Second')
  await ended(bench, 2)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: not known')
  await expect(line(page)).toHaveCount(0)
})

test('the line gives way to an approval, whose buttons stay in view', async ({ page, create }) => {
  const bench = await create({
    talk: [
      [{ say: 'I run the tests.' }, uses(85_000), asks('just test'), 'answered', { say: ' Done.' }],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Run them')
  await asked(bench)
  const allow = press(page, 'Allow once')
  await expect(allow).toBeVisible()
  // Flab knows it, and doesn't say it now.
  const heard = strip(page).getByRole('status').filter({ hasText: 'The context gets full.' })
  await expect(heard).toHaveCount(1)
  for (const [width, height] of sizes) {
    await resize(page, { width, height })
    await expect(line(page)).toHaveCount(0)
    await expect(allow).toBeInViewport({ ratio: 1 })
    await expect(press(page, 'No')).toBeInViewport({ ratio: 1 })
  }
  await click(page, 'Allow once')
  await expect(line(page)).toBeVisible()
})

const long = 'Looks at every file that was changed, one after the other. '.repeat(8).trim()

test('the list says what each command does, in words that are not Flab’s, also with the keyboard', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, [
    [
      { say: 'Hello.' },
      offers([
        { name: 'review', description: long },
        { name: 'greet', description: '<b>Says</b> hello, see [this](https://example.com)' },
        { name: 'constructor' },
        { name: 'a-long-name-'.repeat(8), description: 'x'.repeat(400) },
      ]),
    ],
  ])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  await ended(bench, 1)
  for (const [width, height] of sizes) {
    await resize(page, { width, height })
    await openChoice(page)
    await expect(whatTheyDo(page)).toHaveAttribute('aria-expanded', 'false')
    await expect(menu(page).getByRole('listitem')).toHaveCount(0)
    await whatTheyDo(page).focus()
    await page.keyboard.press('Enter')
    await expect(whatTheyDo(page)).toHaveAttribute('aria-expanded', 'true')
    await expect(whatTheyDo(page)).toBeInViewport({ ratio: 1 })
    await expect(menu(page)).toContainText(
      'The words are from OpenCode or from the repository, not from Flab.',
    )
    const items = menu(page).getByRole('listitem')
    const whose = menu(page).getByText('not from Flab')
    await expect(items).toHaveText([
      `/review ${long}`,
      '/greet <b>Says</b> hello, see [this](https://example.com)',
      '/constructor It doesn’t say what this does.',
      /^\/a-long-name-/,
    ])
    // Text only: nothing in it is a link or bold.
    await expect(items.locator('a, b')).toHaveCount(0)
    for (const item of await items.all()) {
      await item.scrollIntoViewIfNeeded()
      await expect(item).toBeInViewport()
      // Whose words they are stays in view, however far down somebody reads.
      await expect.poll(() => hiddenHeight(whose)).toBeLessThan(1)
    }
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    // It chose nothing, and a press more closes it.
    await page.keyboard.press('Enter')
    await expect(items).toHaveCount(0)
    await close(page)
    await expect(choice(page)).toBeFocused()
  }
  await expect(talk(page).getByText('Hello.')).toBeVisible()
})
