/** The change of a conversation beside it: one turn, all of it, and how one reads it. */
import type { Page, Request } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import { change, fill, large, talk as turns } from './changing.ts'
import { choose, choosePlace, ended, field, openTalk, strip, talk, write } from './talking.ts'

const opener = (page: Page) => strip(page).getByRole('button', { name: /^[\d,]+ files? changed$/ })
const files = (page: Page) => change(page).getByRole('region')
const file = (page: Page, name: string) => change(page).getByRole('region', { name })
const press = (page: Page, name: string) =>
  change(page).getByRole('button', { name, exact: true }).click()
const lines = (page: Page, kind: string) => change(page).locator(`.code.${kind}`)

const pressed = (page: Page, name: string) =>
  change(page).getByRole('button', { name, exact: true })

/** A conversation that changed the shop in two turns. */
async function ready(page: Page, bench: Bench, count = 2) {
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  for (let turn = 1; turn <= count; turn++) {
    await write(page, `Message ${turn}`)
    await ended(bench, turn)
  }
}

test('one press shows all that changed, one more only the newest turn, and it follows', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: turns })
  await ready(page, bench, 1)
  await opener(page).click()
  // The first press: what leads there counts all, so it is all, open.
  await expect(pressed(page, 'All')).toHaveAttribute('aria-pressed', 'true')
  await expect(files(page)).toHaveCount(2)
  await expect(file(page, 'src/cart.js')).toContainText('Rounded once, at the end')
  await expect(file(page, 'src/cart.test.js')).toContainText('the total is rounded once')
  await expect(lines(page, 'removed')).toHaveCount(2)
  // The second press. The newest turn takes its place, without another.
  await press(page, 'This turn')
  await write(page, 'Message 2')
  await expect(file(page, 'README.md')).toContainText('A total is rounded once')
  await expect(file(page, 'src/old-total.js')).toContainText('nobody uses this')
  await expect(files(page)).toHaveCount(2)
  // A changed file can be read to its end meanwhile, which the patch says nothing of. The test
  // waits for that, or it can end while something is read.
  const reading = new Set<Request>()
  page.on('request', (one) => void (one.url().includes('/evidence/') && reading.add(one)))
  page.on('requestfinished', (one) => void reading.delete(one))
  page.on('requestfailed', (one) => void reading.delete(one))
  await press(page, 'All')
  await expect(files(page)).toHaveCount(4)
  await change(page).getByRole('combobox', { name: 'An earlier turn' }).selectOption('Turn 1')
  await expect(files(page)).toHaveCount(2)
  await expect(file(page, 'src/cart.js')).toBeVisible()
  // The same button again opens no second one. It counts all, so it leads to all from one turn too.
  await opener(page).click()
  await expect(slot(page, 'Change')).toHaveCount(1)
  await expect(pressed(page, 'All')).toHaveAttribute('aria-pressed', 'true')
  await expect(files(page)).toHaveCount(4)
  await expect.poll(() => reading.size).toBe(0)
})

test('a turn that works leaves the last change there, and says so', async ({ page, create }) => {
  const bench = await create({
    talk: [
      turns[0] ?? [],
      [Bench.until('go'), { run: 'echo more >> README.md' }, { say: 'More.' }],
      [{ say: 'Nothing to do.' }],
      [{ run: 'echo again >> README.md' }, { say: 'Again.' }],
    ],
  })
  await ready(page, bench, 1)
  await opener(page).click()
  await press(page, 'This turn')
  await expect(files(page)).toHaveCount(2)
  await write(page, 'Message 2')
  await expect(change(page).getByText('This turn still works.')).toBeVisible()
  await expect(files(page)).toHaveCount(2)
  // All of it is what the turns before changed, and says what is missing.
  await press(page, 'All')
  await expect(change(page).getByText('This turn still works.')).toBeVisible()
  await expect(files(page)).toHaveCount(2)
  await press(page, 'This turn')
  bench.let('go')
  await expect(file(page, 'README.md')).toContainText('more')
  await expect(files(page)).toHaveCount(1)
  // Somebody who pressed "This turn" is told that it changed nothing.
  await write(page, 'Message 3')
  await expect(change(page).getByText('This turn changed no file.')).toBeVisible()
  await expect(pressed(page, 'This turn')).toHaveAttribute('aria-pressed', 'true')
  await write(page, 'Message 4')
  await expect(files(page)).toHaveCount(1)
  await expect(file(page, 'README.md')).toContainText('again')
})

