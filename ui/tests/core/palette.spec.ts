/** Conversations in the palette: below the commands, found by their words, and never in the way. */
import type { Locator, Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut, unseen } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { endedTurns, idOfMaking, openMaking, send, talked } from './making.ts'
import { more, openTalk, rowOf, status, strip, talk, write } from './talking.ts'

const palette = (page: Page) => page.getByRole('dialog', { name: 'Commands' })
const option = (page: Page, name: string | RegExp) => palette(page).getByRole('option', { name })
const talks = (page: Page) =>
  palette(page).getByRole('group', { name: 'Conversations' }).getByRole('option')
const says = (page: Page) => palette(page).getByRole('status')
const heading = (page: Page, name: string) =>
  slot(page, 'Conversation').getByRole('heading', { name, exact: true })

async function type(page: Page, words: string) {
  await page.keyboard.press('Control+k')
  await expect(palette(page)).toBeVisible()
  await page.keyboard.type(words)
}

/**
 * How many pixels of its height nobody can see. WebKit takes the part of a list in view in whole
 * pixels, and a list with lines of text can end between two. So its last row can miss less than one.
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

/** Holds back what the search for these words answers until it is let go. */
async function hold(page: Page, words: string) {
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  const url = (url: URL) =>
    url.pathname.endsWith('/conversations/search') && url.searchParams.get('text') === words
  await page.route(url, async (route) => {
    await held
    await route.continue()
  })
  return release
}

/** The script of the engine goes on from one conversation to the next, a turn for each. */
const done = (times: number): Turns => Array.from({ length: times }, () => [{ say: 'Done' }])

/** Each is there and has its title before the next one is begun, so the last is the newest. */
async function begin(bench: Bench, ...messages: string[]) {
  for (const message of messages) await bench.talk(message)
  const titles = async () =>
    (await bench.flab('conversations')).conversations.map(({ title }: { title: string }) => title)
  await expect.poll(titles).toEqual(expect.arrayContaining(messages))
}

test('the keyboard opens an old conversation by a word that is only in its first message', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(5) })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Count the walruses')
  await expect(status(page)).toContainText('It’s your turn.')
  await more(page, 'Rename…')
  await page.getByRole('textbox', { name: 'Title' }).fill('A day at the zoo')
  await page.keyboard.press('Enter')
  await expect(heading(page, 'A day at the zoo')).toBeVisible()
  await begin(bench, 'Feed the lions')
  // The list has only the newest one, as when there are more than it shows.
  await page.route(
    (url) => url.pathname.endsWith('/api/conversations'),
    async (route) => {
      if (route.request().method() !== 'GET') return route.fallback()
      const url = new URL(route.request().url())
      url.searchParams.set('limit', '1')
      await route.continue({ url: url.href })
    },
  )
  await page.reload()
  await command(page, 'New conversation')
  await expect(rowOf(page, /Feed the lions/)).toBeVisible()
  await expect(rowOf(page, /A day at the zoo/)).toHaveCount(0)

  await type(page, 'walrus')
  await expect(talks(page)).toHaveCount(1)
  await expect(talks(page)).toContainText('A day at the zoo')
  await expect(talks(page)).toContainText('You wrote')
  await expect(talks(page).locator('mark')).toHaveText('walruses')
  await expect(says(page)).toHaveText('1 conversation with these words.')
  await expect(talks(page)).toHaveAttribute('aria-selected', 'true')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
  await page.keyboard.press('Enter')
  await expect(palette(page)).toHaveCount(0)
  await expect(heading(page, 'A day at the zoo')).toBeVisible()
  await expect(talk(page).locator('article.sought')).toContainText('Count the walruses')

  // By its title it opens where it is, however often the word comes later.
  const [lions] = (await bench.flab('conversations')).conversations
  expect(lions.title).toBe('Feed the lions')
  for (const what of ['meat', 'fish', 'cake'])
    await bench.flab('talk', lions.ref.id, `Give the lions ${what}`)
  await type(page, 'lions')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
  await expect(talks(page).locator('mark')).toHaveCount(0)
  await page.keyboard.press('Enter')
  await expect(heading(page, 'Feed the lions')).toBeVisible()
  await expect(talk(page).getByText('Give the lions cake')).toBeVisible()
  await expect(talk(page).locator('article.sought')).toHaveCount(0)
})

