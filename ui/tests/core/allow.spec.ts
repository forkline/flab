// “Allow” counts only once the end of what is asked was in sight, in the card as it is laid out now.

import type { Locator, Page } from '@playwright/test'
import { command, resize } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { askInShop, kinds } from './questions.ts'
import {
  asked,
  asks,
  choose,
  field,
  letItAsk,
  openTalk,
  readAll,
  strip,
  talk,
  write,
} from './talking.ts'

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
  await letItAsk(page)
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toBeVisible()
  return card
}

/**
 * Until the card has looked at what changed last, and its answers have waited for that as long as
 * they do. “No” waits as the others do, and for nothing to have been read, so it shows when the wait
 * is over. From then on, “Allow once” is pale only for what wasn't in sight.
 */
async function still(page: Page, card: Locator) {
  // The page tells the card of a change of size or of a scroll while it draws the next frame.
  await page.evaluate(async () => {
    for (let frames = 0; frames < 3; frames++) await new Promise(requestAnimationFrame)
  })
  await expect(card.getByRole('button', { name: 'No', exact: true })).toHaveAttribute(
    'aria-disabled',
    'false',
  )
}

/** Once nothing moves any more: whether “Allow once” counts, and what of the text is out of sight. */
async function settled(page: Page, card: Locator) {
  await still(page, card)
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
      isAll: (article.querySelector('.end') as HTMLElement).getBoundingClientRect().bottom <= floor,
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

/** The middle of the button, if a mouse can press it there. */
const placeOf = (card: Locator) =>
  once(card).evaluate((button) => {
    const { left, top, width, height } = button.getBoundingClientRect()
    const [x, y] = [left + width / 2, top + height / 2]
    return button.contains(document.elementFromPoint(x, y)) ? { x, y } : undefined
  })

/**
 * A press where the button is. If it isn't in sight, as a screen reader does it: a click of the test
 * would scroll there first, and that is reading.
 */
async function pressThere(page: Page, card: Locator) {
  const place = await placeOf(card)
  if (place) await page.mouse.click(place.x, place.y)
  else await once(card).evaluate((button) => (button as HTMLElement).click())
}

/** Puts the lower edge of a part of the card at the bottom of what scrolls, without a person. */
const bringTo = (card: Locator, edge: string) =>
  card.evaluate((article, edge) => {
    const scroller = article.closest('.above') as HTMLElement
    const { bottom } = (article.querySelector(edge) as HTMLElement).getBoundingClientRect()
    scroller.scrollTop += bottom - Math.min(scroller.getBoundingClientRect().bottom, innerHeight)
  }, edge)

/** The arrow that goes where the card says that there is more to read. */
const arrowOf = async (card: Locator) =>
  (await card.textContent())?.includes('Scroll back to what you passed') ? 'ArrowUp' : 'ArrowDown'

/** Whoever presses now gets nothing, reads to the end, and then it counts. */
async function hasToBeRead(page: Page, card: Locator) {
  const { counts, hidden } = await settled(page, card)
  expect(hidden).not.toEqual([])
  expect(counts).toBe(false)
  await expect(card).toContainText('Scroll to its end to allow it')
  await pressThere(page, card)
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
  for (const [width, height] of [
    [390, 360],
    [390, 300],
    [360, 160],
    [1024, 300],
  ] as const)
    test(`${how} gets to a yes at ${width}x${height}, also below the notice about the browser`, async ({
      page,
      create,
    }) => {
      test.setTimeout(90_000)
      // As a browser that can't keep a tool offline.
      await page.addInitScript(() => {
        const agent = navigator.userAgent.replace(/ FlabApp\/\S+$/, '')
        Object.defineProperty(Navigator.prototype, 'userAgent', { get: () => agent })
        delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
      })
      await page.setViewportSize({ width: 390, height: 640 })
      const card = await ask(page, create, named(lines(3), 40))
      await expect(page.getByRole('note', { name: 'About this browser' })).toBeVisible()
      await page.setViewportSize({ width, height })
      expect((await settled(page, card)).counts).toBe(false)
      await expect(card.getByRole('button', { name: 'No', exact: true })).toHaveAttribute(
        'aria-disabled',
        'false',
      )
      const waits = card.locator('.answers [aria-disabled="true"]')
      if (how === 'the wheel') {
        // In the lowest window, the button is higher than the room that the card has.
        const ratio = height > 160 ? 1 : 0.5
        await expect(async () => {
          // In the lowest window, only a few pixels of the card are in sight at first. There the wheel turns
          // above it, until the page has brought its room into sight. In the others it turns in the card.
          const { x, y } = await card.evaluate((article, isLowest) => {
            const room = (article.closest('.above') as HTMLElement).getBoundingClientRect()
            const page = document.querySelector('.page') as HTMLElement
            const isAtEnd = page.scrollTop >= page.scrollHeight - page.clientHeight - 1
            const isInCard = !isLowest || room.bottom <= innerHeight + 1 || isAtEnd
            const y = isInCard ? room.top + 20 : room.top - 5
            return { x: room.left + 20, y: Math.min(y, innerHeight - 5) }
          }, height <= 160)
          await page.mouse.move(x, y)
          await page.mouse.wheel(0, 30)
          // It scrolls, and a button waits after a move. Somebody looks first, and turns on only then.
          await page.waitForTimeout(700)
          await expect(waits).toHaveCount(0, { timeout: 100 })
          // The text can be read before the buttons are all in sight.
          await expect(once(card)).toBeInViewport({ ratio, timeout: 100 })
        }).toPass({ intervals: [50], timeout: 60_000 })
        // Nothing moves any more, and a button waits after a move.
        await still(page, card)
        await expect(once(card)).toBeInViewport({ ratio })
        expect(await placeOf(card)).toBeTruthy()
        await pressThere(page, card)
      } else {
        const isAt = (name: string) =>
          page.evaluate((name) => document.activeElement?.textContent?.trim() === name, name)
        // On the way there is a tool, and keys from there count only after `Enter` on this line.
        const line = strip(page).getByRole('group', { name: 'State of the conversation' })
        const isOnLine = () => line.evaluate((line) => line === document.activeElement)
        for (let tabs = 0; tabs < 60 && !(await isAt('No')); tabs++) {
          await page.keyboard.press('Tab')
          // The page says so only once the keyboard is in the tool.
          await page.waitForTimeout(100)
          if (await isOnLine()) await page.keyboard.press('Enter')
        }
        expect(await isAt('No')).toBe(true)
        // On the way to the answers, the keyboard passed the text.
        await expect(async () => {
          await page.keyboard.press(await arrowOf(card))
          await expect(waits).toHaveCount(0, { timeout: 700 })
        }).toPass({ intervals: [50], timeout: 45_000 })
        await page.keyboard.press('Tab')
        expect(await isAt('Allow once')).toBe(true)
        // The browser may have scrolled to it, and a button waits after a move.
        await still(page, card)
        await page.keyboard.press('Enter')
      }
      await expect(card).toHaveCount(0)
    })

test('“Allow … here” waits for the end of its rule too', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, asks('cargo test', '.', 'workdir'))
  const here = card.getByRole('button', { name: 'Allow cargo test here' })
  await expect(here).toHaveAttribute('aria-disabled', 'false')
  // So low that the answers come after the text, and the rule is the first of them.
  await page.setViewportSize({ width: 390, height: 200 })
  await still(page, card)
  await bringTo(card, '.end')
  await still(page, card)
  // Otherwise this window would say nothing.
  const below = await card.evaluate((article) => {
    const { bottom } = (article.querySelector('.rule') as HTMLElement).getBoundingClientRect()
    const box = (article.closest('.above') as HTMLElement).getBoundingClientRect()
    return bottom - Math.min(box.bottom, innerHeight)
  })
  expect(below).toBeGreaterThan(2)
  await expect(once(card)).toHaveAttribute('aria-disabled', 'false')
  await expect(here).toHaveAttribute('aria-disabled', 'true')
  await bringTo(card, '.rule')
  await expect(here).toHaveAttribute('aria-disabled', 'false')
  await here.click()
  await expect(card).toHaveCount(0)
})