test('the name of a file in an answer shows what the newest turn did to it', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      turns[0] ?? [],
      [{ run: 'echo more >> README.md' }, { say: 'I wrote it in `README.md`.' }],
      [{ say: 'Nothing to do.' }],
    ],
  })
  await ready(page, bench, 2)
  await talk(page).getByRole('link', { name: 'README.md' }).click()
  await expect(pressed(page, 'This turn')).toHaveAttribute('aria-pressed', 'true')
  await expect(files(page)).toHaveCount(1)
  // After a turn that changed nothing it is all of it, and nobody is told so.
  await write(page, 'Message 3')
  await ended(bench, 3)
  await page.reload()
  await talk(page).getByRole('link', { name: 'README.md' }).click()
  await expect(pressed(page, 'All')).toHaveAttribute('aria-pressed', 'true')
  await expect(files(page)).toHaveCount(3)
  await expect(change(page).getByText('This turn changed no file.')).toHaveCount(0)
})

test('the lines that are as before are shown in their place, from the tree of the change', async ({
  page,
  create,
}) => {
  const run = "sed -i -e 's/^row 100$/changed 100/' -e 's/^row 160$/changed 160/' src/long.txt"
  const bench = await create({ talk: [[{ run }, { say: 'Done.' }]] })
  const rows = Array.from({ length: 200 }, (_, index) => `row ${index + 1}\n`)
  bench.write('shop/src/long.txt', rows.join(''))
  bench.commit('shop')
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'Message 1')
  await ended(bench, 1)
  // The file is another one now than the change is about.
  bench.write('shop/src/long.txt', 'something else\n'.repeat(200))
  await opener(page).click()
  const row = (words: string) =>
    change(page)
      .locator('.row')
      .filter({ has: page.getByText(words, { exact: true }) })
  const gap = (lines: number) => pressed(page, `${lines} lines as before`)
  const topOf = async (words: string) => (await row(words).boundingBox())?.y

  // In the middle, with the keyboard: twenty lines from each end, below what is above them.
  const above = await topOf('row 103')
  await gap(53).focus()
  await page.keyboard.press('Enter')
  await expect(row('row 123')).toBeVisible()
  await expect(row('row 137')).toBeVisible()
  await expect(row('row 124')).toHaveCount(0)
  await expect(numberOf(page, 'src/long.txt', 'line 104')).toBeFocused()
  expect(await topOf('row 103')).toBe(above)
  await gap(13).focus()
  await page.keyboard.press('Enter')
  await expect(row('row 130')).toBeVisible()
  await expect(gap(13)).toHaveCount(0)
  await expect(numberOf(page, 'src/long.txt', 'line 124')).toBeFocused()

  // At the beginning, where nothing is above, what is below stays.
  await gap(96).scrollIntoViewIfNeeded()
  await change(page)
    .getByRole('main')
    .evaluate((main) => (main.scrollTop = 0))
  const below = await topOf('row 97')
  await gap(96).click()
  await expect(row('row 96')).toBeVisible()
  await expect(gap(56)).toBeVisible()
  expect(await topOf('row 97')).toBe(below)
  await expect(row('row 1')).toHaveCount(1)

  // After the last change, which the patch says nothing of.
  await gap(37).click()
  await expect(row('row 200')).toHaveCount(1)
  await expect(gap(37)).toHaveCount(0)
  await expect(change(page).getByText('something else')).toHaveCount(0)

  // A comment on one of them brings its lines back.
  await numberOf(page, 'src/long.txt', 'line 110').click()
  await page.keyboard.type('Why this one?')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('Why this one?')).toBeVisible()
  await page.reload()
  await expect(change(page).getByRole('button', { name: 'Why this one?' })).toBeVisible()
  await expect(row('row 110')).toBeVisible()
})