for (const width of [320, 390, 1360]) {
  test(`a press opens one by a word of the engine, ${width} wide`, async ({ page, create }) => {
    const bench = await create({
      talk: [[{ say: `${'Nothing of note here. '.repeat(20)}Then <b>the zebra</b> came.` }]],
    })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'What came?')
    await expect(status(page)).toContainText('It’s your turn.')
    // On a phone, the button is below Today, and not below a conversation.
    await command(page, 'Go to Today')
    await page.setViewportSize({ width, height: width > 760 ? 820 : 700 })
    await page.getByRole('button', { name: 'Commands' }).click()
    const field = palette(page).getByRole('combobox')
    await field.fill('zebra')
    await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
    await expect(talks(page)).toContainText('The engine wrote')
    await expect(talks(page)).toContainText('<b>the zebra')
    // The words are on the screen, although the line has no room for all that is around them.
    const [mark, quote] = await Promise.all([
      talks(page).locator('mark').boundingBox(),
      talks(page).locator('q').boundingBox(),
    ])
    if (!mark || !quote) throw new Error('the row has no quote with a marked word')
    expect(mark.x).toBeGreaterThan(quote.x)
    expect(mark.x + mark.width).toBeLessThan(quote.x + quote.width)
    await expectReadable(page)
    expect(await sticksOut(page)).toEqual(fits)
    if (width < 760) expect(await lowControls(page)).toEqual([])
    // Only the end of the quote may be cut, after the words.
    const cut = await unseen(page)
    expect(cut.filter((one) => !/^is cut off: .*zebra/.test(one))).toEqual([])
    await talks(page).click()
    await expect(palette(page)).toHaveCount(0)
    await expect(talk(page).locator('article.sought')).toContainText('the zebra')
  })
}

test('what comes late moves no command, and counts only once it was there for a moment', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(2) })
  await bench.serve()
  await begin(bench, 'Go to Today with a walrus', 'Feed the lions')
  await bench.open(page)

  const letGo = await hold(page, 'go to')
  await type(page, 'go to')
  await expect(says(page)).toHaveText('Looking through your conversations…')
  const today = option(page, 'Go to Today').first()
  await expect(today).toHaveAttribute('aria-selected', 'true')
  const places = () =>
    palette(page)
      .locator('#commands > [role=option]')
      .evaluateAll((all) => all.map((one) => `${one.textContent} ${one.getBoundingClientRect().y}`))
  const before = await places()
  letGo()
  await expect(talks(page)).toHaveCount(1)
  expect(await places()).toEqual(before)
  await expect(today).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await expect(palette(page)).toHaveCount(0)

  // Nothing is there yet, so Enter does nothing, also not later.
  const letLions = await hold(page, 'lions')
  const letWalrus = await hold(page, 'walrus')
  const sent = page.waitForRequest((request) => request.url().endsWith('text=lions'))
  await type(page, 'lions')
  await expect(says(page)).toHaveText(
    'No command has these words. Looking through your conversations…',
  )
  await page.keyboard.press('Enter')
  await sent
  await palette(page).getByRole('combobox').fill('walrus')
  // The first moment in which there is a row, before anybody can have read it.
  await palette(page).evaluate((dialog) => {
    const early = new MutationObserver(() => {
      const row = dialog.querySelector<HTMLElement>('[role=group] [role=option]')
      if (!row) return
      early.disconnect()
      dialog.setAttribute('data-color', getComputedStyle(row).color)
      const enter = { key: 'Enter', bubbles: true, cancelable: true }
      dialog.querySelector('input')?.dispatchEvent(new KeyboardEvent('keydown', enter))
      row.click()
      dialog.setAttribute('data-early', 'pressed')
    })
    early.observe(dialog, { childList: true, subtree: true })
  })
  letWalrus()
  await expect(palette(page)).toHaveAttribute('data-early', 'pressed')
  // It is the chosen one, and looks as pale as it is until it counts.
  const pale = (await palette(page).getAttribute('data-color')) ?? ''
  await expect(says(page)).toHaveCSS('color', pale)
  await expect(talks(page)).toHaveAttribute('aria-selected', 'true')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
  await expect(talks(page)).not.toHaveCSS('color', pale)
  // What was found for the words before says nothing about these.
  const answered = page.waitForResponse((response) => response.url().endsWith('text=lions'))
  letLions()
  await answered
  await expect(talks(page)).toHaveCount(1)
  await expect(talks(page)).toContainText('walrus')

  // A command that comes now goes below, so Enter does what it did.
  const place = await talks(page).boundingBox()
  bench.write('flab/tools/walrus/extension.yaml', 'kind: tool\ntitle: Walrus\n')
  bench.write('flab/tools/walrus/main.ts', 'document.body.textContent = "A walrus"\n')
  const added = palette(page).getByRole('group', { name: 'More commands' })
  await expect(added.getByRole('option')).toHaveCount(2)
  await expect(added.getByRole('option', { name: 'Open Walrus' })).toBeVisible()
  expect(await talks(page).boundingBox()).toEqual(place)
  await expect(talks(page)).toHaveAttribute('aria-selected', 'true')
  await page.keyboard.press('Enter')
  await expect(heading(page, 'Go to Today with a walrus')).toBeVisible()
})

