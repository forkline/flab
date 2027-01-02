/** A tool that an agent made opens by itself, so nothing that it does may reach further than it. */
import { existsSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { oneProcess, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench as Benches } from './bench.ts'
import { line as fullLine, uses } from './contexts.ts'
import { dialog, form } from './forms.ts'
import {
  begin,
  card,
  crate,
  done,
  isFirefox,
  large,
  line,
  mine,
  onlyLarge,
  pressable,
  shown,
  shows,
} from './previewing.ts'
import { floor, greedy, hangs, noAllowlist, pushy, thief } from './previews.ts'
import { click, ended, field, more, press, talk as said, strip, write } from './talking.ts'

/** The address names the conversation, and with that it is shown. Nobody has to choose it. */
async function isBack(page: Page) {
  await expect(page).toHaveURL(/#mine\/conversation\/\w+$/)
  await expect(
    said(page).getByRole('heading', { name: 'Show my runs as a factory floor', level: 1 }),
  ).toBeVisible()
}

/** Loads the page anew, which shows the same conversation again. */
async function again(page: Page) {
  const address = page.url()
  await page.reload()
  await isBack(page)
  expect(page.url()).toBe(address)
}

/**
 * How high the panel in the card of a preview is from now on, with each change, and 0 in a frame without
 * it. The page itself looks, since the preview takes the place of a panel with the same name: Playwright
 * finds the one, and it can be gone before it is measured.
 */
async function panelHeights(page: Page, title: string) {
  const seen = await page.evaluateHandle((title) => {
    const heights: number[] = []
    const look = () => {
      const card = document.querySelector(`section[aria-label="Preview of “${title}”"]`)
      const panel = card?.querySelector(`section[aria-label="${title}"]`)
      const height = panel?.getBoundingClientRect().height ?? 0
      if (card && height !== heights.at(-1)) heights.push(height)
      requestAnimationFrame(look)
    }
    look()
    return heights
  }, title)
  return () => seen.jsonValue()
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
  // Two wait, one with the line and its command for the first yes. All others have their answer.
  await expect(out).toHaveText(/^(?!.*"waits".*"waits".*"waits").*"waits".*"waits"/)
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
  expect(answers[11]).toBe('waits')
  await expect(slot(page, 'Greedy')).toContainText('This tool wants to run the command touch')

  await expect(page.locator('dialog[open]')).toHaveCount(0)
  expect(page.url()).toBe(opened)
  await done(page, bench, 1)
  // What the page keeps about conversations that were on the screen isn't the tool's. The command was
  // asked for and didn't run, as is looked at below.
  expect(asked.filter((one) => !one.includes('/flab%2Fopened/'))).toEqual([
    'POST /api/tools/greedy/commands/touch/run',
  ])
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
  await expect(shown(page, 'Factory floor').getByRole('button', { name: /Round/ })).toBeVisible()
  // Flab lets no tool have the keyboard within 0.4 seconds of a press. No hand is that fast.
  await page.waitForTimeout(500)
  await expect(async () => {
    await page.keyboard.press('Tab')
    expect(
      await page.evaluate(
        () =>
          (document.activeElement?.shadowRoot?.activeElement ?? document.activeElement)?.localName,
      ),
    ).toBe('iframe')
  }).toPass()
  await page.keyboard.press('Enter')
  await pressable(page, 'Answer it')
  await page.keyboard.press('Tab')
  await expect(await pressable(page, 'Leave it')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(line(page)).toHaveCount(0)
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (document.activeElement?.shadowRoot?.activeElement ?? document.activeElement)?.localName,
      ),
    )
    .toBe('iframe')
  // Where the browser doesn't say where somebody pressed, there is no second line.
  if (isFirefox(page)) {
    await page.waitForTimeout(500)
    await page.keyboard.press('Enter')
    await page.waitForTimeout(2_000)
    return expect(line(page)).toHaveCount(0)
  }
  // Until the press on Flab's own button is so long ago that it can't be the one that counts.
  await page.waitForTimeout(6_500)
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
  if (isFirefox(page)) {
    // Nobody can tell there that this one was in the preview.
    await page.waitForTimeout(2_000)
    expect(page.url()).toBe(here)
  } else await expect(page).not.toHaveURL(here)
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
  if (browserName === 'firefox') await large(page)
  else {
    // It has no room here, so what opens it large is in sight, as a whole.
    await crate(page).click()
    const larger = await pressable(page, 'Open large')
    await expect(larger).toBeInViewport({ ratio: 1 })
    // It stays there when something around it takes its room.
    await page.setViewportSize({ width: 390, height: 560 })
    await page.waitForTimeout(300)
    await expect(larger).toBeInViewport({ ratio: 1 })
    // And who scrolls it away has it away.
    await line(page).evaluate((words) => {
      for (let box = words.parentElement; box; box = box.parentElement) box.scrollTop = 0
    })
    await page.waitForTimeout(300)
    await expect(larger).not.toBeInViewport({ ratio: 1 })
    await page.setViewportSize({ width: 390, height: 844 })
    await larger.scrollIntoViewIfNeeded()
    await page.waitForTimeout(700)
    await (await pressable(page, 'Open large')).click()
    await onlyLarge(page)
  }
  const floorHere = shown(page, 'Factory floor').getByRole('button', { name: /Round/ })
  await expect(floorHere).toBeVisible()
  await floorHere.click()
  // Only a press that is certain brings the line into sight, and there is none in Firefox.
  if (browserName === 'firefox') await line(page).locator('..').scrollIntoViewIfNeeded()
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
  const heights = await panelHeights(page, 'Factory floor')
  bench.let('written')
  await expect(card(page, 'Factory floor')).toBeVisible()
  await page.keyboard.type('two ')
  await expect(crate(page)).toBeVisible()
  await page.keyboard.type('three')
  expect(await place()).toEqual(before)
  await expect(field(page)).toHaveValue('One two three')
  await expect(field(page)).toBeFocused()
  // From when there is a place for it, that is as high as with the preview in it.
  const [height, ...others] = await heights()
  expect(height).toBeGreaterThan(0)
  expect(others).toEqual([])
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
  await expect
    .poll(() =>
      page.evaluate(
        () =>
          (document.activeElement?.shadowRoot?.activeElement ?? document.activeElement)?.localName,
      ),
    )
    .toBe('iframe')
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
  await expect(card(page, 'Factory floor')).toContainText('This tool isn’t responding.')
  await again(page)
  await expect(card(page, 'Factory floor')).toContainText(
    'This preview stopped working the last time, so Flab didn’t open it by itself.',
  )
  await expect(page.getByTitle('Factory floor', { exact: true })).toHaveCount(0)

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

test('a preview that works in one tab opens in a copy of that tab too', async ({
  page,
  create,
}) => {
  const { bench } = await begin(page, create, [[shows('floor', floor), { say: 'Here it is.' }]])
  await done(page, bench, 1)
  await mine(page)
  await expect(crate(page)).toBeVisible()
  // As a browser does it when somebody duplicates a tab.
  const nameOf = (one: Page) => one.evaluate(() => sessionStorage.getItem('this tab'))
  const name = await nameOf(page)
  const copy = await page.context().newPage()
  await copy.addInitScript((name) => {
    if (window.top === window && !sessionStorage.getItem('this tab'))
      sessionStorage.setItem('this tab', name ?? '')
  }, name)
  await copy.goto(page.url())
  await isBack(copy)
  await expect(crate(copy)).toBeVisible()
  expect(await nameOf(copy)).not.toBe(name)
  expect(await nameOf(page)).toBe(name)
  // It keeps its new name, and both go on.
  await again(copy)
  await expect(crate(copy)).toBeVisible()
  await expect(crate(page)).toBeVisible()
  await copy.close()
})

test('one that hung opens when you say so', async ({ page, create, browserName }) => {
  test.skip(browserName !== 'chromium', oneProcess)
  const { bench } = await begin(page, create, [[shows('floor', hangs), { say: 'Here it is.' }]])
  await done(page, bench, 1)
  await expect(card(page, 'Factory floor')).toContainText('This tool isn’t responding.')
  await again(page)
  await expect(page.getByTitle('Factory floor', { exact: true })).toHaveCount(0)
  await click(page, 'Open it anyway')
  // One that hangs answers nothing, also not what a test asks it. So Flab's page has to say it.
  await expect(page.getByTitle('Factory floor', { exact: true })).toBeVisible()
  await expect(card(page, 'Factory floor')).toContainText('This tool isn’t responding.')
})

test('where a tool can send what it reads, Flab asks once for each conversation', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName === 'webkit', 'It is the window of Flab, which keeps tools offline itself')
  await page.addInitScript(noAllowlist)
  const { bench } = await begin(page, create, [
    [shows('floor', floor), { say: 'Here it is.' }, uses(85_000)],
    [shows('another', floor), { say: 'And another one.' }],
    [shows('floor', floor), { say: 'In the second conversation.' }],
  ])
  await done(page, bench, 1)
  await expect(card(page, 'Factory floor')).toContainText(
    'can’t keep a tool from sending what it reads. Show it with your work, or with made-up data?',
  )
  await expect(page.getByTitle('Factory floor', { exact: true })).toHaveCount(0)
  await expectReadable(page)
  // That the context gets full gives way to the question.
  const heard = strip(page).getByRole('status').filter({ hasText: 'The context gets full.' })
  await expect(heard).toHaveCount(1)
  await expect(fullLine(page)).toHaveCount(0)
  await click(page, 'With made-up data')
  await expect(fullLine(page)).toBeVisible()
  const crates = tool(page, 'Factory floor').getByRole('button')
  await expect(crates.first()).toBeVisible()
  await expect(card(page, 'Factory floor')).toContainText('Preview, made-up data')
  await expect(crate(page)).toHaveCount(0)
  // It can be tried, and changes only what is made up. Large, where there is room for what it says.
  await large(page)
  await shown(page, 'Factory floor').locator('.waits').first().click()
  await expect(line(page)).toContainText('nothing of yours would change')
  await line(page).locator('..').scrollIntoViewIfNeeded()
  await (await pressable(page, 'Go on')).click()
  await expect(line(page)).toHaveCount(0)
  await page.getByRole('link', { name: 'Back to “Morning”' }).click()
  await expect(field(page)).toBeVisible()
  // Its page stays open behind the workspace otherwise, with the preview in it.
  await again(page)

  // Neither for the next tool, nor after a reload.
  await write(page, 'Another one')
  await done(page, bench, 2)
  await expect(crates.first()).toBeVisible()
  await again(page)
  await expect(crates.first()).toBeVisible()
  await click(page, 'Show it with my work')
  await expect(crate(page)).toBeVisible()

  await more(page, 'New conversation')
  await write(page, 'Once more, from the start')
  await expect(press(page, 'With my work')).toBeVisible()
  await expect(page.getByTitle('Factory floor', { exact: true })).toHaveCount(0)
})