test('one reads it in two columns, without white space, and finds words', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        {
          run: "sed -i 's/^    this/        this/; s/return money(/return  money(/; s/one.product/line.product/' src/cart.js",
        },
        { say: 'Done.' },
      ],
    ],
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(lines(page, 'added').first()).toBeVisible()
  const all = await lines(page, 'added').count()
  await press(page, 'Leave out white space')
  // Three lines have other words: two that look for a product, and none that only moved.
  await expect(lines(page, 'added')).toHaveCount(2)
  expect(all).toBeGreaterThan(2)

  await press(page, 'Two columns')
  const row = change(page).locator('.row').filter({ hasText: 'find(' })
  await expect(row.locator('.code.removed')).toContainText('one.product')
  await expect(row.locator('.code.added')).toContainText('line.product')
  // How somebody reads stays for the next time.
  await page.reload()
  await opener(page).click()
  await expect(change(page).getByRole('button', { name: 'Two columns' })).toHaveAttribute(
    'aria-pressed',
    'true',
  )

  await change(page).getByRole('main').press('Control+f')
  const find = change(page).getByRole('searchbox', { name: 'Find in the change' })
  await expect(find).toBeFocused()
  await find.fill('PRODUCT.ID')
  await expect(change(page).getByRole('status')).toHaveText('1 of 8')
  await find.press('Enter')
  await expect(change(page).getByRole('status')).toHaveText('2 of 8')
  await find.press('Shift+Enter')
  await expect(change(page).locator('mark.current')).toHaveText('product.id')
  await find.press('Escape')
  await expect(change(page).locator('mark')).toHaveCount(0)
})

test('files fold, and the list leads to one', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  await ready(page, bench)
  await opener(page).click()
  await press(page, 'All')
  await press(page, 'Fold all files')
  await expect(change(page).locator('.row:visible')).toHaveCount(0)
  await change(page)
    .getByRole('button', { name: /^4 files/ })
    .click()
  const list = change(page).getByRole('navigation', { name: 'Changed files' })
  await list.getByRole('button', { name: /cart\.test\.js/ }).click()
  await expect(file(page, 'src/cart.test.js').locator('.row').first()).toBeInViewport()
  await expect(change(page).locator('.file > .lines:visible')).toHaveCount(1)
})

test('of many files one unfolds what one reads, and it stays so', async ({ page, create }) => {
  const many = { run: 'for n in 1 2 3 4 5 6; do echo "file $n" > "src/file-$n.js"; done' }
  const bench = await create({
    talk: [
      [many, { say: 'Done.' }],
      [{ run: 'echo more > README.md' }, { say: 'Done.' }],
    ],
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(files(page)).toHaveCount(6)
  await expect(change(page).locator('.row:visible')).toHaveCount(0)
  await file(page, 'src/file-2.js')
    .getByRole('button', { name: /file-2/ })
    .first()
    .click()
  await expect(file(page, 'src/file-2.js')).toContainText('file 2')
  // The same change is read again when something else about the conversation is new.
  await press(page, 'Leave out white space')
  await expect(change(page).locator('.file > .lines:visible')).toHaveCount(1)
  // Long lines are broken, also beside a wide window, until somebody wants them to go on.
  const breaks = pressed(page, 'Break long lines')
  await expect(breaks).toHaveAttribute('aria-pressed', 'true')
  // The page doesn't ask before it leaves for what a tool stores, so the reload waits for it.
  const kept = page.waitForResponse(
    (response) => response.request().postData()?.includes('breaks') === true,
  )
  await breaks.click()
  await kept
  await page.reload()
  await opener(page).click()
  await expect(breaks).toHaveAttribute('aria-pressed', 'false')
  // A turn with little in it is open.
  await press(page, 'This turn')
  await write(page, 'Message 2')
  await expect(files(page)).toHaveCount(1)
  await expect(file(page, 'README.md')).toContainText('more')
})

test('in a narrow window the list gives way to it, and comes back', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  await page.setViewportSize({ width: 1440, height: 900 })
  await ready(page, bench, 1)
  await expect(slot(page, 'Conversations')).toBeVisible()
  await opener(page).click()
  await expect(slot(page, 'Change')).toBeVisible()
  await expect(slot(page, 'Conversations')).toBeVisible()
  await page.setViewportSize({ width: 1024, height: 768 })
  await expect(slot(page, 'Conversations')).toBeHidden()
  await expect(talk(page).getByRole('main')).toBeVisible()
  await expect(file(page, 'src/cart.js')).toBeVisible()
  await slot(page, 'Change').getByRole('button', { name: 'Close' }).click()
  await expect(slot(page, 'Conversations')).toBeVisible()
})

test('work in the folder itself has its change too', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'Message 1')
  await ended(bench, 1)
  await expect(opener(page)).toHaveText('2 files changed')
  await opener(page).click()
  await expect(files(page)).toHaveCount(2)
})

