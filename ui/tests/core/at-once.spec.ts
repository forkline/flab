/**
 * What a person presses in a tool that they have happens at once, and Flab says what it was. Without
 * their press nothing does. See `docs/decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens`.
 */
import type { Locator, Page } from '@playwright/test'
import { command, slot, title, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { approve } from './bench.ts'
import { dialog, goTo } from './forms.ts'
import { addTickets, openTickets, setTickets, ticket } from './tickets.ts'
import { writeDay } from './today.ts'
import { add, dayIn, itemTitle } from './work.ts'

/** Has a button for each of these, and says what came of it. */
const buttons = (rest: string, does: Record<string, string>) => ({
  'extension.yaml': `kind: tool\ntitle: Remote\nwide: true\n${rest}`,
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const said = document.body.appendChild(document.createElement('p'))
const say = (one) => { said.textContent += (one?.result ?? String(one)) + '; ' }
const work = (id) => ({ connection: 'local', kind: 'flab/work', id })
let run
if (${rest.includes('flab/run')}) flab.watch(async (_, view) => { run = (await view.list('flab/run'))[0] })
const all = {
${Object.entries(does)
  .map(([name, code]) => `  ${JSON.stringify(name)}: async () => { ${code} },`)
  .join('\n')}
}
for (const [name, go] of Object.entries(all)) {
  const button = document.body.appendChild(document.createElement('button'))
  button.textContent = name
  button.onclick = go
}
`,
})

async function open(page: Page, bench: Bench, files: Record<string, string>) {
  for (const [name, text] of Object.entries(files)) bench.write(`flab/tools/remote/${name}`, text)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Remote')
}

async function begin(page: Page, bench: Bench, files: Record<string, string>) {
  await open(page, bench, files)
  await expect(remote(page).getByRole('button').first()).toBeVisible()
}

declare global {
  interface Window {
    /** When the first dialog came. */
    askedAt?: number
  }
}

const remote = (page: Page) => tool(page, 'Remote')
const press = (page: Page, name: string) =>
  remote(page).getByRole('button', { name, exact: true }).click()
const said = (page: Page) => remote(page).locator('p')
/** A tool does two things in three seconds at most, and each test wants to say its own. */
const later = (page: Page) => page.waitForTimeout(3_100)

test('an answer goes to the run with the press, and Flab says which', async ({ page, create }) => {
  const bench = await create({ reviewer: approve(1) })
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  await begin(
    page,
    bench,
    buttons('reads: [flab/run]\nrequests: [flab/run.answer, flab/run.cancel]\n', {
      Cancel: `say(await flab.request('flab/run.cancel', run.ref))`,
      Answer: `say(await flab.request('flab/run.answer', run.ref, { question: run.question.id, answer: 'accept' }))`,
    }),
  )
  // What can't be undone is still asked.
  await press(page, 'Cancel')
  await expect(dialog(page)).toContainText('Cancel “Round totals once”?')
  await dialog(page).getByRole('button', { name: 'Keep it' }).click()
  await expect(said(page)).toHaveText('declined; ')
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })

  // Until the press on Flab's own button is so long ago that it can't be the one that counts.
  await page.waitForTimeout(6_500)
  await press(page, 'Answer')
  await expect(said(page)).toHaveText('declined; done; ')
  await expect(dialog(page)).toHaveCount(0)
  await expect(page.getByText('You answered “accept” for “Round totals once”.')).toBeVisible()
  await bench.waitFor(run, 'succeeded')
  await page.getByRole('button', { name: 'Open it', exact: true }).click()
  await expect(page).toHaveURL(/#runs$/)
  await expect(title(page)).toHaveText('Round totals once')
})

test('an answer or going on needs a run, and says no more about what is none', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  const ask = (action: string, id: string) =>
    `const { result, reason } = await flab.request('${action}', work('${id}'), { question: 0, answer: 'accept' }); say(result + ': ' + reason)`
  await begin(
    page,
    bench,
    buttons('requests: [flab/run.answer, flab/run.resume]\n', {
      'Answer one there': ask('flab/run.answer', id),
      'Answer one not there': ask('flab/run.answer', 'not-there'),
      'Go on with one there': ask('flab/run.resume', id),
      'Go on with one not there': ask('flab/run.resume', 'not-there'),
    }),
  )
  let all = ''
  for (const name of ['Answer', 'Go on with'])
    for (const which of ['one there', 'one not there']) {
      await press(page, `${name} ${which}`)
      all += 'refused: This needs a run.; '
      await expect(said(page)).toHaveText(all)
      await later(page)
    }
  await expect(dialog(page)).toHaveCount(0)
})

test('a work item is made from a ticket that the tool may read', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  setTickets(bench, [ticket(318)])
  const address = 'https://github.com/acme/shop/issues/318'
  const make = (id: string, url: string) =>
    `const { result, reason } = await flab.request('flab/work.create', { connection: 'work', kind: 'flab/ticket', id: '${id}' }, { text: 'From a ticket', url: '${url}' }); say(result + ': ' + reason)`
  const does = {
    Known: make('acme/shop#318', address),
    'Another address': make('acme/shop#318', 'https://elsewhere.example/'),
    'Made up': make('acme/shop#7', address),
  }
  const requests = 'requests: [flab/work.create]\n'
  const other = buttons(`reads: [flab/ticket]\n${requests}`, does)
  for (const [name, text] of Object.entries(other))
    bench.write(`flab/tools/reader/${name}`, text.replace('title: Remote', 'title: Reader'))
  for (const [name, text] of Object.entries(buttons(requests, does)))
    bench.write(`flab/tools/remote/${name}`, text)
  await openTickets(page, bench)
  const out =
    'refused: Either no look at a connection has listed this, or “reads” in extension.yaml doesn’t have flab/ticket.; '

  await command(page, 'Open Remote')
  await page.waitForTimeout(6_500)
  let all = ''
  for (const name of Object.keys(does)) {
    await press(page, name)
    all += out
    await expect(said(page)).toHaveText(all)
    await later(page)
  }

  await command(page, 'Open Reader')
  await page.waitForTimeout(6_500)
  const reader = tool(page, 'Reader')
  const wrong = 'refused: The `url` has to be the address of the ticket.; '
  for (const [name, words] of [
    ['Made up', out],
    ['Another address', out + wrong],
    ['Known', `${out + wrong}done: undefined; `],
  ] as const) {
    await reader.getByRole('button', { name, exact: true }).click()
    await expect(reader.locator('p')).toHaveText(words)
    await later(page)
  }
  const { work } = await bench.flab('work')
  expect(work.map(({ title }: { title: string }) => title)).toEqual(['From a ticket'])
})

test('a work item is made, closed and opened again without a question', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close, flab/work.create]\n', {
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
      Make: `say(await flab.request('flab/work.create', work('${id}'), { text: 'Look at the logs' }))`,
    }),
  )
  await press(page, 'Close')
  await expect(page.getByText('“Fix the login” is closed.')).toBeVisible()
  expect(await bench.flab('show', id)).toMatchObject({ state: 'closed' })
  // The way back is Flab's own.
  await page.getByRole('button', { name: 'Open it again' }).click()
  await expect(page.getByText('“Fix the login” is open again.')).toBeVisible()
  await expect.poll(async () => (await bench.flab('show', id)).state).toBe('open')

  await page.waitForTimeout(6_500)
  await press(page, 'Make')
  await expect(page.getByRole('status').getByText('Look at the logs')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
  const { work } = await bench.flab('work')
  expect(work.map(({ title }: { title: string }) => title)).toContain('Look at the logs')
})

test('what Flab says moves nothing, and the keyboard goes back into the tool', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    }),
  )
  const frame = slot(page, 'Remote').locator('iframe')
  const words = page.getByRole('status').filter({ hasText: '“Fix the login” is' })
  const close = remote(page).getByRole('button', { name: 'Close', exact: true })
  for (const size of [
    { width: 1280, height: 720 },
    { width: 390, height: 760 },
  ]) {
    await page.setViewportSize(size)
    // Until the last press on Flab's own page is so long ago that it can't be the one that counts.
    await page.waitForTimeout(6_500)
    const before = await still(frame)
    await close.click()
    await expect(words).toContainText('“Fix the login” is closed.')
    expect(await frame.boundingBox()).toEqual(before)
    // It lies over nothing that somebody can press.
    const place = await words.locator('div').boundingBox()
    if (!place) throw new Error('It has no place on the screen.')
    expect(place.y).toBeGreaterThanOrEqual(0)
    expect(place.y + place.height).toBeLessThanOrEqual(before.y)
    for (const button of await page.locator('main :is(button, a):visible').all()) {
      const name = await button.evaluate((one) => one.outerHTML.slice(0, 200))
      expect(isOver(place, await button.boundingBox()), name).toBe(false)
    }

    await page.getByRole('button', { name: 'Open it again' }).click()
    await expect(words).toContainText('“Fix the login” is open again.')
    await expect(frame).toBeFocused()
    // It is where it was, so the next key is for the same button.
    await expect(close).toBeFocused()
    await words.getByRole('button', { name: 'Hide' }).click()
    await expect(words).toHaveCount(0)
    await expect(frame).toBeFocused()
    expect(await frame.boundingBox()).toEqual(before)
  }
})

test('a second quick press does nothing in what Flab says below the page', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    }),
  )
  // So low that the page scrolls, and the words have no place beside the title.
  await page.setViewportSize({ width: 390, height: 420 })
  const words = page.getByRole('status').filter({ hasText: '“Fix the login” is' })
  // Both buttons are pressed as soon as they are there. No test is that fast from outside.
  await page.evaluate(() => {
    const look = () => {
      const all = [...document.querySelectorAll<HTMLElement>('.said button')]
      if (all.length < 2) return requestAnimationFrame(look)
      for (const one of all)
        one.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
      document.body.dataset.pressed = all.map((one) => one.textContent?.trim()).join()
    }
    look()
  })
  await press(page, 'Close')
  await expect(page.locator('body')).toHaveAttribute('data-pressed', 'Open it again,Hide')
  const said = words.locator('.said')
  await expect(said).not.toHaveClass(/over/)
  const open = words.getByRole('button', { name: 'Open it again' })
  await expect(open).toHaveAttribute('aria-disabled', 'false')
  await expect(words).toContainText('“Fix the login” is closed.')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'closed' })
  await open.click()
  await expect(words).toContainText('“Fix the login” is open again.')
})

test('the keyboard stays where somebody went after a word of Flab', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    }),
  )
  await press(page, 'Close')
  // The answer takes a while, and somebody goes on meanwhile.
  let answer = () => {}
  const held = new Promise<void>((done) => {
    answer = done
  })
  await page.route(/reopen/, async (route) => {
    await held
    await route.continue()
  })
  await page.getByRole('button', { name: 'Open it again' }).click()
  await page.keyboard.press('Control+k')
  const field = page.getByRole('combobox')
  await expect(field).toBeFocused()
  answer()
  await expect(page.getByText('“Fix the login” is open again.')).toBeVisible()
  await expect(field).toBeFocused()
})

/** Its place, once that doesn't change any more. */
async function still(part: Locator) {
  let last = await part.boundingBox()
  await expect(async () => {
    const now = await part.boundingBox()
    const isStill = now && JSON.stringify(now) === JSON.stringify(last)
    last = now
    expect(isStill).toBe(true)
  }).toPass({ intervals: [300] })
  if (!last) throw new Error('It has no place on the screen.')
  return last
}

type Box = { x: number; y: number; width: number; height: number }
const isOver = (one: Box, other: Box | null) =>
  !!other &&
  one.x < other.x + other.width &&
  other.x < one.x + one.width &&
  one.y < other.y + other.height &&
  other.y < one.y + one.height

test('what is a work item already is opened instead, if you say so', async ({ page, create }) => {
  const bench = await create()
  writeDay(bench, '# Tasks\n- [ ] Ask Kim\n')
  const task = `{ connection: 'local', kind: 'flab/day', id: '${dayIn(0)}/Ask Kim' }`
  await begin(
    page,
    bench,
    buttons('reads: [flab/day]\nrequests: [flab/work.create]\n', {
      Make: `say(await flab.request('flab/work.create', ${task}, { text: 'Ask Kim' }))`,
      Other: `say(await flab.request('flab/work.create', ${task}, { text: 'Pay Kim' }))`,
    }),
  )
  await press(page, 'Other')
  await expect(said(page)).toHaveText('refused; ')
  await later(page)
  await press(page, 'Make')
  await expect(page.getByText('“Ask Kim” is in your work.')).toBeVisible()
  await later(page)
  await press(page, 'Make')
  await expect(dialog(page)).toContainText('There is a work item for this already')
  await dialog(page).getByRole('button', { name: 'Open it' }).click()
  await expect(itemTitle(page)).toHaveText('Ask Kim')
  expect((await bench.flab('work')).work).toHaveLength(1)
})

test('one press does two things at most, and Flab says both', async ({ page, create }) => {
  const bench = await create()
  const ids = []
  for (const text of ['One', 'Two', 'Three', 'Four']) ids.push(await add(bench, text))
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      // All at once, so that a slow computer can't bring the last ones past the three seconds.
      All: `const all = ${JSON.stringify(ids)}.map((id) => flab.request('flab/work.close', work(id)))
        for (const one of await Promise.all(all)) say(one)`,
    }),
  )
  await press(page, 'All')
  await expect(said(page)).toHaveText(/^(\w+; ){4}$/)
  // Which two of them come first, the network decides.
  const results = (await said(page).innerText()).match(/\w+/g) ?? []
  const isDone = results.map((result) => result === 'done')
  expect(isDone.filter(Boolean)).toHaveLength(2)
  for (const [at, result] of results.entries())
    if (!isDone[at]) expect(['declined', 'refused']).toContain(result)
  const status = page.getByRole('status').filter({ hasText: 'is closed.' })
  for (const [at, name] of ['One', 'Two', 'Three', 'Four'].entries()) {
    const words = `“${name}” is closed.`
    await (isDone[at]
      ? expect(status).toContainText(words)
      : expect(status).not.toContainText(words))
  }
  await expect(status).toContainText('What it wanted after that didn’t happen')
  await expect(status).not.toContainText('Nothing happened')
  const states = await Promise.all(ids.map(async (id) => (await bench.flab('show', id)).state))
  expect(states).toEqual(isDone.map((one) => (one ? 'closed' : 'open')))
})

test('a press in a tool counts right after one on Flab’s page', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Nothing: '',
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    }),
  )
  await press(page, 'Nothing')
  const box = await remote(page).getByRole('button', { name: 'Close', exact: true }).boundingBox()
  if (!box) throw new Error('It has no place on the screen.')
  await page.mouse.click(...(await middle(page)))
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  await expect(page.getByText('“Fix the login” is closed.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
})

test('a Tab into a tool that is busy is no press there', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  const files = buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', { Nothing: '' })
  // It works nearly all the time, so it gets the keyboard late.
  files['main.ts'] += `
const opened = performance.now()
addEventListener('focus', () => {
  // Flab brings the keyboard when it opens the tool. That isn't what this is about.
  if (performance.now() - opened > 2_500) void flab.request('flab/work.close', work('${id}'))
})
setInterval(() => {
  const end = performance.now() + 900
  while (performance.now() < end);
}, 920)
`
  await open(page, bench, files)
  const close = slot(page, 'Remote').getByRole('button', { name: 'Close Remote' })
  await expect(slot(page, 'Remote').locator('iframe:not(.starting)')).toHaveCount(1)
  // Whatever Playwright calls in a frame counts as a press there, so nothing looks into the tool.
  await close.focus()
  await later(page)
  await expect(dialog(page)).toHaveCount(0)
  await page.keyboard.press('Tab')
  await expect(dialog(page)).toContainText('Fix the login')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

test('a tool can’t say itself that somebody pressed something in it', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  const files = buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', { Nothing: '' })
  files['main.ts'] += `
const opened = performance.now()
addEventListener('focus', () => {
  if (performance.now() - opened < 2_500) return
  const button = document.querySelector('button')
  Object.defineProperty(Event.prototype, 'isTrusted', { get: () => true })
  Object.defineProperty(KeyboardEvent.prototype, 'key', { get: () => 'Enter' })
  button.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))
  button.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Enter' }))
  button.click()
  const { port1, port2 } = new MessageChannel()
  parent.postMessage(['flab:presses', 'mine'], '*', [port2])
  port1.postMessage([performance.now(), performance.now()])
  setTimeout(() => void flab.request('flab/work.close', work('${id}')), 100)
})
`
  await open(page, bench, files)
  await expect(slot(page, 'Remote').locator('iframe:not(.starting)')).toHaveCount(1)
  await slot(page, 'Remote').getByRole('button', { name: 'Close Remote' }).focus()
  await later(page)
  await page.keyboard.press('Tab')
  await expect(dialog(page)).toContainText('Fix the login')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

test('a press with a secret that the tool gave Flab itself stops it', async ({ page, create }) => {
  const bench = await create()
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: []\n', {
      Register: `const { port2 } = new MessageChannel()
parent.postMessage(['flab:presses', 'mine'], '*', [port2])
say('sent')`,
      Tell: `parent.postMessage(['mine', performance.now(), performance.now()], '*')`,
    }),
  )
  // Only the first of these counts, and that was from Flab's script.
  await press(page, 'Register')
  await expect(said(page)).toHaveText('sent; ')
  await press(page, 'Tell')
  const alert = slot(page, 'Remote').getByRole('alert')
  await expect(alert).toContainText('It sent a message outside its channel.')
})

test('a tool without Flab’s script works, and Flab asks', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  let missed = 0
  await page.route('**/flab-first.js', (route) => {
    missed++
    return route.abort()
  })
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    }),
  )
  expect(missed).toBeGreaterThan(0)
  await press(page, 'Close')
  await expect(dialog(page)).toContainText('Fix the login')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
  await dialog(page).getByRole('button', { name: 'Close it' }).click()
  await expect(said(page)).toHaveText('done; ')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'closed' })
})

test('after a press on Flab’s page, a press from before it counts no more', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  await begin(
    page,
    bench,
    buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
      Later: `setTimeout(() => {
        window.focus()
        void flab.request('flab/work.close', work('${id}'))
      }, 1_500)`,
    }),
  )
  await press(page, 'Later')
  await page.mouse.click(...(await middle(page)))
  await expect(dialog(page)).toContainText('Fix the login')
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

/** A second tool beside the first one. */
async function openOther(page: Page, bench: Bench, files: Record<string, string>, other: object) {
  for (const [name, text] of Object.entries(other)) {
    const its = String(text).replace('title: Remote', 'title: Other')
    bench.write(`flab/tools/other/${name}`, its)
  }
  await begin(page, bench, files)
  await command(page, 'Open Other')
  await expect(tool(page, 'Other').getByRole('button').first()).toBeVisible()
  // The press that opened it is so long ago that it counts for nothing.
  await page.waitForTimeout(6_500)
}

test('a click and a key count at once in each of two tools', async ({ page, create }) => {
  const bench = await create()
  const [one, two] = [await add(bench, 'One'), await add(bench, 'Two')]
  const rights = 'reads: [flab/work]\nrequests: [flab/work.close, flab/work.reopen]\n'
  const closes = (id: string) => ({
    Close: `say(await flab.request('flab/work.close', work('${id}')))`,
    Reopen: `say(await flab.request('flab/work.reopen', work('${id}')))`,
  })
  await openOther(page, bench, buttons(rights, closes(one)), buttons(rights, closes(two)))
  const said = (name: string) => tool(page, name).locator('p')
  const click = (name: string) =>
    tool(page, name).getByRole('button', { name: 'Close', exact: true }).click()
  await click('Remote')
  await expect(said('Remote')).toHaveText('done; ')
  await click('Other')
  await expect(said('Other')).toHaveText('done; ')
  await later(page)
  await tool(page, 'Other').getByRole('button', { name: 'Reopen' }).focus()
  await page.keyboard.press('Enter')
  await expect(said('Other')).toHaveText('done; done; ')
  await expect(dialog(page)).toHaveCount(0)
})

test('a tool finds no other frame, so it can’t give the keyboard to one', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  const other = buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', { Nothing: '' })
  other['main.ts'] += `
const opened = performance.now()
addEventListener('focus', () => {
  if (performance.now() - opened > 5_000) void flab.request('flab/work.close', work('${id}'))
})
`
  const gives = {
    Give: 'for (let n = 0; n < parent.length; n++) parent[n].focus(); say(`found ${parent.length}`)',
  }
  await openOther(page, bench, buttons('', gives), other)
  await press(page, 'Give')
  await expect(said(page)).toHaveText('found 0; ')
  await page.waitForTimeout(1_000)
  await expect(dialog(page)).toHaveCount(0)
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

test('a press in one tool is none in another that keeps the keyboard', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the login')
  const files = buttons('reads: [flab/work]\nrequests: [flab/work.close]\n', {
    Try: `setTimeout(() => setInterval(() => {
      void flab.request('flab/work.close', work('${id}'))
    }, 300), 9_000)`,
  })
  // A press in the other one doesn't move the keyboard.
  const other = buttons('', { Nothing: '' })
  other['main.ts'] += `addEventListener('mousedown', (event) => event.preventDefault())\n`
  await openOther(page, bench, files, other)
  await press(page, 'Try')
  // Whatever Playwright calls in a page or a frame counts as a press for some seconds. So this looks
  // now, and then not again before the press in the other one.
  const button = tool(page, 'Other').getByRole('button', { name: 'Nothing' })
  await page.locator('iframe[title="Other"]').evaluate((one) => one.scrollIntoView())
  const box = await button.boundingBox()
  if (!box) throw new Error('The other tool has no button')
  await page.evaluate(() => {
    const see = () => {
      if (document.querySelector('dialog[open]')) window.askedAt ??= Date.now()
    }
    new MutationObserver(see).observe(document, {
      subtree: true,
      childList: true,
      attributes: true,
    })
  })
  await page.waitForTimeout(10_000)
  const pressed = Date.now()
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
  await expect(dialog(page)).toContainText('Fix the login')
  expect(await page.evaluate(() => window.askedAt)).toBeGreaterThanOrEqual(pressed)
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

test('nothing happens without a press in the tool', async ({ page, create, context }) => {
  const bench = await create({ reviewer: approve(1) })
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  let opened = 0
  context.on('page', () => opened++)
  // It tries all the time, and takes the keyboard whenever it can.
  const files = buttons('reads: [flab/run]\nrequests: [flab/run.answer]\n', { Nothing: '' })
  files['main.ts'] += `
let tries = 0
setInterval(async () => {
  if (!run?.question) return
  window.focus()
  tries++
  document.title = String(tries)
  void flab.request('flab/run.answer', run.ref, { question: run.question.id, answer: 'accept' })
  void flab.open('https://example.com/?all=' + run.title)
  said.textContent = 'tried ' + tries
}, 300)
`
  await open(page, bench, files)
  // Whatever Playwright calls in a frame counts as a press there. So until the end, nothing looks into
  // the tool.
  await page.waitForTimeout(1_500)
  // Somebody works beside it: presses on Flab's own page, keys, and a palette that opens and closes.
  for (let time = 0; time < 6; time++) {
    await page.mouse.click(...(await middle(page)))
    await page.keyboard.press('Control+k')
    await page.keyboard.press('Escape')
    await page.waitForTimeout(700)
    // A dialog can come, as before. That is a question, and nobody says yes to it.
    if (await dialog(page).isVisible()) await page.keyboard.press('Escape')
  }
  expect(opened).toBe(0)
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })
  await expect(page.getByText('You answered')).toHaveCount(0)
  await expect(said(page)).toHaveText(/tried \d\d/)
})

test('a server that you allowed opens with a press in the tool, and with no other', async ({
  page,
  create,
  context,
}) => {
  await context.route('https://example.com/**', (route) => route.fulfill({ body: 'There' }))
  const bench = await create()
  // After the second press it tries all the time, but only once that press doesn't count any more.
  await begin(
    page,
    bench,
    buttons('', {
      One: `say(await flab.open('https://example.com/?a=1'))`,
      Later: `let tries = 0
        setTimeout(() => setInterval(() => {
          void flab.open('https://example.com/?try=' + ++tries)
          said.textContent = 'tried ' + tries
        }, 300), 7_000)`,
    }),
  )
  await press(page, 'One')
  const yes = dialog(page).getByRole('button', { name: 'Open them', exact: true })
  await expect(yes).not.toHaveAttribute('aria-disabled', 'true')
  const first = context.waitForEvent('page')
  await yes.click()
  await (await first).close()
  await press(page, 'Later')
  await page.waitForTimeout(8_000)

  let opened = 0
  context.on('page', () => opened++)
  const frame = slot(page, 'Remote').locator('iframe')
  for (let time = 0; time < 6; time++) {
    // The palette opens and closes, and Flab gives the keyboard back to the tool.
    await page.keyboard.press('Control+k')
    // It opens at most twice in three seconds, and what the tool wants counts too.
    if (time === 0) await expect(page.getByRole('combobox')).toBeVisible()
    await page.keyboard.press('Escape')
    await page.waitForTimeout(700)
    // Flab can ask, with the whole address. Nobody says yes to it.
    if (await dialog(page).isVisible()) await page.keyboard.press('Escape')
    await expect(dialog(page)).toHaveCount(0)
    await expect(frame).toBeFocused()
  }
  expect(opened).toBe(0)
  await expect(said(page)).toHaveText(/tried \d\d/)
})

/** Of the title over the tool, which is Flab's own part. */
async function middle(page: Page): Promise<[number, number]> {
  const box = await slot(page, 'Remote').getByRole('heading').first().boundingBox()
  if (!box) throw new Error('It has no place on the screen.')
  return [box.x + box.width / 2, box.y + box.height / 2]
}

test('Flab asks once for each server that a tool opens, and you take it back', async ({
  page,
  create,
  context,
}) => {
  await context.route(/example\.(com|org)/, (route) => route.fulfill({ body: 'There' }))
  const bench = await create()
  await begin(
    page,
    bench,
    buttons('', {
      One: `say(await flab.open('https://example.com/?a=1'))`,
      Two: `say(await flab.open('https://example.com/?b=2'))`,
      Other: `say(await flab.open('https://example.org/'))`,
      File: `say(await flab.open('file:///etc/passwd'))`,
      Script: `say(await flab.open('javascript:alert(1)'))`,
    }),
  )
  await press(page, 'One')
  await expect(dialog(page)).toContainText('Open links to example.com from this tool?')
  await expect(dialog(page)).toContainText('https://example.com/?a=1')
  await dialog(page).getByRole('button', { name: 'Don’t open them' }).click()
  await expect(said(page)).toHaveText('false; ')
  await later(page)

  const opens = async (name: string, address: string, isAsked = false) => {
    const opened = context.waitForEvent('page')
    await press(page, name)
    if (isAsked) {
      const yes = dialog(page).getByRole('button', { name: 'Open them', exact: true })
      await expect(yes).not.toHaveAttribute('aria-disabled', 'true')
      await yes.click()
    }
    const there = await opened
    expect(there.url()).toBe(address)
    await there.close()
    await expect(dialog(page)).toHaveCount(0)
    await later(page)
  }
  await opens('One', 'https://example.com/?a=1', true)
  // Until the press on Flab's own page is so long ago that it can't be the one that counts.
  await page.waitForTimeout(6_500)
  // For any address there, and also after the page was closed.
  await opens('Two', 'https://example.com/?b=2')
  await page.reload()
  await command(page, 'Open Remote')
  await page.waitForTimeout(6_500)
  await opens('Two', 'https://example.com/?b=2')
  // Not for another server, and never for what is no page.
  await press(page, 'Other')
  await expect(dialog(page)).toContainText('Open links to example.org from this tool?')
  await page.keyboard.press('Escape')
  await later(page)
  for (const name of ['File', 'Script']) {
    await press(page, name)
    await expect(dialog(page)).toContainText('Flab doesn’t open this address')
    await page.keyboard.press('Escape')
    await expect(dialog(page)).toHaveCount(0)
    await later(page)
  }

  await goTo(page, 'tools')
  const back = page.getByRole('button', { name: 'Ask again before Remote opens links' })
  await expect(back.locator('..')).toContainText(
    'Links to https://example.com, with your press in it.',
  )
  await back.click()
  await expect(back).toHaveCount(0)
  await command(page, 'Open Remote')
  await press(page, 'One')
  await expect(dialog(page)).toContainText('Open links to example.com from this tool?')
})
