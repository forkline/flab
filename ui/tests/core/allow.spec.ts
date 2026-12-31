// “Allow” counts only once the end of what is asked was in sight, in the card as it is laid out now.

import type { Locator, Page } from '@playwright/test'
import { command, resize } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asked, asks, choose, field, openTalk, readAll, strip, write } from './talking.ts'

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
    // Every line of the text, also of the engine's own sentence and of a change.
    const hidden: string[] = []
    const walk = (parent: Node) => {
      for (const node of parent.childNodes) {
        if (node === bar) continue
        if (node instanceof Element) walk(node.shadowRoot ?? node)
        if (!(node instanceof Text) || !node.data.trim()) continue
        const range = document.createRange()
        range.selectNodeContents(node)
        // Words that are only for a screen reader are in a box of one pixel.
        const isDrawn = (node.parentElement?.offsetWidth ?? 0) > 1
        if (isDrawn && [...range.getClientRects()].some(({ bottom }) => bottom > floor + 1))
          hidden.push(node.data)
      }
    }
    walk(article)
    const once = [...article.querySelectorAll('button')].find(
      ({ textContent }) => textContent?.trim() === 'Allow once',
    )
    return {
      counts: once?.ariaDisabled !== 'true',
      hidden,
      answers: bar.offsetHeight,
      text: Math.round(
        (article.querySelector('.end') as HTMLElement).getBoundingClientRect().top -
          article.getBoundingClientRect().top,
      ),
    }
  })
}

const once = (card: Locator) => card.getByRole('button', { name: 'Allow once' })
/** Such as the name of the agent that asks, which can come later. */
const grow = (card: Locator) =>
  card.locator('h3 b').evaluate((name) => name.append(' and more'.repeat(80)))
const shrink = (card: Locator) => card.locator('h3 b').evaluate((name) => name.lastChild?.remove())

/** Whoever presses now gets nothing, reads to the end, and then it counts. */
async function hasToBeRead(page: Page, card: Locator) {
  const { counts, hidden } = await settled(page, card)
  expect(hidden).not.toEqual([])
  expect(counts).toBe(false)
  await expect(card).toContainText('Scroll to its end to allow it')
  await once(card).click({ force: true })
  await page.waitForTimeout(800)
  await expect(card).toBeVisible()
  await expect(once(card)).toHaveAttribute('aria-disabled', 'true')
  await readAll(page)
  await once(card).click()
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
  await grow(card)
  await hasToBeRead(page, card)
})

test('a question that grows after it was read to its end begins again', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(60), 0))
  await readAll(page)
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await grow(card)
  await expect(card.locator('h3')).toBeInViewport()
  await hasToBeRead(page, card)
})

test('a text that changes and stays as long is read again', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(60), 0))
  await readAll(page)
  const { text } = await settled(page, card)
  await card.locator('.command pre').evaluate((command) => {
    const first = command.firstChild as Text
    first.data = first.data.replace('echo 1', 'echo 9')
  })
  expect(await settled(page, card)).toMatchObject({ text, counts: false })
  await hasToBeRead(page, card)
})

test('a press in the moment in which the end comes into place doesn’t count', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(60), 0))
  expect((await settled(page, card)).counts).toBe(false)
  for (const isAtOnce of [true, false]) {
    // All in one go, so the page draws nothing in between.
    await once(card).evaluate((button, isAtOnce) => {
      const scroller = button.closest('.above') as HTMLElement
      scroller.scrollTop = scroller.scrollHeight
      if (!isAtOnce) button.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
      ;(button as HTMLElement).click()
    }, isAtOnce)
    expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
    // Back to where it doesn't count, for the other kind of press.
    if (isAtOnce) {
      await grow(card)
      expect((await settled(page, card)).counts).toBe(false)
    }
  }
  await once(card).click()
  await expect(card).toHaveCount(0)
})

