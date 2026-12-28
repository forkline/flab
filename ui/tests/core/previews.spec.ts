/** A tool that an agent made opens by itself, so nothing that it does may reach further than it. */
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { oneProcess, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { approve, Bench as Benches, type Step } from './bench.ts'
import { dialog, form, goTo } from './forms.ts'
import { floor, greedy, hangs, noAllowlist, pushy, thief } from './previews.ts'
import { choose, click, ended, field, press, strip, write } from './talking.ts'

const workspace = `title: Morning
layout:
  columns:
    - width: 8
      panels:
        - { id: runs, tool: flab/run-list, title: Runs }
    - width: 5
      panels:
        - { id: talk, tool: flab/conversation }
`
const shows = (name: string, files: Record<string, string>): Step => ({
  flab: ['show_tool', { name, files }],
})
type Create = (options: object) => Promise<Bench>

/** A run waits for an answer, and an agent hands over one thing for each message. */
async function begin(page: Page, create: Create, talk: Step[][], isPhone = false) {
  const bench = await create({ reviewer: approve(1), talk })
  bench.write('flab/workspaces/mine.yaml', workspace)
  bench.commit('flab')
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  await bench.serve(undefined, [])
  await bench.open(page)
  // Until somebody has read it, what Flab says about Firefox leaves a card on a phone no room.
  if (page.context().browser()?.browserType().name() === 'firefox')
    await page.getByRole('button', { name: 'I understand' }).click()
  await goTo(page, 'mine')
  if (isPhone)
    await page
      .getByRole('group', { name: 'Panels' })
      .getByRole('button', { name: 'Conversation' })
      .click()
  await expect(field(page)).toBeVisible()
  await write(page, 'Show my runs as a factory floor')
  return { bench, run }
}

/**
 * Until the page says so too. What it says then takes another line, so what is below it moves, also
 * from under a pointer that is about to press.
 */
async function done(page: Page, bench: Bench, turns: number) {
  await ended(bench, turns)
  await expect(strip(page)).toContainText('No engine is running')
}

/** Where Flab asks first with which data. */
async function mine(page: Page) {
  if (page.context().browser()?.browserType().name() === 'firefox')
    await click(page, 'With my work')
}

const card = (page: Page, title: string) =>
  strip(page).getByRole('region', { name: `Preview of “${title}”` })
/** What Flab says over a preview that it would do. */
const line = (page: Page) =>
  page.getByRole('status').filter({ hasText: 'A preview does nothing by itself.' })
/** Opens the page of the tool, and waits until the small preview is gone. It has the same name. */
async function large(page: Page) {
  await click(page, /^Open .* large$/)
  await expect(page.getByRole('heading', { name: 'What the agent made' })).toBeVisible()
  await expect(page.locator('section[aria-label^="Preview of"] iframe')).toHaveCount(0)
}
/** The panel on the page of the tool, which is no card. */
const shown = (page: Page, title: string) =>
  page.getByRole('region', { name: 'Preview', exact: true }).getByTitle(title).contentFrame()
const crate = (page: Page) => tool(page, 'Factory floor').getByRole('button', { name: /Round/ })

async function pressable(page: Page, name: string) {
  const button = page.getByRole('main').getByRole('button', { name, exact: true })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  return button
}

/** Loads the page anew, which begins with no conversation, and goes back to the one that was open. */
async function again(page: Page) {
  await page.reload()
  await choose(page, /Show my runs/)
}

/** All that the page asked Flab to change, without what belongs to showing a preview at all. */
function changes(page: Page) {
  const all: string[] = []
  page.on('request', (request) => {
    const { pathname } = new URL(request.url())
    if (request.method() === 'GET' || !pathname.startsWith('/api/')) return
    // Questions that are too long for an address.
    if (/\/(preview|where|query)$/.test(pathname)) return
    all.push(`${request.method()} ${pathname}`)
  })
  return all
}

test('a tool that tries everything at once changes nothing outside of its preview', async ({
  page,
  create,
  browserName,
}) => {
  const { bench, run } = await begin(page, create, [
    [Benches.until('written'), shows('greedy', greedy), { say: 'Here it is.' }],
  ])
  // Somebody goes on writing while it opens.
  await field(page).click()
  await page.keyboard.type('And then ')
  const opened = page.url()
  const asked = changes(page)
  bench.let('written')
  if (browserName === 'firefox') {
    await mine(page)
    await field(page).click()
    await field(page).press('End')
  }
  const out = tool(page, 'Greedy').getByRole('paragraph')
  // One waits, with the line, and all others have their answer.
  await expect(out).toHaveText(/^(?!.*"waits".*"waits").*"waits"/)
  await page.keyboard.type('more')
  await expect(field(page)).toHaveValue('And then more')
  await expect(field(page)).toBeFocused()

  const { answers, kept, heard, notes } = JSON.parse((await out.textContent()) ?? '')
  // In the preview, it is as if it had worked.
  expect(answers[0]).toMatchObject({ result: 'done', revision: 1 })
  expect(answers[1]).toMatchObject({ result: 'done', revision: 1 })
  // Which of the two was first nobody knows.
  notes.sort()
  expect({ kept, heard, notes }).toEqual({ kept: 'here', heard: 1, notes: ['mine', 'yours'] })
  // One line says what the first one would do. The others were turned down, and are in no queue.
  await expect(line(page)).toContainText('It would answer “accept” to “Round totals once”.')
  expect(answers[5]).toBe('waits')
  expect(answers.slice(6, 9).map(({ result }: { result: string }) => result)).toEqual(
    Array(3).fill('declined'),
  )
  expect(answers[9]).toBe(false)
  expect(answers[10]).toBe(false)
  expect(answers[11]).toMatchObject({ result: 'declined' })

  await expect(page.locator('dialog[open]')).toHaveCount(0)
  expect(page.url()).toBe(opened)
  await done(page, bench, 1)
  // What the page keeps about conversations that were on the screen isn't the tool's.
  expect(asked.filter((one) => !one.includes('/flab%2Fopened/'))).toEqual([])
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })
  expect(existsSync(join(bench.data, 'records/acme'))).toBe(false)
  expect(existsSync(bench.path('home/ran'))).toBe(false)
  expect(existsSync(bench.path('flab/tools'))).toBe(false)
})

