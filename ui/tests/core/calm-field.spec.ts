/** The field of a conversation: where it stands, what leads in it, and that one Enter is enough. */
import type { Locator, Page } from '@playwright/test'
import { untilItCounts } from '../flab.ts'
import { expectReadable, fits, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { choosePictures, png } from './making-pictures.ts'
import { askInShop, edit, file } from './questions.ts'
import { withModels } from './setup-states.ts'
import {
  asked,
  chooseAbout,
  ended,
  field,
  menu,
  openChoice,
  openTalk,
  press,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'

const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer/ })
const topOf = (one: Locator) => one.evaluate((it) => it.getBoundingClientRect().top)

/** It has the colour for the one thing that leads. */
const leads = (one: Locator, isSo = true) =>
  expect
    .poll(() =>
      one.evaluate((it) => {
        const other = document.createElement('i')
        other.style.background = 'var(--flab-accent-fill)'
        it.append(other)
        const accent = getComputedStyle(other).backgroundColor
        other.remove()
        return getComputedStyle(it).backgroundColor === accent
      }),
    )
    .toBe(isSo)

test('a new conversation begins in the middle, and goes down with the first message', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]], products: ['cart', 'shop'] })
  await bench.serve()
  await openTalk(page, bench)
  const heading = strip(page).getByRole('heading')
  await expect(heading).toHaveText(/^What should be done/)
  const high = page.viewportSize()?.height ?? 0
  const before = await topOf(field(page))
  expect(before).toBeGreaterThan(high * 0.35)
  expect(before).toBeLessThan(high * 0.6)
  expect(before - (await topOf(heading))).toBeLessThan(90)

  // The product in it is the button that changes it, and nothing moves.
  await chooseAbout(page, 'cart')
  await expect(heading).toHaveText('What should be done in cart?')
  expect(await topOf(field(page))).toBeCloseTo(before, 0)
  await chooseAbout(page, 'No product')
  await expect(heading).toHaveText('What should be done?')
  await chooseAbout(page, 'shop')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)

  await write(page, 'Hi')
  await expect(wordsOf(answers(page))).toHaveText('Hello.')
  await expect(heading).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await expect.poll(() => topOf(field(page))).toBeGreaterThan(high * 0.75)
})

test('“Send” has its colour only when there is something to send', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'takes_pictures' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const send = press(page, 'Send')
  await leads(send, false)
  await field(page).fill('Hi')
  await leads(send)
  await field(page).fill('')
  await leads(send, false)
  // A picture alone is enough.
  await choosePictures(page, [png('one.png', 20, 20)])
  await leads(send)
})

test('a long text leaves what is below the field in sight', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const bench = await create({ talk: [], products: ['shop'] })
  await bench.serve()
  await openTalk(page, bench)
  const where = strip(page).getByText(/^In a private copy/)
  await expect(where).toBeInViewport({ ratio: 1 })
  await field(page).fill('One line\n'.repeat(12))
  await expect(where).toBeInViewport({ ratio: 1 })
  await expect(strip(page).getByRole('heading')).toBeInViewport({ ratio: 1 })
  expect(await sticksOut(page)).toEqual(fits)
})

test('what changed is said quietly, and the way to a commit stands only above', async ({
  page,
  create,
}) => {
  const two: Step = { run: "echo a > one.txt; printf 'a\\nb\\n' > two.txt" }
  const bench = await create({
    talk: [
      [two, { say: 'Done.' }],
      [{ say: 'I look.' }, 'until_cancelled'],
    ],
    products: ['shop'],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Add two files')
  await expect(strip(page).getByText('2 files changed')).toBeVisible()
  await expect(strip(page).getByRole('button', { name: /Commit/ })).toHaveCount(0)
  await write(page, 'Look at them')
  await expect(press(page, 'Stop')).toBeVisible()
  const words = strip(page).getByText('2 files changed')
  await expect(words).toBeVisible()
  const colours = await words.evaluate((one) => {
    const quiet = document.createElement('i')
    quiet.style.color = 'var(--flab-text-quiet)'
    one.parentElement?.append(quiet)
    const found = [getComputedStyle(one).color, getComputedStyle(quiet).color]
    quiet.remove()
    return found
  })
  expect(colours[0]).toBe(colours[1])
  await press(page, 'Stop').click()
  await ended(bench, 2)
})

test('a question about one file names it, and says its rule without taking much of the window', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const { card } = await askInShop(page, create, (bench) =>
    edit(bench.path('shop/src/receipt.ts'), file, file.replace('line 41', 'line 41, rounded'), {
      old_string: 'line 41',
      new_string: 'line 41, rounded',
    }),
  )
  await expect(card).toHaveAccessibleName(/^May .+ change src\/receipt\.ts\?$/)
  // What a yes for the conversation covers is in sight and is the description of its button.
  const rule = card.getByText(/for all agents of this conversation/)
  await expect(rule).toBeInViewport({ ratio: 1 })
  const here = card.getByRole('button', { name: /^Allow .+ here$/ })
  await expect(here).toHaveAccessibleDescription((await rule.innerText()).trim())
  await expect(here).toHaveAttribute('aria-disabled', 'false')
  const high = await card.evaluate((it) => it.getBoundingClientRect().height)
  expect(high).toBeLessThan(220)
  expect(await sticksOut(page)).toEqual(fits)
})

test('words that are pasted right after a press into the field go with Enter', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }], [{ say: 'Three.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hi')
  await expect(wordsOf(answers(page))).toHaveText(['One.'])
  const paste = (text: string) =>
    field(page).evaluate((it, text) => {
      it.focus()
      document.execCommand('insertText', false, text)
    }, text)
  // As somebody does who copies a passage.
  await answers(page).click()
  await page.waitForTimeout(700)
  await field(page).click()
  await paste('Again')
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveValue('')
  await expect(wordsOf(answers(page))).toHaveText(['One.', 'Two.'])

  // Without a word since the press, Enter may have been meant for the tool.
  await field(page).fill('Not yet')
  await answers(page).first().click()
  await page.waitForTimeout(700)
  await field(page).click()
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveValue('Not yet')
})