test('one that was deleted while the palette is open is said to be gone', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(1) })
  await bench.serve()
  await begin(bench, 'Feed the lions')
  await bench.open(page)
  await type(page, 'lions')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')

  const other = await page.context().newPage()
  await bench.open(other)
  await command(other, 'Find or delete conversations')
  await other.getByRole('button', { name: 'Delete “Feed the lions”' }).click()
  const sure = other.getByRole('button', { name: 'Delete for good' })
  await expect(sure).not.toHaveAttribute('aria-disabled', 'true')
  await sure.click()
  await expect(other.getByRole('dialog', { name: 'All conversations' })).toContainText(
    'The conversation is deleted.',
  )
  await other.close()

  await talks(page).click()
  await expect(palette(page)).toHaveCount(0)
  await expect(strip(page)).toContainText('This conversation isn’t there any more.')
  await expect(strip(page).getByRole('button', { name: 'See all of them' })).toBeVisible()
})

test('a search that fails says so, and the commands are as before', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await page.route('**/api/conversations/search?*', (route) =>
    route.fulfill({ status: 500, json: { error: 'the disk is full' } }),
  )
  await type(page, 'walrus')
  await expect(says(page)).toHaveText(
    'No command has these words. Flab couldn’t look through your conversations: The disk is full.',
  )
  await page.keyboard.press('Enter')
  await expect(palette(page)).toBeVisible()
  await palette(page).getByRole('combobox').fill('go to today')
  await expect(says(page)).toHaveText(
    'Flab couldn’t look through your conversations: The disk is full.',
  )
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')

  await page.unroute('**/api/conversations/search?*')
  await type(page, 'walrus')
  await expect(says(page)).toHaveText(
    'Flab found no command and no conversation with all of these words. Try fewer.',
  )
})

test('five are shown, and the rest is in the list of all of them', async ({ page, create }) => {
  const bench = await create({ talk: done(6) })
  await bench.serve()
  const names = [1, 2, 3, 4, 5, 6].map((number) => `Walrus ${number}`)
  await begin(bench, ...names)
  await bench.open(page)
  await type(page, 'walrus')
  await expect(says(page)).toHaveText('The newest 5 of 6 conversations with these words.')
  await expect(talks(page)).toHaveCount(6)
  await expect(talks(page).first()).toContainText('Walrus 6')
  await expect(option(page, /Walrus 1/)).toHaveCount(0)
  // Up from the first row is the last one.
  await page.keyboard.press('ArrowUp')
  const rest = option(page, 'More conversations with these words')
  await expect(rest).toHaveAttribute('aria-selected', 'true')
  await expect.poll(() => hiddenHeight(rest)).toBeLessThan(1)
  await expect(rest).toHaveAttribute('aria-disabled', 'false')
  await page.keyboard.press('Enter')
  const finder = page.getByRole('dialog', { name: 'All conversations' })
  await expect(finder.getByRole('searchbox')).toHaveValue('walrus')
  await expect(finder.getByRole('list', { name: 'Found' }).locator('> li')).toHaveCount(6)
  await finder.getByRole('button', { name: 'Walrus 1', exact: true }).click()
  await expect(finder).toHaveCount(0)
  await expect(heading(page, 'Walrus 1')).toBeVisible()

  // Without words, a command leads there.
  await command(page, 'Find or delete conversations')
  await expect(finder.getByRole('searchbox')).toHaveValue('')
  await expect(finder.getByRole('searchbox')).toBeFocused()
})