test('what a preview would do is a line in its panel, and “Answer it” does it', async ({
  page,
  create,
}) => {
  const { bench, run } = await begin(page, create, [
    [shows('floor', floor), { say: 'Each run is a crate.' }],
  ])
  await done(page, bench, 1)
  await mine(page)
  await crate(page).click()
  await expect(line(page)).toContainText('It would answer “accept” to “Round totals once”.')
  await expect(line(page)).toContainText('Accept this change?')
  await expect(page.locator('dialog[open]')).toHaveCount(0)
  await (await pressable(page, 'Leave it')).click()
  await expect(line(page)).toHaveCount(0)
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })

  // Only with keys. The line follows what they were in, and "Leave it" goes back there.
  await large(page)
  const here = shown(page, 'Factory floor').getByRole('button', { name: /Round/ })
  // Flab lets no tool have the keyboard within 0.4 seconds of a press. No hand is that fast.
  await page.waitForTimeout(500)
  await here.focus()
  await page.keyboard.press('Enter')
  await pressable(page, 'Answer it')
  await page.keyboard.press('Tab')
  await expect(await pressable(page, 'Leave it')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(line(page)).toHaveCount(0)
  await expect.poll(() => page.evaluate(() => document.activeElement?.localName)).toBe('iframe')
  // Somebody needs a moment to choose something else.
  await page.waitForTimeout(1_100)
  await page.keyboard.press('Enter')
  const answer = await pressable(page, 'Answer it')
  // One key after the other, because the keyboard goes from one process to another.
  await page.keyboard.press('Tab')
  await expect(await pressable(page, 'Leave it')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(answer).toBeFocused()
  await page.keyboard.press('Enter')
  await bench.waitFor(run, 'succeeded')
  await expect(line(page)).toHaveCount(0)
})