for (const how of ['the wheel', 'the keyboard alone'] as const)
  for (const height of [360, 330, 300])
    test(`${how} gets to a yes at 390x${height}, also with a notice on the page`, async ({
      page,
      create,
    }) => {
      test.setTimeout(90_000)
      await page.setViewportSize({ width: 390, height: 640 })
      const card = await ask(page, create, named(lines(3), 40))
      // As high as the one that some browsers get above the page.
      await page.evaluate(() => {
        const notice = document.createElement('div')
        notice.style.cssText = 'flex: none; height: 130px'
        const main = document.querySelector('main') as HTMLElement
        main.before(notice)
      })
      await page.setViewportSize({ width: 390, height })
      expect((await settled(page, card)).counts).toBe(false)
      await expect(card.getByRole('button', { name: 'No', exact: true })).toHaveAttribute(
        'aria-disabled',
        'false',
      )
      const waits = card.locator('.answers [aria-disabled="true"]')
      if (how === 'the wheel') {
        await card.hover({ position: { x: 20, y: 5 } })
        await expect(async () => {
          await page.mouse.wheel(0, 40)
          await expect(waits).toHaveCount(0, { timeout: 700 })
        }).toPass({ intervals: [50], timeout: 45_000 })
        await once(card).click()
      } else {
        const isAt = (name: string) =>
          page.evaluate((name) => document.activeElement?.textContent?.trim() === name, name)
        for (let tabs = 0; tabs < 60 && !(await isAt('No')); tabs++)
          await page.keyboard.press('Tab')
        expect(await isAt('No')).toBe(true)
        // The answers can be where the end isn't in sight, and the arrows go back to it.
        await expect(async () => {
          await page.keyboard.press('ArrowUp')
          await expect(waits).toHaveCount(0, { timeout: 700 })
        }).toPass({ intervals: [50], timeout: 45_000 })
        await page.keyboard.press('Tab')
        expect(await isAt('Allow once')).toBe(true)
        // The browser may have scrolled to it, and a button waits after a move.
        await page.waitForTimeout(800)
        await page.keyboard.press('Enter')
      }
      await expect(card).toHaveCount(0)
    })

test('“Allow … here” waits for the end of its rule too', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, asks('cargo test', '.'))
  const here = card.getByRole('button', { name: 'Allow cargo test here' })
  await expect(here).toHaveAttribute('aria-disabled', 'false')
  // So low that the answers come after the text, and the rule is the first of them.
  await page.setViewportSize({ width: 390, height: 340 })
  await page.waitForTimeout(800)
  const to = (edge: string) =>
    card.evaluate((article, edge) => {
      const scroller = article.closest('.above') as HTMLElement
      const { bottom } = (article.querySelector(edge) as HTMLElement).getBoundingClientRect()
      scroller.scrollTop += bottom - Math.min(scroller.getBoundingClientRect().bottom, innerHeight)
    }, edge)
  await to('.end')
  await page.waitForTimeout(800)
  await expect(once(card)).toHaveAttribute('aria-disabled', 'false')
  await expect(here).toHaveAttribute('aria-disabled', 'true')
  await to('.rule')
  await expect(here).toHaveAttribute('aria-disabled', 'false')
  await here.click()
  await expect(card).toHaveCount(0)
})

test('a question of another conversation with the same id begins anew', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const bench = await create({
    talk: [
      [asks(lines(60)), 'answered'],
      [asks(`${lines(60)}\necho other`), 'answered'],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'One')
  const card = strip(page).getByRole('article')
  await expect(card).toContainText('echo 60')
  await command(page, 'New conversation')
  await write(page, 'Two')
  await expect(card).toContainText('echo other')
  await readAll(page)
  expect((await settled(page, card)).counts).toBe(true)
  await choose(page, 'One')
  await expect(card).not.toContainText('echo other')
  expect((await settled(page, card)).counts).toBe(false)
  await expect(card).toContainText('Scroll to its end to allow it')
})

for (const [where, height] of [
  ['below the text in sight', 640],
  ['after the text', 330],
] as const)
  for (const key of ['Tab', 'Shift+Tab'] as const)
    test(`${key} past the text doesn’t read it, with the answers ${where}`, async ({
      page,
      create,
    }) => {
      test.setTimeout(90_000)
      await page.setViewportSize({ width: 390, height: 640 })
      const card = await ask(page, create, named(lines(40), 0))
      await page.setViewportSize({ width: 390, height })
      expect((await settled(page, card)).counts).toBe(false)
      if (key === 'Tab') await card.locator('h3').focus()
      // The first thing below the card, so that the answers are before it.
      else await field(page).evaluate((field) => field.focus({ preventScroll: true }))
      const isIn = () =>
        card.evaluate((article) =>
          Boolean(
            document.activeElement?.closest('.answers') && article.contains(document.activeElement),
          ),
        )
      for (let times = 0; times < 5 && !(await isIn()); times++) await page.keyboard.press(key)
      expect(await isIn()).toBe(true)
      expect((await settled(page, card)).counts).toBe(false)
      await expect(card).toContainText(/Scroll (back to what you passed|to its end) to allow it/)
      // Through what was left out, and it counts. A browser can leave the text where it is.
      const isBelow = (await card.textContent())?.includes('Scroll back to what you passed')
      const waits = card.locator('.answers [aria-disabled="true"]')
      await expect(async () => {
        await page.keyboard.press(isBelow ? 'ArrowUp' : 'ArrowDown')
        await expect(waits).toHaveCount(0, { timeout: 100 })
      }).toPass({ intervals: [20], timeout: 60_000 })
      await once(card).focus()
      expect((await settled(page, card)).counts).toBe(true)
      await page.keyboard.press('Enter')
      await expect(card).toHaveCount(0)
    })

test('larger letters ask for the end again', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await card.evaluate((article) => {
    for (const text of article.querySelectorAll<HTMLElement>('h3, pre'))
      text.style.fontSize = '44px'
  })
  await hasToBeRead(page, card)
})