test('a question of another conversation with the same id begins anew', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1024, height: 640 })
  const bench = await create({
    talk: [
      [asks(lines(60)), 'answered'],
      [asks(`${lines(60)}\necho other`), 'answered'],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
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
      // Back to what was left out and through it, and it counts.
      const waits = card.locator('.answers [aria-disabled="true"]')
      await expect(async () => {
        await page.keyboard.press(await arrowOf(card))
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
const change = (count: number) =>
  tool({
    kind: 'edit',
    locations: [{ path: '/copy/a.ts' }],
    rawInput: { filePath: '/copy/a.ts' },
    content: [{ type: 'diff', path: '/copy/a.ts', oldText: '', newText: `${lines(count)}\n` }],
  })
for (const [what, step] of [
  ['a long sentence of the engine', named('git push', 60)],
  ['a command', named(lines(5), 0)],
  ['fields', tool({ rawInput: { to: 'a@example.org', text: 'Hello', copy: 'b@example.org' } })],
  ['a change of a file', change(5)],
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

for (const [what, last, step] of kinds)
  test(`at no height “Allow once” counts before all is in sight: ${what}`, async ({
    page,
    create,
  }) => {
    test.setTimeout(120_000)
    await page.setViewportSize({ width: 390, height: 640 })
    const { card } = await askInShop(page, create, step)
    await expect(card).toContainText(last)
    const wrong: object[] = []
    const answers = new Set<boolean>()
    for (let height = 360; height <= 1000; height += 20) {
      await page.setViewportSize({ width: 390, height })
      await page.reload()
      await expect(card).toBeVisible()
      const { counts, hidden, isAll } = await settled(page, card)
      answers.add(counts)
      // It counts as soon as all is there, too: the line about scrolling hides no end.
      if (counts ? hidden.length > 0 : isAll) wrong.push({ height, counts, hidden })
    }
    expect(wrong).toEqual([])
    // Otherwise these heights would say nothing.
    expect([...answers].sort()).toEqual([false, true])
  })

/** Notes in each frame which lines of the text were in sight, until “Allow once” counts. */
const watchLines = (card: Locator) =>
  card.evaluate((article) => {
    const bar = article.querySelector('.answers') as HTMLElement
    const scroller = article.closest('.above') as HTMLElement
    const button = [...article.querySelectorAll('button')].find(
      ({ textContent }) => textContent?.trim() === 'Allow once',
    )
    const texts: Text[] = []
    const walk = (parent: Node) => {
      for (const node of parent.childNodes) {
        if (node === bar) continue
        if (node instanceof Element) walk(node.shadowRoot ?? node)
        if (!(node instanceof Text) || !node.data.trim()) continue
        texts.push(node)
      }
    }
    walk(article)
    const seen = new Map<Text, Set<number>>()
    const kept = window as unknown as { unread?: string[] }
    const look = () => {
      const box = scroller.getBoundingClientRect()
      const floor = Math.min(box.bottom, bar.getBoundingClientRect().top, innerHeight)
      const unread: string[] = []
      for (const text of texts) {
        const range = document.createRange()
        range.selectNodeContents(text)
        const rows = [...range.getClientRects()]
        const mine = seen.get(text) ?? new Set()
        rows.forEach(({ top, bottom }, at) => {
          if (top >= Math.max(box.top, 0) - 1 && bottom <= floor + 1) mine.add(at)
        })
        seen.set(text, mine)
        const isDrawn =
          (text.parentElement?.offsetWidth ?? 0) > 1 &&
          rows.some(({ width, height }) => width > 1 && height > 1)
        // The card says these in another way and doesn't draw them: the file, which stands above its
        // change, the place by its numbers, and a label in the question. The list of files isn't there for
        // a question, and where nobody knows the place in the file, it says so and has no numbers. If one
        // of them is drawn, it has to be read as all others.
        const isSaid = text.parentElement?.closest(
          '.row.file, .row.hunk, .command > .quiet, nav[hidden], .unnumbered .flab-line-number',
        )
        if (!isDrawn && isSaid) continue
        if (!isDrawn || mine.size < rows.length) unread.push(text.data.trim())
      }
      if (button?.ariaDisabled === 'true') requestAnimationFrame(look)
      else kept.unread = unread
    }
    look()
  })

for (const width of [320, 390, 1280])
  for (const [what, last, step] of kinds)
    test(`every line was in sight once “Allow once” counts, and nothing is folded, at ${width} px: ${what}`, async ({
      page,
      create,
    }) => {
      await page.setViewportSize({ width, height: 640 })
      const { card } = await askInShop(page, create, step)
      await expect(card).toContainText(last)
      // So low that it has to be scrolled.
      await resize(page, { width, height: 380 })
      const { counts, hidden } = await settled(page, card)
      if (counts) expect(hidden).toEqual([])
      // With a part of a pixel left to scroll, the wheel at its end doesn't get to the page.
      expect(await card.evaluate((article) => article.getBoundingClientRect().height % 1)).toBe(0)
      await watchLines(card)
      await readAll(page)
      const unread = await page.waitForFunction(
        () => (window as unknown as { unread?: string[] }).unread,
      )
      expect(await unread.jsonValue()).toEqual([])
      // Nothing is cut, scrolls on its own or opens with a press.
      const cut = await card.evaluate((article) => {
        const cut: string[] = []
        const walk = (parent: Element | ShadowRoot) => {
          for (const one of parent.children) {
            const { overflowX, overflowY, textOverflow, webkitLineClamp } = getComputedStyle(one)
            const isCut =
              (overflowX !== 'visible' && one.scrollWidth > one.clientWidth + 1) ||
              (overflowY !== 'visible' && one.scrollHeight > one.clientHeight + 1)
            const isOnlyName = (one as HTMLElement).offsetWidth <= 1
            if ((isCut && !isOnlyName) || one.matches('details, summary'))
              cut.push(`${one.tagName}.${one.className}`)
            if (textOverflow === 'ellipsis' && one.scrollWidth > one.clientWidth + 1)
              cut.push(`… ${one.className}`)
            if (!['none', ''].includes(webkitLineClamp)) cut.push(`lines ${one.className}`)
            walk(one.shadowRoot ?? one)
          }
        }
        walk(article)
        return cut
      })
      expect(cut).toEqual([])
      await once(card).click()
      await expect(card).toHaveCount(0)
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

/** Scrolls the page and the card by so much, without a person. */
const scrollBoth = (card: Locator, by: number) =>
  card.evaluate((article, by) => {
    for (const scroller of [document.querySelector('.page'), article.closest('.above')])
      scroller?.scrollBy({ top: by, behavior: 'instant' })
  }, by)

for (const what of ['a text that changes', 'the next question'] as const)
  test(`${what} is read from its start, also if the page is scrolled past that`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width: 390, height: 640 })
    const step = named(lines(12), 0)
    const bench = await create({ talk: [[step, 'answered', step, 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run it')
    await asked(bench)
    const card = strip(page).getByRole('article')
    await expect(card).toBeVisible()
    // A page that is higher than the window, so that it has to be scrolled to get to the answers.
    await page.evaluate(() => {
      const [outer, inner] = ['.page', '.flab'].map(
        (one) => document.querySelector(one) as HTMLElement,
      )
      if (outer) outer.style.overflowY = 'auto'
      if (inner) inner.style.cssText = 'flex: none; height: 1200px'
    })
    await resize(page, { width: 390, height: 420 })
    await scrollBoth(card, 5_000)
    // The press on “No” below would count for nothing before.
    await still(page, card)
    if (what === 'a text that changes')
      await card.locator('.command pre').evaluate((command) => {
        const first = command.firstChild as Text
        first.data = first.data.replace('echo 1', 'echo 9')
      })
    else {
      const before = await card.getAttribute('aria-labelledby')
      await card
        .getByRole('button', { name: 'No', exact: true })
        .evaluate((no) => (no as HTMLElement).click())
      await expect(card).not.toHaveAttribute('aria-labelledby', before ?? '')
    }
    const { counts } = await settled(page, card)
    // Otherwise this window would say nothing.
    const top = await card
      .locator('pre')
      .first()
      .evaluate((pre) => pre.getBoundingClientRect().top)
    expect(top).toBeLessThan(-12)
    expect(counts).toBe(false)
    await expect(card).toContainText('Scroll back to what you passed to allow it')
    // Whoever goes back to its start and through it gets to a yes.
    await scrollBoth(card, -5_000)
    await expect(once(card)).toHaveAttribute('aria-disabled', 'true')
    await expect(async () => {
      await scrollBoth(card, 20)
      await expect(once(card)).toHaveAttribute('aria-disabled', 'false', { timeout: 100 })
    }).toPass({ intervals: [50], timeout: 30_000 })
  })

test('a rule that is higher than its room is read from its start, too', async ({
  page,
  create,
}) => {
  const host = `${Array.from({ length: 5 }, (_, at) => `${'abcdefghi-'.repeat(4)}${at}`).join('.')}.example`
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, {
    request: {
      toolCallId: '1',
      name: 'webfetch',
      kind: 'fetch',
      title: 'Read a page',
      rawInput: { url: `https://${host}/`, prompt: 'What does it say?' },
    },
  })
  await resize(page, { width: 360, height: 200 })
  await still(page, card)
  const { rule, room } = await card.evaluate((article) => ({
    rule: article.querySelector<HTMLElement>('.rule')?.offsetHeight ?? 0,
    room: article.closest('.above')?.clientHeight ?? 0,
  }))
  expect(rule).toBeGreaterThan(room)
  const here = card.locator('.main')
  // Every place of the rule that was in sight, from a frame to the next.
  await card.evaluate((article) => {
    const rule = article.querySelector('.rule') as HTMLElement
    const scroller = article.closest('.above') as HTMLElement
    const note = () => {
      const { top } = rule.getBoundingClientRect()
      const box = scroller.getBoundingClientRect()
      if (top >= Math.max(box.top, 0) - 1 && top < Math.min(box.bottom, innerHeight) - 12)
        rule.dataset.start = 'seen'
      requestAnimationFrame(note)
    }
    note()
  })
  // The text was read, and the rule after it wasn't.
  await bringTo(card, '.end')
  await expect(once(card)).toHaveAttribute('aria-disabled', 'false')
  await expect(here).toHaveAttribute('aria-disabled', 'true')
  await card
    .locator('h3')
    .evaluate((title) => (title as HTMLElement).focus({ preventScroll: true }))
  for (let times = 0; times < 3; times++) {
    await page.keyboard.press('Tab')
    await page.waitForTimeout(500)
  }
  const start = card.locator('.rule[data-start="seen"]')
  await expect(start).toHaveCount(0)
  await expect(here).toHaveAttribute('aria-disabled', 'true')
  // Back to its start, and through it.
  await expect(async () => {
    await page.keyboard.press('ArrowUp')
    await expect(start).toHaveCount(1, { timeout: 100 })
  }).toPass({ intervals: [20], timeout: 30_000 })
  await expect(async () => {
    await page.keyboard.press('ArrowDown')
    await expect(here).toHaveAttribute('aria-disabled', 'false', { timeout: 100 })
  }).toPass({ intervals: [20], timeout: 30_000 })
})

test('an engine that goes on doesn’t take back what somebody has read', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const goesOn = Array.from({ length: 60 }, (_, at) => [
    { run: 'sleep 0.4' },
    { say: `Part ${at}` },
  ])
  const bench = await create({ talk: [[change(40), ...goesOn.flat(), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toBeVisible()
  await readAll(page)
  // What the engine says is in the tool above the card.
  const parts = async () =>
    (await talk(page).locator('body').textContent())?.match(/Part \d/g)?.length ?? 0
  const before = await parts()
  const looks = await card.evaluate(async (article) => {
    const scroller = article.closest('.above') as HTMLElement
    const button = [...article.querySelectorAll('button')].find(
      ({ textContent }) => textContent?.trim() === 'Allow once',
    )
    const first = article.querySelector('.change')?.firstElementChild
    const looks = new Set<string>()
    const start = performance.now()
    while (performance.now() - start < 5_000) {
      const isSame = article.querySelector('.change')?.firstElementChild === first
      looks.add(`${button?.ariaDisabled} ${Math.round(scroller.scrollTop)} ${isSame}`)
      await new Promise(requestAnimationFrame)
    }
    return [...looks]
  })
  // It said something meanwhile.
  expect((await parts()) - before).toBeGreaterThan(3)
  expect(looks).toHaveLength(1)
  expect(looks[0]).toMatch(/^false .* true$/)
})

test('a space bar that is held until it repeats counts when it is let go', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const card = await ask(page, create, named(lines(4), 0))
  expect(await settled(page, card)).toMatchObject({ counts: true, hidden: [] })
  await once(card).focus()
  for (let times = 0; times < 5; times++) {
    await page.keyboard.down('Space')
    await page.waitForTimeout(times ? 40 : 500)
  }
  await expect(card).toBeVisible()
  await page.keyboard.up('Space')
  await expect(card).toHaveCount(0)
})

for (const what of ['a finger that scrolled', 'a key'] as const)
  test(`${what} says nothing about the next press`, async ({ page, create }) => {
    await page.setViewportSize({ width: 390, height: 640 })
    const card = await ask(page, create, named(lines(60), 0))
    expect((await settled(page, card)).counts).toBe(false)
    if (what === 'a key') {
      await card.locator('h3').focus()
      await page.keyboard.press('Shift')
      await page.keyboard.press('Space')
    } else
      await card.locator('h3').evaluate((title) => {
        for (const type of ['pointerdown', 'pointercancel'])
          title.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'touch' }))
      })
    await readAll(page)
    expect((await settled(page, card)).counts).toBe(true)
    // As a screen reader does it, without a pointer or a key.
    await once(card).evaluate((button) => (button as HTMLElement).click())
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