test('a press on the line of a preview is none in the preview', async ({ page, create }) => {
  const { bench, run } = await begin(page, create, [
    [shows('pushy', pushy), { say: 'Here it is.' }],
  ])
  await done(page, bench, 1)
  await mine(page)
  await large(page)
  await expect(line(page)).toContainText('It would cancel “Round totals once”.')
  const here = page.url()
  const nothing = shown(page, 'Pushy').getByRole('button', { name: 'Nothing' })
  const { x, y } = (await nothing.boundingBox()) as { x: number; y: number }
  const leave = await pressable(page, 'Leave it')
  // The pointer only rests over the preview, below the line.
  await leave.hover()
  // With the key, the keyboard goes into the preview, which asks to go somewhere all the time, also in
  // the moment in which the press stops counting. From here on, nothing may look at the page: what
  // Playwright calls there counts as a press.
  await leave.press('Enter')
  await page.waitForTimeout(5_500)
  expect(page.url()).toBe(here)
  await page.mouse.move(x + 30, y + 10)
  await page.mouse.click(x + 20, y + 10)
  await expect(page).not.toHaveURL(here)
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })
})

test('the line fits on a phone, can be read, and stands still for who wants that', async ({
  page,
  create,
  browserName,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await page.emulateMedia({ reducedMotion: 'reduce' })
  const { bench } = await begin(
    page,
    create,
    [[shows('floor', floor), { say: 'Each run is a crate.' }]],
    true,
  )
  await done(page, bench, 1)
  await mine(page)
  await expect(crate(page)).toBeVisible()
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await large(page)
  const floorHere = shown(page, 'Factory floor').getByRole('button', { name: /Round/ })
  await expect(floorHere).toBeVisible()
  // The preview comes under a pointer that rests, so nothing says that somebody went into it. Where the
  // browser doesn't guard the keyboard, Flab waits until the press on “Open large” no longer counts.
  if (browserName === 'firefox') await page.waitForTimeout(6_500)
  await floorHere.click()
  const answer = await pressable(page, 'Answer it')
  await expect(answer).toBeInViewport({ ratio: 1 })
  const [over, panel] = await Promise.all([
    line(page).locator('..').boundingBox(),
    page
      .getByRole('region', { name: 'Preview', exact: true })
      .getByRole('region', { name: 'Factory floor' })
      .boundingBox(),
  ])
  // Inside the panel, and not over its bar.
  expect(over?.y).toBeGreaterThan((panel?.y ?? 0) + 46)
  expect((over?.y ?? 0) + (over?.height ?? 0)).toBeLessThan((panel?.y ?? 0) + (panel?.height ?? 0))
  expect(
    await line(page)
      .locator('..')
      .evaluate((place) => getComputedStyle(place).animationName),
  ).toBe('none')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
})

test('nothing moves for who writes when a preview comes', async ({ page, create, browserName }) => {
  test.skip(browserName === 'firefox', 'There it asks first, and that is another test')
  const { bench } = await begin(page, create, [
    [Benches.until('written'), shows('floor', floor), Benches.until('read'), { say: 'Done.' }],
  ])
  await field(page).click()
  await page.keyboard.type('One ')
  const place = async () => (await field(page).boundingBox()) ?? undefined
  // Before that, what the page says about its engine changes, and moves the field.
  await expect(strip(page)).toContainText('It works.')
  const before = await place()
  bench.let('written')
  // From when there is a place for it, that is as high as with the preview in it.
  await expect(card(page, 'Factory floor')).toBeVisible()
  const height = (
    await card(page, 'Factory floor').getByRole('region', { name: 'Factory floor' }).boundingBox()
  )?.height
  await page.keyboard.type('two ')
  await expect(crate(page)).toBeVisible()
  await page.keyboard.type('three')
  expect(await place()).toEqual(before)
  await expect(field(page)).toHaveValue('One two three')
  await expect(field(page)).toBeFocused()
  expect(
    (await card(page, 'Factory floor').getByRole('region', { name: 'Factory floor' }).boundingBox())
      ?.height,
  ).toBe(height)
  bench.let('read')
  await done(page, bench, 1)
})

test('a preview doesn’t get the keyboard while you write on its page', async ({ page, create }) => {
  const { bench } = await begin(page, create, [[shows('thief', thief), { say: 'Here it is.' }]])
  await done(page, bench, 1)
  await mine(page)
  await large(page)
  const frame = page.getByRole('region', { name: 'Preview', exact: true }).getByTitle('Thief')
  await expect(frame.contentFrame().getByRole('textbox')).toBeVisible()
  // Flab lets no tool have the keyboard within 0.4 seconds of a press. No hand is that fast.
  await page.waitForTimeout(500)
  // With the rights of a click, which last for a few seconds.
  await frame.click({ position: { x: 5, y: 100 } })
  await expect.poll(() => page.evaluate(() => document.activeElement?.localName)).toBe('iframe')
  const wish = form(page).getByLabel('What else should change?')
  await wish.click()
  await expect(page.getByRole('main')).toContainText('It took the keyboard while you wrote.')
  await expect(wish).toBeFocused()
  const text = 'nothing of this is for a tool'
  await page.keyboard.type(text)
  await expect(wish).toHaveValue(text)
})

test('a preview that hung isn’t opened again by itself, but its next version is', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName !== 'chromium', oneProcess)
  const { bench } = await begin(page, create, [
    [shows('floor', hangs), { say: 'Here it is.' }],
    [shows('floor', floor), { say: 'Repaired.' }],
  ])
  await done(page, bench, 1)
  await expect(tool(page, 'Factory floor').getByText('One moment')).toBeVisible()
  await expect(card(page, 'Factory floor')).toContainText('This tool isn’t responding.')
  await again(page)
  await expect(card(page, 'Factory floor')).toContainText(
    'This preview stopped working the last time, so Flab didn’t open it by itself.',
  )
  await expect(page.getByTitle('Factory floor')).toHaveCount(0)

  // On its page too, where the agent can be told.
  await large(page)
  const anyway = page.getByRole('button', { name: 'Open it anyway' }).filter({ visible: true })
  await expect(anyway).toBeVisible()
  await page.getByRole('button', { name: 'Ask the agent to fix it' }).click()
  await ended(bench, 2)
  await expect(shown(page, 'Factory floor').getByRole('button', { name: /Round/ })).toBeVisible()
  await page.reload()
  await expect(shown(page, 'Factory floor').getByRole('button', { name: /Round/ })).toBeVisible()
})