test('“Stop” is in the place of “Send” while nothing is typed, and “Go on” is one press', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [['until_cancelled'], [{ say: 'Further.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const placeOf = (name: string) =>
    press(page, name).evaluate((it) => it.getBoundingClientRect().right)
  await write(page, 'Begin')
  await expect(press(page, 'Stop')).toBeVisible()
  await expect(press(page, 'Send')).toHaveCount(0)
  await untilItCounts(press(page, 'Stop'))
  const last = await placeOf('Stop')
  await field(page).fill('More')
  await expect(press(page, 'Send')).toBeVisible()
  expect(await placeOf('Send')).toBe(last)
  expect(await placeOf('Stop')).toBeLessThan(last)
  await field(page).fill('')
  // It waits at its new place, so a second click on “Send” ends nothing.
  await expect(press(page, 'Stop')).toHaveAttribute('aria-disabled', 'true')
  await untilItCounts(press(page, 'Stop'))
  await press(page, 'Stop').click()
  const again = press(page, 'Go on')
  await untilItCounts(again)
  // Who stops something and looks at it can go on from there, also in a page that was loaded again.
  await page.reload()
  await untilItCounts(again)
  await field(page).fill('x')
  await expect(again).toHaveCount(0)
  await field(page).fill('')
  await untilItCounts(again)
  await again.click()
  await expect(wordsOf(answers(page).last())).toHaveText('Further.')
  await expect(talk(page).getByText('Go on', { exact: true })).toBeVisible()
  await expect(again).toHaveCount(0)
})

test('the choices of a question have keys, which are beside them', async ({ page, create }) => {
  const what = 'How should half a cent be rounded?'
  const choices = { type: 'string', description: what, enum: ['Up', 'Down', 'Even'] }
  const ask = { question: [what, { q0: choices }] } satisfies Step
  const bench = await create({ talk: [[ask, 'answered']] })
  // One that the person gave away stays with what they gave it to.
  bench.changeSettings({ keys: { commands: 'Alt+1' } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Ask me')
  await asked(bench)
  const [up, down, even] = ['Up', 'Down', 'Even'].map((name) =>
    strip(page).getByRole('radio', { name, exact: true }),
  ) as [Locator, Locator, Locator]
  await expect(up).not.toHaveAttribute('aria-keyshortcuts')
  await expect(down).toHaveAttribute('aria-keyshortcuts', 'Alt+2')
  await expect(strip(page).getByText('Alt+3')).toBeVisible()
  await untilItCounts(press(page, 'Answer'))
  await page.keyboard.press('Alt+3')
  await expect(even).toBeChecked()
  await page.keyboard.press('Alt+2')
  await expect(down).toBeChecked()
  await expect(down).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(talk(page).getByText('"q0":"Down"')).toBeVisible()
  await ended(bench, 1)
})

test('with several engines, each is one line, and six models are in sight', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  const engines = {
    opencode: withModels(bench, 'opencode', []),
    other: withModels(bench, 'other', []),
    mine: ['/nowhere/engine'],
  }
  bench.changeSettings({ engines, tool_maker: undefined })
  await bench.serve()
  await openTalk(page, bench)
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /^Ask .* for its models$/ })
    .click()
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
  const why = menu(page).getByRole('button', { name: /^Not installed: / })
  await expect(why).toBeVisible()
  const lines = menu(page).getByRole('radio')
  await expect(lines).toHaveCount(3)
  for (const one of await lines.all())
    expect((await one.locator('..').boundingBox())?.height).toBeLessThanOrEqual(36)
  const inSight = () =>
    menu(page)
      .getByRole('option')
      .evaluateAll((all) => {
        const list = all[0]?.closest('[role=listbox]')?.getBoundingClientRect()
        return all.filter((one) => {
          const { top, bottom } = one.getBoundingClientRect()
          return list && top >= list.top - 1 && bottom <= list.bottom + 1
        }).length
      })
  await expect.poll(inSight).toBeGreaterThanOrEqual(6)
})