const before = {
  'very long words': `${'Donaudampfschifffahrtsgesellschaft'.repeat(3)} `,
  'wide letters': `${'W'.repeat(90)} `,
  Japanese:
    '昨日の会議で決まったことを全部もう一度確認してから次の仕事に進むことにしました、それは ',
  Chinese: '我昨天把所有旧收据从头到尾又看了一遍然后把其中的错误都记录下来了，里面有 ',
  Arabic: 'قرأت كل الملاحظات من الصفحة الأولى حتى الأخيرة ولم أجد فيها إلا ',
  Hebrew: 'קראתי את כל ההערות מהעמוד הראשון ועד האחרון ולא מצאתי בהן אלא את ',
}
/** Each says it with what comes after it in its own direction. Only the first has a longer word. */
const sentence = (script: string, text: string) => {
  const after = script === 'Hebrew' ? 'וכן הלאה ' : 'and so on '
  return `${text}${script === 'very long words' ? 'walruses' : 'walrus'} ${after.repeat(20)}`
}
for (const width of [320, 390, 1440])
  test(`the found words are in view in every script, and a long title in full, ${width} wide`, async ({
    page,
    create,
  }) => {
    const scripts = Object.entries(before)
    const bench = await create({
      talk: scripts.map(([script, text]) => [{ say: sentence(script, text) }]),
    })
    await bench.serve()
    await openTalk(page, bench)
    const long = `Find out why ${'the invoice of a customer with three addresses '.repeat(3)}is wrong`
    for (const [name] of scripts) {
      await write(page, name === 'Hebrew' ? 'שלום עולם' : name)
      await expect(status(page)).toContainText('It’s your turn.')
      if (name === 'Japanese') {
        await more(page, 'Rename…')
        await page.getByRole('textbox', { name: 'Title' }).fill(long)
        await page.keyboard.press('Enter')
        await expect(heading(page, long)).toBeVisible()
      }
      await command(page, 'New conversation')
    }
    await command(page, 'Go to Today')
    await page.setViewportSize({ width, height: width > 760 ? 900 : 700 })
    const inView = async () => {
      const hidden = await talks(page).evaluateAll((rows) =>
        rows.flatMap((row) => {
          const [words, line] = ['mark', 'q'].map((what) =>
            row.querySelector(what)?.getBoundingClientRect(),
          )
          if (row.textContent?.includes('More conversations')) return []
          if (!words || !line) return `no words: ${row.textContent}`
          // Of a word that is wider than the line, the beginning is there, after “…”.
          const isWide = words.width > line.width - 30
          const isIn =
            words.left >= line.left - 1 &&
            (isWide ? words.left < line.left + 30 : words.right <= line.right + 1)
          return isIn ? [] : `cut off: ${row.textContent}`
        }),
      )
      expect(hidden).toEqual([])
    }
    // Five are shown with a row for the rest, and the oldest is found by what else is in it.
    await type(page, 'walrus')
    await expect(talks(page)).toHaveCount(6)
    await inView()
    const title = option(page, new RegExp(long)).locator('.title')
    expect(
      await title.evaluate((one) => [one.scrollWidth <= one.clientWidth, one.textContent?.trim()]),
    ).toEqual([true, long])
    const hebrew = option(page, /שלום עולם/)
    for (const part of ['.title', 'q'])
      await expect(hebrew.locator(part)).toHaveCSS('direction', 'rtl')
    expect(await sticksOut(page)).toEqual(fits)
    for (const words of ['walruses', 'walruses Donau']) {
      await palette(page).getByRole('combobox').fill(words)
      await expect(talks(page)).toHaveCount(1)
      await expect(talks(page).locator('mark').first()).toHaveText(/^(walruses|Donau)/)
      await inView()
    }
  })