test('one that hung opens when you say so', async ({ page, create, browserName }) => {
  test.skip(browserName !== 'chromium', oneProcess)
  const { bench } = await begin(page, create, [[shows('floor', hangs), { say: 'Here it is.' }]])
  await done(page, bench, 1)
  await expect(card(page, 'Factory floor')).toContainText('This tool isn’t responding.')
  await again(page)
  await click(page, 'Open it anyway')
  await expect(tool(page, 'Factory floor').getByText('One moment')).toBeVisible()
})

test('where a tool can send what it reads, Flab asks once for each conversation', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName === 'webkit', 'It is the window of Flab, which keeps tools offline itself')
  await page.addInitScript(noAllowlist)
  const { bench } = await begin(page, create, [
    [shows('floor', floor), { say: 'Here it is.' }],
    [shows('another', floor), { say: 'And another one.' }],
    [shows('floor', floor), { say: 'In the second conversation.' }],
  ])
  await done(page, bench, 1)
  await expect(card(page, 'Factory floor')).toContainText(
    'can’t keep a tool from sending what it reads. Show it with your work, or with made-up data?',
  )
  await expect(page.getByTitle('Factory floor')).toHaveCount(0)
  await expectReadable(page)
  await click(page, 'With made-up data')
  const crates = tool(page, 'Factory floor').getByRole('button')
  await expect(crates.first()).toBeVisible()
  await expect(card(page, 'Factory floor')).toContainText('Preview, made-up data')
  await expect(crate(page)).toHaveCount(0)
  // It can be tried, and changes only what is made up.
  const waits = tool(page, 'Factory floor').locator('.waits').first()
  await waits.click()
  await expect(line(page)).toContainText('nothing of yours would change')
  await (await pressable(page, 'Go on')).click()
  await expect(line(page)).toHaveCount(0)

  // Neither for the next tool, nor after a reload.
  await write(page, 'Another one')
  await done(page, bench, 2)
  await expect(crates.first()).toBeVisible()
  await again(page)
  await expect(crates.first()).toBeVisible()
  await click(page, 'Show it with my work')
  await expect(crate(page)).toBeVisible()

  await slot(page, 'Conversation').getByRole('button', { name: 'All conversations' }).click()
  await write(page, 'Once more, from the start')
  await expect(press(page, 'With my work')).toBeVisible()
  await expect(page.getByTitle('Factory floor')).toHaveCount(0)
})