test('a change of 10,000 lines opens at once', async ({ page, create }) => {
  const bench = await create({ talk: [[large(10_000), { say: 'Done.' }]] })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(files(page)).toHaveCount(10)
  // So much is a list to choose from, at first.
  await expect(change(page).locator('.row:visible')).toHaveCount(0)
  await press(page, 'Unfold all files')
  // Only what is near is there, and the last line is where it belongs.
  expect(await change(page).locator('.row').count()).toBeLessThan(1_000)
  await change(page).getByRole('main').press('End')
  await expect(change(page).getByText('rate10_1000')).toBeInViewport()
})

/** The number of a line, which is the button for a comment on it. */
const numberOf = (page: Page, where: string, line: string) =>
  file(page, where).getByRole('button', { name: `Comment on ${line}`, exact: true })
const going = (page: Page) => strip(page).getByRole('region', { name: 'What goes along' })

test('comments on three lines go as one message, with two presses each', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: turns })
  await ready(page, bench, 1)
  await opener(page).click()
  const wanted = [
    ['src/cart.js', 'added line 27', 'Say cents'],
    ['src/cart.js', 'line 26', 'No default'],
    ['src/cart.test.js', 'added line 5', 'Name the cent'],
  ] as const
  for (const [where, line, comment] of wanted) {
    await numberOf(page, where, line).click()
    await page.keyboard.type(comment)
    await page.keyboard.press('Enter')
    await expect(file(page, where).getByRole('button', { name: comment })).toBeVisible()
    // The keyboard is where the message goes from.
    await expect(field(page)).toBeFocused()
  }
  for (const [, , comment] of wanted) await expect(going(page).getByText(comment)).toBeVisible()
  await expect(going(page).getByText('cart.js, line 27', { exact: true })).toBeVisible()
  await expect(strip(page).getByRole('button', { name: 'Send', exact: true })).not.toHaveAttribute(
    'aria-disabled',
    'true',
  )
  await page.keyboard.press('Enter')
  const message = talk(page).getByRole('article', { name: /^You/ }).last()
  for (const [, , comment] of wanted) await expect(message.getByText(comment)).toBeVisible()
  await expect(message.getByText('src/cart.js, line 27')).toBeVisible()
  await expect(going(page).getByRole('listitem')).toHaveCount(0)
  await expect(change(page).locator('.comment-box')).toHaveCount(0)
  await ended(bench, 2)
  // What it is on is one press away.
  await message.getByText('src/cart.js, line 27').click()
  await expect(message.locator('pre').first()).toContainText('+    // Rounded once')
})

test('a comment is on several lines, and is changed and removed on both sides', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: turns })
  await ready(page, bench, 1)
  await opener(page).click()
  const from = numberOf(page, 'src/cart.js', 'added line 27')
  const to = numberOf(page, 'src/cart.js', 'added line 29')
  await from.hover()
  await page.mouse.down()
  await to.hover()
  await page.mouse.up()
  await expect(change(page).getByText('cart.js, lines 27–29')).toBeVisible()
  await page.keyboard.type('One line')
  await change(page).getByRole('button', { name: 'Comment', exact: true }).click()
  await expect(going(page).getByText('cart.js, lines 27–29')).toBeVisible()
  // Changed where it stands.
  await change(page).getByRole('button', { name: 'One line' }).click()
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('Two lines')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('Two lines')).toBeVisible()
  await expect(going(page).getByRole('listitem')).toHaveCount(1)
  // It survives a reload, and is at its lines again.
  await page.reload()
  await expect(change(page).getByRole('button', { name: 'Two lines' })).toBeVisible()
  await going(page)
    .getByRole('button', { name: /^Remove/ })
    .click()
  await expect(change(page).getByRole('button', { name: 'Two lines' })).toHaveCount(0)
  // With the keyboard alone, once it is in the tool. Leaving the field brings it back to the line.
  await from.click()
  await page.keyboard.press('Escape')
  await expect(from).toBeFocused()
  await page.keyboard.press('Shift+ArrowDown')
  await page.keyboard.press('Enter')
  await expect(change(page).getByText('cart.js, lines 27–28')).toBeVisible()
  await page.keyboard.type('From the keyboard')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('From the keyboard')).toBeVisible()
  await change(page)
    .getByRole('button', { name: /^Remove the comment/ })
    .click()
  await expect(going(page).getByRole('listitem')).toHaveCount(0)
})

