/** The field of a conversation: where it stands, what leads in it, and that one Enter is enough. */
import type { Locator, Page } from '@playwright/test'
import { expectReadable, fits, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { choosePictures, png } from './making-pictures.ts'
import { chooseAbout, field, openTalk, press, strip, talk, write } from './talking.ts'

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
  expect(await topOf(field(page))).toBe(before)
  await chooseAbout(page, 'No product')
  await expect(heading).toHaveText('What should be done?')
  await chooseAbout(page, 'shop')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)

  await write(page, 'Hi')
  await expect(answers(page)).toHaveText('Hello.')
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