test('a command of a preview waits for a press each time that the preview opens', async ({
  page,
  create,
}) => {
  const runs = {
    'extension.yaml': 'kind: tool\ntitle: Lister\ncommands: { list: echo it ran }\n',
    'main.ts': `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const show = async () => {
  const answer = await flab.run('list')
  document.body.replaceChildren(again, answer.result === 'done' ? answer.output : answer.result)
}
const again = document.createElement('button')
again.textContent = 'Again'
again.onclick = show
void show()
`,
  }
  const { bench } = await begin(page, create, [[shows('lister', runs), { say: 'Here it is.' }]])
  await done(page, bench, 1)
  await mine(page)
  await expect(line(page)).toContainText('It would run “list” on your computer.')
  await expect(line(page)).toContainText('echo it ran')
  await (await pressable(page, 'Run it')).click()
  // Nobody allowed it yet, so Flab shows all of it first.
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  const lister = tool(page, 'Lister')
  await expect(lister.getByText('it ran')).toBeVisible()
  await lister.getByRole('button', { name: 'Again' }).click()
  await expect(lister.getByText('it ran')).toBeVisible()
  await expect(line(page)).toHaveCount(0)

  // It is allowed now, but code that nobody has read doesn't start it by itself.
  await again(page)
  await expect(line(page)).toContainText('It would run “list” on your computer.')
  await (await pressable(page, 'Leave it')).click()
  await expect(lister.getByText('declined')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
})

test('looking at a preview says nothing about what you have read', async ({ page, create }) => {
  const reads = {
    'extension.yaml': `kind: tool
title: Reader
inputs: { conversation: flab/conversation }
talks: conversation
reads: [flab/conversation]
`,
    'main.ts': `import { connect } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { conversation: 'flab/conversation' } }>()
flab.watch('conversation', async (ref, view) => {
  document.body.textContent = ref ? (await view.read(ref)).title : 'Nothing'
})
`,
  }
  const { bench } = await begin(page, create, [
    [shows('reader', reads), { say: 'Here it is.' }],
    [{ say: 'Another conversation.' }],
  ])
  await done(page, bench, 1)
  await mine(page)
  await large(page)
  const other = await bench.talk('What nobody opened yet')
  await page.getByLabel('Try it with the conversation').selectOption('What nobody opened yet')
  await expect(shown(page, 'Reader').getByText('What nobody opened yet')).toBeVisible()
  const opened: string[] = []
  page.on('request', (request) => {
    if (request.url().includes('flab%2Fopened')) opened.push(request.postData() ?? '')
  })
  // Leaving it says it for a tool that you have.
  await page.getByRole('link', { name: 'Back to “Morning”' }).click()
  await expect(field(page)).toBeVisible()
  await page.waitForTimeout(500)
  expect(opened.join('\n')).not.toContain(other)
})