test('a line with the keyboard keeps it when a newer change comes', async ({ page, create }) => {
  const more = {
    run: "sed -i 's/once, at the end/twice/; s/Rounded once/Rounded twice/' src/cart.js",
  }
  const bench = await create({ talk: [turns[0] ?? [], [more, { say: 'Twice.' }]] })
  await ready(page, bench, 1)
  await opener(page).click()
  await press(page, 'All')
  const from = numberOf(page, 'src/cart.js', 'added line 27')
  // A press would open a comment, and that would hold back what is newer.
  await from.click()
  await page.keyboard.press('Escape')
  await expect(from).toBeFocused()
  const other = await page.context().newPage()
  await other.goto(page.url())
  await write(other, 'Message 2')
  await ended(bench, 2)
  await expect(change(page).getByText(/Rounded twice/)).toBeVisible()
  await page.bringToFront()
  await expect(from).toBeFocused()
  await page.keyboard.press('Shift+ArrowDown')
  await page.keyboard.press('Enter')
  await expect(change(page).getByText('cart.js, lines 27–28')).toBeVisible()
})

test('a comment that nobody added yet stays with its conversation', async ({ page, create }) => {
  const again = { run: "sed -i 's/Rounded once/Rounded twice/' src/cart.js" }
  const bench = await create({ talk: [turns[0] ?? [], [again, { say: 'Twice.' }]] })
  await ready(page, bench, 1)
  await opener(page).click()
  await numberOf(page, 'src/cart.js', 'added line 27').click()
  const form = change(page).getByRole('textbox', { name: /^Comment on/ })
  await page.keyboard.type('Half')
  // The change goes along to another conversation, and back.
  await command(page, 'New conversation')
  await expect(form).toHaveCount(0)
  await choose(page, 'Message 1')
  await expect(form).toHaveValue('Half')
  await expect(form).not.toBeFocused()
  await page.reload()
  await choose(page, 'Message 1')
  await expect(form).toHaveValue('Half')
  await form.click()
  await page.keyboard.press('End')
  await page.keyboard.type(' of it')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('Half of it')).toBeVisible()
  await expect(form).toHaveCount(0)
  // Added, it isn't written here any more.
  await page.reload()
  await expect(change(page).getByRole('button', { name: 'Half of it' })).toBeVisible()
  await expect(form).toHaveCount(0)

  // Its lines can be gone meanwhile. Its words aren't.
  await press(page, 'All')
  // A press on the number of a line that has one changes it.
  await numberOf(page, 'src/cart.js', 'added line 27').click()
  await expect(form).toHaveValue('Half of it')
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.type('Changed')
  await command(page, 'New conversation')
  await expect(form).toHaveCount(0)
  await choose(page, 'Message 1')
  await expect(form).toHaveValue('Changed')
  const address = page.url()
  await command(page, 'New conversation')
  await expect(form).toHaveCount(0)
  const other = await page.context().newPage()
  await other.goto(address)
  await write(other, 'Message 2')
  await ended(bench, 2)
  await choose(page, 'Message 1')
  const lost = change(page).getByRole('region', { name: 'Comments that aren’t added' })
  await expect(lost).toContainText('Changed')
  await lost.getByRole('button', { name: /^Remove/ }).click()
  await expect(lost).toBeHidden()
})

