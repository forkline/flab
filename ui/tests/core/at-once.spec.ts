/**
 * What a person presses in a tool that they have happens at once, and Flab says what it was. Without
 * their press nothing does. See `docs/decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens`.
 */
import type { Page } from '@playwright/test'
import { command, slot, title, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { approve } from './bench.ts'
import { dialog, goTo } from './forms.ts'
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
      All: `for (const id of ${JSON.stringify(ids)}) say(await flab.request('flab/work.close', work(id)))`,
    }),
  )
  await press(page, 'All')
  await expect(said(page)).toHaveText(/^done; done; (declined|refused); (declined|refused); $/)
  const status = page.getByRole('status').filter({ hasText: 'is closed.' })
  await expect(status).toContainText('“One” is closed.')
  await expect(status).toContainText('“Two” is closed.')
  await expect(status).toContainText('Nothing happened')
  const states = await Promise.all(ids.map(async (id) => (await bench.flab('show', id)).state))
  expect(states).toEqual(['closed', 'closed', 'open', 'open'])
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
  // For any address there, and also after the page was closed.
  await opens('Two', 'https://example.com/?b=2')
  await page.reload()
  await command(page, 'Open Remote')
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
