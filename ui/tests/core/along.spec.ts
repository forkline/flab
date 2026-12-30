/** What a person adds to a message: the cards in Flab's own part, and what the engine gets of them. */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { visibly } from '../../tool/src/visibly.ts'
import { command, resize, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { asks, click, field, press, strip, talk, write } from './talking.ts'
import { add, choose, goToWork } from './work.ts'

const goes = (page: Page) => strip(page).getByRole('region', { name: 'What goes along' })
const adding = (page: Page) => goes(page).getByRole('button', { name: /^Add / })
const card = (page: Page, title: RegExp) => goes(page).getByRole('button', { name: title })
const exact = (page: Page) => goes(page).getByRole('region', { name: /^Exact text of/ })

/** What the engine got with each message. */
const prompts = (bench: Bench): string[] =>
  JSON.parse(readFileSync(bench.path('talk.json'), 'utf8')).prompts

/** Between the two marks of the first card. */
const marked = (prompt: string) => {
  const mark = prompt.match(/ between <(from-flab-[0-9a-f]+)>/)?.[1]
  return prompt.split(`\n\n<${mark}>\n`)[1]?.split(`\n</${mark}>\n`)[0]
}

/** A work item that is selected, and the form for a new conversation beside it. */
async function begin(page: Page, create: (options: object) => Promise<Bench>, talks: Turns) {
  const bench = await create({ talk: talks })
  await add(bench, 'Round\u200bing fails \u202ein the total')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await choose(page, /Round/)
  await command(page, 'New conversation')
  return bench
}

test('what is added is seen word for word, and goes to the engine as it was seen', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [[{ say: 'answered' }]])
  // Nothing goes along by itself, although something is selected.
  await expect(adding(page)).toBeVisible()
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await click(page, /^Add /)
  await expect(strip(page).getByRole('status').filter({ hasText: 'Added: ' })).toHaveText(
    /^Added: Work item: Round/,
  )
  const title = card(page, /^Work item: Round⟨200B⟩ing/)
  await expect(title).toHaveAttribute('aria-expanded', 'false')
  await title.click()
  // Some lines of it can be read, although the form for a new conversation is long.
  await expect.poll(async () => (await exact(page).boundingBox())?.height).toBeGreaterThan(60)
  await expect(exact(page)).toBeInViewport({ ratio: 0.9 })
  await expect(exact(page)).toContainText('Round⟨200B⟩ing fails ⟨202E⟩in the total')
  const seen = await exact(page).locator('pre').textContent()
  await expect(goes(page)).toContainText('marked as information')
  // Adding it again doesn't make a second card.
  await click(page, /^Add /)
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)

  await page.reload()
  await command(page, 'New conversation')
  await expect(card(page, /^Work item: Round/)).toBeVisible()
  await write(page, 'Why?')
  await expect(talk(page).getByRole('article', { name: /^Answer/ })).toContainText('answered')
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  const got = marked(prompts(bench)[0] as string) as string
  const [heading, , ...text] = got.split('\n')
  expect(visibly(heading as string)).toContain('Work item: Round⟨200B⟩ing')
  expect(got).toContain('Round\u200bing fails \u202ein the total')
  expect(visibly(text.join('\n'))).toBe(seen)
  await expect(talk(page).getByRole('article', { name: /^You, / })).toContainText('Why?')
  // The conversation goes on showing it, word for word, also when the thing has changed.
  const sent = talk(page).getByRole('article', { name: /^You, / })
  await sent.getByText(/^With it: Work item: Round⟨200B⟩ing/).click()
  await expect(sent.locator('pre')).toHaveText(seen as string)
})

test('a card is taken away with the keyboard, and keys after a tool don’t add one', async ({
  page,
  create,
}) => {
  await begin(page, create, [])
  // The keyboard is in the list, where it was clicked.
  await choose(page, /Round/)
  await expect(adding(page)).not.toHaveAttribute('aria-disabled', 'true')
  await adding(page).focus()
  await page.waitForTimeout(700)
  await page.keyboard.press('Enter')
  await expect(strip(page)).toContainText('Press Enter to use the keys here')
  await page.waitForTimeout(700)
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)

  await strip(page).getByRole('group', { name: 'State of the conversation' }).press('Enter')
  await expect(adding(page)).not.toHaveAttribute('aria-disabled', 'true')
  await adding(page).press('Enter')
  const title = card(page, /^Work item: Round/)
  await expect(title).toBeVisible()
  await title.press('Enter')
  await expect(exact(page)).toBeVisible()
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  const remove = goes(page).getByRole('button', { name: /^Remove “Work item/ })
  await expect(remove).not.toHaveAttribute('aria-disabled', 'true')
  await remove.press('Enter')
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await expect(adding(page)).toBeFocused()
  await expect(strip(page).getByRole('status').filter({ hasText: 'Removed: ' })).toBeAttached()
})