test('words that were added are no draft again, also if Flab hears late what is written', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: turns })
  await ready(page, bench, 1)
  await opener(page).click()
  // As on a slow page: each write takes a while, and what still waits goes with the page.
  let isSlow = false
  await page.route('**/api/stored/flab/change', async (route) => {
    if (isSlow) await new Promise((done) => setTimeout(done, 5_000))
    await route.fallback().catch(() => {})
  })
  const kept = () =>
    page.waitForResponse((answer) => answer.url().endsWith('/api/stored/flab/change'))
  const first = kept()
  await numberOf(page, 'src/cart.js', 'added line 27').click()
  await page.keyboard.type('Half')
  await first
  isSlow = true
  const form = change(page).getByRole('textbox', { name: /^Comment on/ })
  // Written on and added in one step, so that no write goes in between.
  await form.evaluate((input: HTMLTextAreaElement) => {
    input.value = 'Half of it'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
  })
  await expect(going(page).getByText('Half of it')).toBeVisible()
  await expect(form).toHaveCount(0)
  isSlow = false
  const gone = kept()
  await page.reload()
  const added = change(page).getByRole('button', { name: 'Half of it' })
  await expect(added).toBeVisible()
  await expect(form).toHaveCount(0)
  // Flab hears now that there is no draft, so the words don't come back without their comment.
  await gone
  await going(page)
    .getByRole('button', { name: /^Remove/ })
    .click()
  await expect(added).toHaveCount(0)
  await page.reload()
  await expect(file(page, 'src/cart.js')).toBeVisible()
  await expect(form).toHaveCount(0)
})

/** The second message, sent while the change is open, and time to get to a line of it. */
async function sendAndReadOn(page: Page) {
  // Opening the change took the keyboard there, and a press into the field says that one is back.
  await field(page).click()
  await write(page, 'Message 2')
  // Nobody presses in a tool this soon after “Send”, and Flab would take the keyboard back from it.
  await page.waitForTimeout(500)
}

test('a newer change waits for a comment that somebody writes', async ({ page, create }) => {
  const bench = await create({
    talk: [turns[0] ?? [], [Bench.until('go'), ...(turns[1] ?? [])]],
  })
  await ready(page, bench, 1)
  await opener(page).click()
  await sendAndReadOn(page)
  await numberOf(page, 'src/cart.js', 'added line 27').click()
  await page.keyboard.type('Half')
  bench.let('go')
  await ended(bench, 2)
  await expect(change(page).getByText('There is a newer change.')).toBeVisible()
  await page.keyboard.type(' of it')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('Half of it')).toBeVisible()
  await expect(file(page, 'README.md')).toBeVisible()
})

test('a newer change doesn’t close a comment that was only begun', async ({ page, create }) => {
  const bench = await create({
    talk: [turns[0] ?? [], [Bench.until('go'), ...(turns[1] ?? [])]],
  })
  await ready(page, bench, 1)
  await opener(page).click()
  await sendAndReadOn(page)
  await numberOf(page, 'src/cart.js', 'added line 27').click()
  bench.let('go')
  await ended(bench, 2)
  await expect(change(page).getByText('There is a newer change.')).toBeVisible()
  await page.keyboard.type('Half of it')
  await page.keyboard.press('Enter')
  await expect(going(page).getByText('Half of it')).toBeVisible()
  await expect(file(page, 'README.md')).toBeVisible()
})

test('what one has seen is folded, until it is changed again', async ({ page, create }) => {
  const again = turns[1] ?? []
  const bench = await create({
    talk: [turns[0] ?? [], [{ run: 'echo "// more" >> src/cart.js' }, ...again]],
  })
  await ready(page, bench, 1)
  await opener(page).click()
  const seen = (name: string) => change(page).getByRole('checkbox', { name: `Seen: ${name}` })
  await press(page, 'All')
  for (const name of ['src/cart.js', 'src/cart.test.js']) await seen(name).check()
  await expect(change(page).getByText('2 of 2 files seen')).toBeVisible()
  await expect(change(page).locator('.code').first()).toBeHidden()
  await page.reload()
  await press(page, 'All')
  await expect(seen('src/cart.js')).toBeChecked()
  await write(page, 'Message 2')
  await expect(seen('src/cart.js')).not.toBeChecked()
  await expect(seen('src/cart.test.js')).toBeChecked()
  await expect(change(page).getByText('1 of 4 files seen')).toBeVisible()
})