test('one yes is for the commands of all that a conversation makes', async ({ page, create }) => {
  const lister = (title: string, says: string) => ({
    'extension.yaml': `kind: tool\ntitle: ${title}\ncommands: { list: echo ${says}, other: echo ${says} too }\n`,
    'main.ts': `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const show = async () => {
  const both = await Promise.all([flab.run('list'), flab.run('other')])
  const text = both.map((one) => one.result === "done" ? one.output.trim() : one.result).join(', ')
  document.body.replaceChildren(again, text)
}
const again = document.createElement('button')
again.textContent = 'Again'
again.onclick = show
void show()
`,
  })
  const { bench } = await begin(page, create, [
    [shows('lister', lister('Lister', 'one')), { say: 'Here it is.' }],
    [shows('lister', lister('Lister', 'two')), { say: 'It says two.' }],
    [shows('counter', lister('Counter', 'three')), { say: 'Another one.' }],
  ])
  await done(page, bench, 1)
  await mine(page)
  // Nothing ran before somebody said yes, also not after a reload.
  // It starts both at once, and the question that arrives first stays on the screen.
  await expect(slot(page, 'Lister')).toContainText(/wants to run the command (list|other)/)
  await again(page)
  await slot(page, 'Lister').getByRole('button', { name: 'Look at it' }).click()
  await expect(dialog(page)).toContainText('echo one')
  await expect(dialog(page)).toContainText('for all commands of the tools that are made here')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  // Both waited, and the yes was for both.
  await expect(tool(page, 'Lister').getByText('one, one too')).toBeVisible()
  await expect(slot(page, 'Lister')).not.toContainText('wants to run')

  await write(page, 'Say two')
  await expect(tool(page, 'Lister').getByText('two, two too')).toBeVisible()
  await done(page, bench, 2)
  await write(page, 'Make another one')
  await expect(tool(page, 'Counter').getByText('three, three too')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
  await expect(line(page)).toHaveCount(0)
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