test('who writes while a card is on its way goes on writing', async ({ page, create }) => {
  await begin(page, create, [])
  // The button has its name, so what is asked from here on is for the press.
  await expect(adding(page)).not.toHaveAttribute('aria-disabled', 'true')
  const { promise, resolve: answer } = Promise.withResolvers<void>()
  await page.route('**/api/along', async (route) => {
    await promise
    await route.continue()
  })
  const asked = page.waitForRequest('**/api/along')
  await click(page, /^Add /)
  await asked
  await field(page).click()
  await page.keyboard.type('Why is ')
  answer()
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
  await page.keyboard.type('it wrong?')
  await expect(field(page)).toHaveValue('Why is it wrong?')
  await expect(field(page)).toBeFocused()
})

test('a click that comes too early adds nothing', async ({ page, create }) => {
  await begin(page, create, [])
  // Right after it appeared.
  await adding(page).click({ force: true })
  await page.waitForTimeout(800)
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await click(page, /^Add /)
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
})

test('a message that waits keeps its cards, and they come back with it', async ({
  page,
  create,
}) => {
  await begin(page, create, [[Bench.until('go'), { say: 'done' }]])
  await write(page, 'First')
  await expect(press(page, 'Stop')).toBeVisible()
  await click(page, /^Add /)
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
  await write(page, 'Second')
  const waiting = strip(page).getByRole('list', { name: 'Messages that wait to be sent' })
  await expect(waiting).toContainText('With it: Work item: Round')
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await click(page, /^Take back/)
  await expect(field(page)).toHaveValue('Second')
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
})