test('zooming in with two fingers asks for the end again', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName !== 'chromium', 'Only here can a test zoom like that.')
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  expect((await settled(page, card)).counts).toBe(true)
  const browser = await page.context().newCDPSession(page)
  await browser.send('Emulation.setPageScaleFactor', { pageScaleFactor: 3 })
  await expect.poll(() => page.evaluate(() => visualViewport?.scale)).toBe(3)
  expect((await settled(page, card)).counts).toBe(false)
  await browser.send('Emulation.setPageScaleFactor', { pageScaleFactor: 1 })
  expect((await settled(page, card)).counts).toBe(true)
})

// What stands last in the card: the end of any of them has to be in sight.
const tool = (more: object): Step => ({
  request: { toolCallId: '1', name: 'send', kind: 'other', title: '', ...more },
})
for (const [what, step] of [
  ['a long sentence of the engine', named('git push', 60)],
  ['a command', named(lines(5), 0)],
  ['fields', tool({ rawInput: { to: 'a@example.org', text: 'Hello', copy: 'b@example.org' } })],
  [
    'a change of a file',
    tool({
      kind: 'edit',
      locations: [{ path: '/copy/a.ts' }],
      rawInput: { filePath: '/copy/a.ts' },
      content: [{ type: 'diff', path: '/copy/a.ts', oldText: '', newText: `${lines(5)}\n` }],
    }),
  ],
] as const)
  test(`at no height “Allow once” counts before all is in sight: ${what}`, async ({
    page,
    create,
  }) => {
    test.setTimeout(120_000)
    await page.setViewportSize({ width: 390, height: 640 })
    const card = await ask(page, create, step)
    const wrong: object[] = []
    const answers = new Set<boolean>()
    for (let height = 360; height <= 760; height += 16) {
      await page.setViewportSize({ width: 390, height })
      await page.reload()
      await expect(card).toBeVisible()
      const { counts, hidden } = await settled(page, card)
      answers.add(counts)
      if (counts && hidden.length > 0) wrong.push({ height, hidden })
    }
    expect(wrong).toEqual([])
    // Otherwise these heights would say nothing.
    expect([...answers].sort()).toEqual([false, true])
  })

for (const how of ['the mouse', 'the space bar'] as const)
  test(`a press with ${how} counts only if nothing changed while it was held`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width: 390, height: 640 })
    const card = await ask(page, create, named(lines(4), 0))
    expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
    async function down() {
      if (how === 'the mouse') {
        await once(card).hover({ force: true })
        await page.mouse.down()
      } else {
        await once(card).focus()
        await page.keyboard.down('Space')
      }
    }
    const up = () => (how === 'the mouse' ? page.mouse.up() : page.keyboard.up('Space'))
    // All was in sight at its start, and not at its end.
    await down()
    await grow(card)
    expect((await settled(page, card)).hidden).not.toEqual([])
    await up()
    expect((await settled(page, card)).counts).toBe(false)
    // All is in sight at its end, and wasn't at its start.
    await down()
    await shrink(card)
    expect((await settled(page, card)).hidden).toEqual([])
    await up()
    expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
    // A person holds a button for a moment, and that counts.
    await down()
    await page.waitForTimeout(300)
    await up()
    await expect(card).toHaveCount(0)
  })

test('Enter that is held from before never counts', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  await grow(card)
  expect((await settled(page, card)).counts).toBe(false)
  await once(card).focus()
  await page.keyboard.down('Enter')
  await shrink(card)
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  // Without letting go, so these are repeats.
  for (let times = 0; times < 3; times++) await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await page.keyboard.press('Enter')
  await expect(card).toHaveCount(0)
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