test('if Flab doesn’t answer, the palette says so, and still shows a late answer', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(1) })
  await bench.serve()
  await begin(bench, 'Feed the lions')
  await bench.open(page)
  const letGo = await hold(page, 'lions')
  await type(page, 'lions')
  await expect(says(page)).toContainText('Looking through your conversations…')
  await expect(says(page)).toContainText('Flab doesn’t answer', { timeout: 15_000 })
  await expect(says(page)).not.toContainText('Looking')
  letGo()
  await expect(talks(page)).toHaveCount(1)
  await expect(says(page)).toHaveText('1 conversation with these words.')
})

test('a place in a conversation that makes a tool is found in Tools', async ({ page, create }) => {
  const bench = await create({
    maker: [
      [{ say: `The walrus comes first. ${'And then some more.\n\n'.repeat(60)}` }],
      [{ say: 'Done' }],
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  const id = await idOfMaking(page)
  await endedTurns(bench, id, 1)
  await send(page, 'Once more')
  await endedTurns(bench, id, 2)
  await command(page, 'Go to Today')
  await type(page, 'walrus')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
  await page.keyboard.press('Enter')
  await expect(page).toHaveURL(new RegExp(`#tools/make/${id}$`))
  await expect(talked(page).locator('article.sought')).toContainText('The walrus comes first')
  await expect(talked(page).getByText('The walrus comes first')).toBeInViewport()
})

/** A first answer that is higher than the page, so the end of the conversation is far from it. */
const pages = `The walrus comes first. ${'And then some more.\n\n'.repeat(60)}`

/** Opens the place where the walrus is, from elsewhere, with a conversation that the page has. */
async function leadToWalrus(page: Page) {
  await type(page, 'walrus')
  await expect(talks(page)).toHaveAttribute('aria-disabled', 'false')
  await page.keyboard.press('Enter')
  await expect(talk(page).locator('article.sought')).toContainText('The walrus comes first')
}

/** A conversation with that answer, which the page has, while the person is on Today. */
async function leftForToday(page: Page, bench: Bench) {
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'What came?')
  await expect(status(page)).toContainText('It’s your turn.')
  await command(page, 'Go to Today')
  const [only] = (await bench.flab('conversations')).conversations
  return only.ref.id as string
}

test('a message that waits since you were elsewhere leaves you at the place you are led to', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: pages }], [Bench.until('go'), { say: 'Done' }], [{ say: 'Done too' }]],
  })
  const id = await leftForToday(page, bench)
  const busy = bench.flab('talk', id, 'Take your time')
  const state = async () => (await bench.flab('show', id)).state
  await expect.poll(state).toBe('working')
  const later = bench.flab('talk', id, 'And then this')
  const waiting = async () => (await bench.flab('show', id)).waiting?.length
  await expect.poll(waiting).toBe(1)
  await leadToWalrus(page)
  await expect(strip(page).getByRole('list', { name: /wait to be sent/ })).toBeVisible()
  await expect(talk(page).getByText('Take your time')).toBeAttached()
  await expect(talk(page).getByText('The walrus comes first')).toBeInViewport()
  bench.let('go')
  await Promise.all([busy, later])
})

test('after you were led to a place, your next message takes you to the end, where you stay', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: pages }], [{ say: 'The seal is here' }]] })
  await leftForToday(page, bench)
  await leadToWalrus(page)
  await expect(talk(page).getByText('The walrus comes first')).toBeInViewport()
  await write(page, 'Once more')
  await expect(status(page)).toContainText('It’s your turn.')
  await expect(talk(page).getByText('The seal is here')).toBeInViewport()
  // The conversation changes once more, and that is no new way to the place.
  await more(page, 'Rename…')
  await page.getByRole('textbox', { name: 'Title' }).fill('Seals')
  await page.keyboard.press('Enter')
  await expect(heading(page, 'Seals')).toBeVisible()
  await expect(talk(page).getByText('The seal is here')).toBeInViewport()
})