for (const [width, height] of [
  [390, 844],
  [360, 640],
  [1360, 820],
] as const) {
  test(`a card pushes neither a question nor the field out of view, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    const bench = await begin(page, create, [[Bench.until('go'), asks('make'), 'answered']])
    await write(page, 'First')
    await expect(press(page, 'Stop')).toBeVisible()
    await page.setViewportSize({ width, height })
    await click(page, /^Add /)
    await card(page, /^Work item: Round/).click()
    await expect(field(page)).toBeInViewport({ ratio: 1 })
    await expect(press(page, 'Send')).toBeInViewport({ ratio: 1 })

    bench.let('go')
    const question = strip(page).getByRole('article', { name: /wants to/ })
    for (const name of ['No', 'Allow once', 'Allow here'])
      await expect(question.getByRole('button', { name, exact: true })).toBeInViewport({ ratio: 1 })
    await expect(field(page)).toBeInViewport({ ratio: 1 })
    await expect(press(page, 'Stop')).toBeInViewport({ ratio: 1 })
    // Where there isn't room for both, the cards are one line.
    if (width < 760) {
      await expect(goes(page)).toBeHidden()
      const line = strip(page).getByText('1 card goes along.', { exact: true })
      await expect(line).toBeInViewport({ ratio: 1 })
      // With the field open, “Send” is there, so how many cards it takes is in sight too.
      await field(page).click()
      await expect(press(page, 'Send')).toBeInViewport({ ratio: 1 })
      const count = strip(page).getByText('1 card goes along.', { exact: true })
      await expect(count).toBeInViewport({ ratio: 1 })
    }
  })
}

test('that a command gets only the numbers of the cards is said at the field', async ({
  page,
  create,
}) => {
  await begin(page, create, [])
  const said = strip(page).getByText('the agent reads the card')
  await field(page).fill('/greet me')
  await expect(said).toHaveCount(0)
  await click(page, /^Add /)
  await expect(said).toHaveText('/greet gets only the card’s number, and the agent reads the card.')
  await field(page).fill('Why /greet?')
  await expect(said).toHaveCount(0)
})

test('the button names what it adds, and a tool that changes it doesn’t hold “Remove” back', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await add(bench, 'Round each line')
  await add(bench, 'Send the receipt')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await choose(page, /Round each/)
  await command(page, 'New conversation')
  await expect(adding(page)).toHaveAccessibleName('Add Work item: Round each line')
  await click(page, /^Add /)
  const remove = goes(page).getByRole('button', { name: /^Remove “/ })
  await expect(remove).not.toHaveAttribute('aria-disabled', 'true')
  // What the two buttons say right when the first one names the other item. It waits only for a
  // moment, and a busy computer can be later than that to look.
  await goes(page).evaluate((goes) => {
    const atOnce = new Promise((resolve) => {
      const observer = new MutationObserver(() => {
        const adds = goes.querySelector('button.add')
        if (!adds?.textContent?.includes('Send the receipt')) return
        observer.disconnect()
        const removes = goes.querySelector('button[aria-label^="Remove “"]')
        resolve([adds.getAttribute('aria-disabled'), removes?.getAttribute('aria-disabled')])
      })
      observer.observe(goes, { subtree: true, childList: true, characterData: true })
    })
    Object.assign(window, { atOnce })
  })
  await choose(page, /Send the/)
  await expect(adding(page)).toHaveAccessibleName('Add Work item: Send the receipt')
  // What the button says is new, so it waits. What is on the cards isn’t.
  expect(
    await page.evaluate(() => (window as unknown as { atOnce: Promise<unknown> }).atOnce),
  ).toEqual(['true', 'false'])
  await expect(remove).toHaveAttribute('aria-disabled', 'false')
})

/** An own copy of the list of work items, which selects several things at once. */
const selecting = `import { connect } from '@forkline/flab-tool'

const view = await connect()
for (const count of [2, 11]) {
  const button = document.createElement('button')
  button.textContent = \`Select \${count}\`
  button.onclick = () => {
    for (let number = 0; number < 11; number++) {
      const ref = number < count ? { connection: 'local', kind: 'flab/work', id: ids[number] } : null
      view.select(\`w\${number}\`, ref)
    }
  }
  document.body.append(button)
}
`

test('several things are listed by name, and more than 10 are refused before the press', async ({
  page,
  create,
}) => {
  test.setTimeout(90_000)
  const bench = await create({ talk: [] })
  const ids: string[] = []
  for (let number = 0; number < 11; number++) ids.push(await add(bench, `Thing ${number}`))
  await bench.serve(undefined, [])
  await bench.open(page)
  await page.evaluate(() => {
    location.hash = 'tools'
  })
  await page.getByRole('button', { name: 'Make your own copy of Work items', exact: true }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Make the copy' }).click()
  await expect(
    page.getByRole('button', { name: 'Back to the original of Work items', exact: true }),
  ).toBeVisible()
  const selects = ids.map((_, number) => `w${number}: flab/work`).join(', ')
  bench.write(
    'flab/tools/work-list/extension.yaml',
    `kind: tool\ntitle: Work items\nselects: { ${selects} }\nreads: [flab/work]\n`,
  )
  bench.write('flab/tools/work-list/main.ts', `const ids = ${JSON.stringify(ids)}\n${selecting}`)
  await goToWork(page)
  await command(page, 'New conversation')
  const select = (name: string) => tool(page, 'Work items').getByRole('button', { name })
  await expect(select('Select 2')).toBeVisible({ timeout: 30_000 })

  await select('Select 2').click()
  await expect(adding(page)).toHaveAccessibleName('Add 2 things')
  // Also on a phone, where the names take the room of the row, it says how many cards go along.
  await click(page, /^Add /)
  await resize(page, { width: 390, height: 844 })
  await page.getByText('Conversation', { exact: true }).first().click()
  await expect(strip(page).getByText('2 cards go along.', { exact: true })).toBeInViewport()
  await resize(page, { width: 1360, height: 820 })
  const high = (await goes(page).boundingBox())?.height
  await expect(adding(page)).toHaveAccessibleName('Add 2 things')
  const listed = goes(page).getByRole('list', { name: 'What would be added' })
  await expect(listed.getByRole('listitem')).toHaveText([
    'Work item: Thing 0',
    'Work item: Thing 1',
  ])

  await select('Select 11').click()
  const refused = goes(page).getByRole('button', { name: 'At most 10 at once' })
  await expect(refused).toHaveAttribute('aria-disabled', 'true')
  await expect(listed).toHaveText('11 things are selected')
  // Whatever is selected, nothing around it moves.
  expect((await goes(page).boundingBox())?.height).toBe(high)

  // After a reload the card is there and nothing is selected. Selecting mustn't move it.
  await page.reload()
  await command(page, 'New conversation')
  const kept = goes(page).getByRole('button', { name: /^Work item: Thing 0/ })
  await expect(kept).toBeVisible()
  await expect(select('Select 2')).toBeVisible()
  await expect(goes(page).getByRole('button', { name: /^Add / })).toHaveCount(0)
  const before = await kept.boundingBox()
  await select('Select 2').click()
  await expect(adding(page)).toHaveAccessibleName('Add 2 things')
  expect((await kept.boundingBox())?.y).toBe(before?.y)
})

test('nothing hides on a card, and Flab says outside of the text what isn’t shown', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  const text = [
    'Look\u00a0at\u2800this\ue000 and at the rounding of each line on the receipt of the shop',
    '[… Flab left out 5 bytes here …]',
    '\n'.repeat(2000),
    'Below the empty lines',
    'a line of the log\n'.repeat(2000),
  ].join('\n')
  await add(bench, text)
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await choose(page, /Look/)
  await command(page, 'New conversation')
  // A long title is cut, on the button and on the card, and all of both is in sight.
  await resize(page, { width: 390, height: 844 })
  await expect(adding(page)).toBeInViewport({ ratio: 1 })
  await click(page, /^Add /)
  const title = card(page, /^Work item: Look/)
  await expect(title).toBeInViewport({ ratio: 1 })
  // The title has the width, and how much there is comes below it.
  expect((await title.boundingBox())?.height).toBeLessThan(70)
  const remove = goes(page).getByRole('button', { name: /^Remove “/ })
  await expect(remove).toBeInViewport({ ratio: 1 })
  // How much there is, also while it is closed.
  await expect(title).toContainText(/\d+ kB, \d+ lines/)
  await title.click()
  await expect(exact(page)).toContainText('Look⟨00A0⟩at⟨2800⟩this⟨E000⟩')
  await expect(exact(page)).toContainText(/⟨20\d\d empty lines⟩/)
  const note = goes(page).getByText(/^Shown here are only the beginning and the end/)
  await expect(note).toContainText(/About\s+\d+\s+kB of the middle/)
  await expect(exact(page)).not.toContainText('Shown here are only')
})

test('a card that doesn’t come back is named, and the newer one stays', async ({
  page,
  create,
}) => {
  await begin(page, create, [[Bench.until('go'), { say: 'done' }]])
  await write(page, 'First')
  await expect(press(page, 'Stop')).toBeVisible()
  await click(page, /^Add /)
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
  await write(page, 'Second')
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await click(page, /^Add /)
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
  await expect(async () => {
    // Taking back may only be late, and then there is no button for a second press.
    const take = press(page, /^Take back/)
    if ((await take.count()) > 0) await take.click({ timeout: 5_000 })
    await expect(field(page)).toHaveValue('Second', { timeout: 2_000 })
  }).toPass()
  await expect(strip(page)).toContainText('Not put back, because a newer card is there')
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)

  // And with ten other cards in the field, there is no room.
  await write(page, 'Third')
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  await field(page).fill('Fourth')
  await page.evaluate(() => {
    for (const name of Object.keys(localStorage)) {
      const value = localStorage.getItem(name) ?? ''
      if (!value.includes('Fourth')) continue
      const along = Array.from({ length: 10 }, (_, n) => ({ title: `Other ${n}`, text: 'x' }))
      localStorage.setItem(name, JSON.stringify({ ...JSON.parse(value), along }))
    }
  })
  await page.reload()
  await expect(goes(page).getByRole('listitem')).toHaveCount(10)
  // A press on something that still moves doesn't count.
  const take = strip(page).getByRole('button', { name: /^Take back/ })
  await expect(async () => {
    if ((await take.count()) > 0) await take.click({ timeout: 5_000 })
    const said = 'at most 10 cards go with a message: “Work item:'
    await expect(strip(page)).toContainText(said, { timeout: 2_000 })
  }).toPass()
  await expect(goes(page).getByRole('listitem')).toHaveCount(10)
})

test('one request at a time names the selection, and then only the latest one', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  const first = await add(bench, 'Round each line')
  await add(bench, 'Send the receipt')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await command(page, 'New conversation')
  // What is selected by now has its name.
  await choose(page, /Send the/)
  await expect(adding(page)).toHaveAccessibleName('Add Work item: Send the receipt')
  const asked: string[] = []
  let answer = () => {}
  const held = new Promise<void>((resolve) => {
    answer = resolve
  })
  await page.route('**/api/along', async (route) => {
    asked.push(route.request().postDataJSON().things[0].id)
    await held
    await route.continue()
  })
  await choose(page, /Round each/)
  await expect.poll(() => asked.length).toBe(1)
  for (const name of [/Send the/, /Round each/, /Send the/, /Round each/, /Send the/])
    await choose(page, name)
  await page.waitForTimeout(500)
  expect(asked).toEqual([first])
  answer()
  await expect(adding(page)).toHaveAccessibleName('Add Work item: Send the receipt')
  await expect.poll(() => asked.length).toBe(2)
})
