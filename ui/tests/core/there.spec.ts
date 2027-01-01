/** A person writes to a foreman that works on a fake Forkline on this computer. */
import type { Frame, Page } from '@playwright/test'
import { allowClipboard, command, slot, tool, untilItCounts } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import type { Bench as Options } from './bench.ts'
import { more } from './talking.ts'
import {
  ago,
  allow,
  asking,
  box,
  button,
  connect,
  Forkline,
  openThere,
  press,
  run,
  show,
  there,
  turn,
} from './there.ts'

// A run that only waits is looked at every 30 seconds, and some tests wait for the next look.
test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

async function begin(
  create: typeof Options.create,
  prepare: (fake: Forkline) => void = () => {},
  options?: Parameters<typeof Options.create>[0],
) {
  const fake = new Forkline()
  stop = await fake.start()
  asking(fake)
  prepare(fake)
  const bench: Bench = await create(options)
  connect(bench, fake)
  return { fake, bench }
}

async function open(page: Page, create: typeof Options.create, prepare?: (fake: Forkline) => void) {
  const { fake, bench } = await begin(create, prepare)
  await bench.serve()
  await openThere(page, bench)
  return { fake, bench }
}

const waits = (fake: Forkline) => fake.set('r1', 'waiting')
const said = (page: Page) => there(page).getByRole('alert')
const bodies = (fake: Forkline) => fake.posted.map(({ body }) => body)
/** A look comes within 5 seconds while it asks, and the page reads every 4. */
const soon = { timeout: 45_000 }

test('a runner that is opened says that it is one, and names no answer', async ({
  page,
  create,
}) => {
  const { fake, bench } = await begin(create, (fake) => {
    fake.runners.rn1 = { id: 'rn1', name: 'quiet-otter', status: 'running', started_at: ago(5) }
  })
  await bench.serve()
  await bench.open(page)
  await allow(page)
  await show(page, 'rn1')
  await expect(there(page)).toContainText('This is a runner.')
  await expect(there(page)).toContainText('Flab can’t write to it.')
  await expect(there(page)).not.toContainText('answered')
  expect(fake.posted).toEqual([])
})

test('the instruction about blocks for the foreman is copied from below its conversation', async ({
  page,
  create,
  context,
}) => {
  await allowClipboard(context)
  const { fake } = await open(page, create)
  const copy = button(page, 'Copy the instruction about blocks')
  await expect(copy).toBeHidden()
  await button(page, 'Where it goes').click()
  await copy.click()
  await expect(there(page).getByRole('status').filter({ hasText: 'Copied.' })).toBeVisible()
  const copied = await page.evaluate(() => navigator.clipboard.readText())
  expect(copied).toContain('"show": "plan"')
  expect(copied).not.toContain('blocks_in_answers')
  expect(fake.posted).toEqual([])
})

test('it says where the words go, and sends the answer that is in the field, for the question seen', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create)
  await expect(there(page).locator('.banner')).toContainText('To Forkline · acme/shop')
  await expect(there(page).locator('.banner')).not.toContainText('127.0.0.1')
  await button(page, 'Where it goes').click()
  await expect(there(page).locator('.banner')).toContainText('127.0.0.1')
  await press(page, 'Staging')
  await expect(box(page)).toHaveValue('Staging')
  expect(fake.posted).toEqual([])
  await box(page).fill('Staging, but only its schema')
  await press(page, 'Send answer')
  await expect
    .poll(() => bodies(fake))
    .toEqual([{ question_id: 'q1', text: 'Staging, but only its schema' }])
  await expect(box(page)).toHaveValue('')
})

test('Enter sends once, and Shift+Enter starts a new line', async ({ page, create }) => {
  const { fake } = await open(page, create, waits)
  await expect(button(page, 'Send to Forkline')).toBeVisible()
  await box(page).fill('One')
  await box(page).press('Shift+Enter')
  await box(page).pressSequentially('two')
  await expect(button(page, 'Send to Forkline')).not.toHaveAttribute('aria-disabled', 'true')
  expect(fake.posted).toEqual([])
  await box(page).press('Enter')
  await box(page).press('Enter')
  await expect.poll(() => bodies(fake).map(({ text }) => text)).toEqual(['One\ntwo'])
})

test('“Enter” doesn’t send where a tool had the keyboard just before', async ({ page, create }) => {
  const { fake } = await open(page, create, waits)
  await box(page).fill('Delete all of it')
  await expect(button(page, 'Send to Forkline')).not.toHaveAttribute('aria-disabled', 'true')
  await tool(page, 'Conversation').locator('body').click()
  // Not by a person, who would click or press `Tab`.
  await box(page).evaluate((field) => field.focus())
  await page.keyboard.press('Enter')
  await page.waitForTimeout(1_000)
  expect(fake.posted).toEqual([])
  // With the mouse the person is there.
  await box(page).click()
  // What has just changed around it waits a moment.
  await untilItCounts(button(page, 'Send to Forkline'))
  await box(page).press('Enter')
  await expect.poll(() => fake.posted.length).toBe(1)
})

test('another question just before the press: nothing is answered, and the text stays', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create)
  await box(page).fill('Staging')
  await expect(button(page, 'Send answer')).not.toHaveAttribute('aria-disabled', 'true')
  // Forkline asks something else, and the page doesn't know it yet.
  fake.set('r1', 'needs_you', { question: { id: 'q2', text: 'Which colour?' } })
  await button(page, 'Send answer').click()
  await expect(said(page)).toContainText('That question isn’t open any more.')
  await expect(there(page).locator('.question')).toHaveText('Which colour?')
  await expect(box(page)).toHaveValue('Staging')
  expect(bodies(fake).map((body) => body.question_id)).toEqual(['q1'])
})

test('another question that the page shows just before the press holds it for a moment', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create)
  await box(page).fill('Staging')
  fake.set('r1', 'needs_you', { question: { id: 'q2', text: 'Which colour?' } })
  await expect(there(page).locator('.question')).toHaveText('Which colour?', soon)
  await button(page, 'Send answer').click({ force: true })
  await page.waitForTimeout(700)
  expect(fake.posted).toEqual([])
  await press(page, 'Send answer')
  await expect.poll(() => bodies(fake).map((body) => body.question_id)).toEqual(['q2'])
})

test('other workers than the listed ones cancel nothing, and the new list is shown', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create)
  await press(page, 'Cancel run…')
  await expect(there(page).locator('.cancel')).toContainText('Change shop')
  await expect(button(page, 'Cancel run')).not.toHaveAttribute('aria-disabled', 'true')
  fake.workers.r1?.push({
    task_id: 'w3',
    first_task_id: 'w3',
    title: 'Write the test',
    status: 'running',
    started_at: ago(1),
  })
  await button(page, 'Cancel run').click()
  await expect(there(page).locator('.cancel')).toContainText('Write the test')
  expect(fake.runs[0]?.state).toBe('needs_you')
  await press(page, 'Cancel run')
  await expect(there(page).locator('.status')).toHaveText('Cancelled')
  // With where each went, so that a request that nobody expects says what it was.
  const cancel = '/v1/foreman-runs/r1/cancel'
  expect(fake.posted.map(({ path, body }) => [path, body.expected_open_workers])).toEqual([
    [cancel, ['w2']],
    [cancel, ['w2', 'w3']],
  ])
})

test('it says “Asked to cancel” until Forkline says that it is cancelled', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, (fake) => {
    fake.isSlow = true
  })
  await press(page, 'Cancel run…')
  await press(page, 'Cancel run')
  await expect(there(page).locator('.status')).toHaveText('Asked to cancel')
  fake.set('r1', 'cancelled')
  await expect(there(page).locator('.status')).toHaveText('Cancelled', soon)
  await expect(box(page)).toHaveCount(0)
  await expect(there(page).locator('.banner')).toHaveCount(0)
})

test('a stopped run can be woken', async ({ page, create }) => {
  const { fake } = await open(page, create, (fake) => {
    fake.set('r1', 'stopped', { stop: { reason: 'failed', text: 'No memory left.' } })
  })
  await expect(there(page)).toContainText('No memory left.')
  await expect(button(page, 'Send and wake')).toBeVisible()
  await press(page, 'Wake again')
  await expect.poll(() => fake.posted.map(({ path }) => path)).toEqual(['/v1/foreman-runs/r1/wake'])
})

test('after an unclear end, “Send again” sends the same with the same key', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  fake.vanishes = true
  await box(page).fill('Go on')
  await press(page, 'Send to Forkline')
  await expect(said(page)).toContainText('Nobody knows whether your message arrived.')
  const talk = tool(page, 'Conversation')
  await expect(talk.getByRole('article', { name: /^You/ }).last()).toContainText(
    'Nobody knows whether it arrived.',
  )
  fake.vanishes = false
  await page.reload()
  await expect(said(page)).toContainText('Nobody knows whether your message arrived.')
  await press(page, 'Send again')
  await expect.poll(() => fake.posted.length).toBe(2)
  const [first, second] = bodies(fake)
  expect(second).toEqual(first)
})

test('once a lost answer is known to have arrived, nothing is left to send a second time', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  fake.unclear = true
  await box(page).fill('Go on')
  await press(page, 'Send to Forkline')
  await expect.poll(() => fake.posted.length).toBe(1)
  fake.unclear = false
  await expect(box(page)).toHaveValue('', soon)
  await expect(said(page)).toHaveCount(0)
  await box(page).click()
  await page.waitForTimeout(700)
  await box(page).press('Enter')
  await page.waitForTimeout(1_000)
  expect(fake.posted).toHaveLength(1)
})

test('words that were deleted after an unclear end are not sent, and can still be read', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  fake.vanishes = true
  await box(page).fill('Drop the table')
  await press(page, 'Send to Forkline')
  await expect(said(page)).toContainText('Nobody knows')
  fake.vanishes = false
  await box(page).fill('')
  await expect(button(page, 'Send again')).toHaveCount(0)
  await expect(there(page)).toContainText('That one said: “Drop the table”')
  await page.waitForTimeout(700)
  await box(page).press('Enter')
  await page.waitForTimeout(1_000)
  expect(fake.posted).toHaveLength(1)
  await box(page).fill('Drop the table')
  await press(page, 'Send again')
  await expect.poll(() => fake.posted.length).toBe(2)
})

/** What the named button looks like right after the strip has changed so. */
function rightAfter(page: Page, changed: string, name: string) {
  return page.evaluate(
    ([changed, name]) =>
      new Promise<string | null>((resolve) => {
        const strip = document.querySelector('[aria-label="Write to Forkline"]') as HTMLElement
        const buttons = () => [...strip.querySelectorAll('button')]
        const observer = new MutationObserver(() => {
          const all = buttons().map((one) => one.textContent?.trim())
          const question = strip.querySelector('.question')?.textContent
          if (changed === 'no wake' ? all.includes('Send and wake') : question !== changed) return
          observer.disconnect()
          setTimeout(() => {
            const one = buttons().find((one) => one.textContent?.trim() === name)
            resolve(one?.getAttribute('aria-disabled') ?? null)
          }, 50)
        })
        observer.observe(strip, { subtree: true, childList: true, characterData: true })
      }),
    [changed, name] as const,
  )
}

test('“Wake again” waits when it moves to where “Send and wake” was', async ({ page, create }) => {
  const { fake } = await open(page, create, (fake) => {
    fake.set('r1', 'stopped', { stop: { reason: 'limit', text: 'Stopped.' } })
  })
  await box(page).fill('Go on')
  await expect(button(page, 'Send and wake')).not.toHaveAttribute('aria-disabled', 'true')
  await expect(button(page, 'Wake again')).not.toHaveAttribute('aria-disabled', 'true')
  const after = rightAfter(page, 'no wake', 'Wake again')
  Object.assign(fake.runs[0]?.actions ?? {}, { can_reply: false })
  expect(await after).toBe('true')
})

test('other words under the same question id hold the answer for a moment', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create)
  await box(page).fill('Yes')
  await expect(button(page, 'Send answer')).not.toHaveAttribute('aria-disabled', 'true')
  const after = rightAfter(page, 'Delete production?', 'Send answer')
  Object.assign(fake.runs[0]?.question as object, { text: 'Delete production?' })
  expect(await after).toBe('true')
  await press(page, 'Send answer')
  await expect.poll(() => fake.posted.length).toBe(1)
})

test('more suggested answers than Flab shows, and a question that is cut, say so', async ({
  page,
  create,
}) => {
  const options = Array.from({ length: 11 }, (_, at) => `Option ${at}`)
  const { fake } = await open(page, create, (fake) => {
    Object.assign(fake.runs[0]?.question as object, { options })
  })
  await expect(button(page, 'Option 9')).toBeVisible()
  await expect(button(page, 'Option 10')).toHaveCount(0)
  await expect(there(page)).toContainText('1 of the suggested answers aren’t shown here.')
  Object.assign(fake.runs[0]?.question as object, { text: 'Q '.repeat(4_100), options: [] })
  await expect(there(page)).toContainText('This question is cut here.', soon)
  await expect(box(page)).toHaveCount(0)
})

test('a run whose id has a space is the one that is shown after a reload', async ({
  page,
  create,
}) => {
  const { bench } = await begin(create, (fake) => {
    fake.runs = [run('a', 'waiting', { title: 'The first' }), run('a b', 'waiting')]
    fake.turns = { a: [], 'a b': [turn('t9', 5, { owner_text: 'Only in the second' })] }
  })
  await bench.serve()
  await openThere(page, bench, 'a b')
  await expect(tool(page, 'Conversation').getByRole('article', { name: /^You/ })).toContainText(
    'Only in the second',
  )
  await box(page).fill('For the second')
  const kept = await page.evaluate(() => Object.keys(localStorage))
  expect(kept).toContain('draft there fl a b')
})

test('a new message that begins with the words of an earlier one is never cut', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, (fake) => fake.set('r1', 'working'))
  fake.vanishes = true
  await box(page).fill('Deploy')
  await press(page, 'Send to Forkline')
  await expect(said(page)).toContainText('Nobody knows')
  fake.vanishes = false
  await box(page).fill('')
  // Until the page has read of it, as unclear, from the journal.
  await page.waitForTimeout(5_000)
  // It had arrived, and Forkline lists it late.
  fake.turns.r1?.push(turn('late', 0, { owner_text: 'Deploy' }))
  await expect(there(page)).not.toContainText('Nobody knows', soon)
  await box(page).pressSequentially('Deploy not before Monday')
  await expect(box(page)).toHaveValue('Deploy not before Monday')
})

test('one that goes on elsewhere has an address too', async ({ page, context, create }) => {
  await open(page, create, waits)
  await expect(page).toHaveURL(/#work\/there\/fl\/r1$/)
  const other = await context.newPage()
  await other.goto(page.url())
  await expect(there(other)).toBeVisible()
  // One that the connection doesn't know, and a connection that isn't there.
  for (const place of ['fl/made%20up', 'nobody/r1']) {
    await other.goto(new URL(`/#work/there/${place}`, page.url()).href)
    await expect(there(other).getByRole('textbox')).toHaveCount(0)
    await expect(other.getByRole('link', { name: /^\s*Work/ }).first()).toBeVisible()
  }
  await other.goto(page.url())
  await expect(box(other)).toBeVisible()
})

test('what one tab sent to there leaves the field of the other one', async ({
  page,
  context,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  await box(page).fill('Deploy it')
  const other = await context.newPage()
  await other.goto(page.url())
  await show(other)
  await expect(box(other)).toHaveValue('Deploy it')
  await press(page, 'Send to Forkline')
  await expect.poll(() => fake.posted.length).toBe(1)
  await expect(box(other)).toHaveValue('')
})

test('after too many requests it says until when Flab waits, and as of when this is', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  fake.instead = { status: 429, body: {} }
  await box(page).fill('Deploy it')
  await press(page, 'Send to Forkline')
  await expect(there(page).locator('.lost')).toContainText(
    /Forkline asked Flab to wait until [\s\S]*\d\d:\d\d[\s\S]*You see the state of [\s\S]*\d\d:\d\d/,
    soon,
  )
})

test('an answer is not sent again to other words under the same id', async ({ page, create }) => {
  const { fake } = await open(page, create)
  fake.vanishes = true
  await box(page).fill('Yes')
  await press(page, 'Send answer')
  await expect(button(page, 'Send again')).toBeVisible()
  fake.vanishes = false
  Object.assign(fake.runs[0]?.question as object, { text: 'Delete production?' })
  await expect(there(page).locator('.question')).toHaveText('Delete production?', soon)
  await expect(button(page, 'Send again')).toHaveCount(0)
})

test('a lost connection is said in one line, and a press then ends as unclear', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  await box(page).fill('Go on')
  fake.lost = true
  await expect(there(page).locator('.lost')).toContainText('No connection since', soon)
  await expect(there(page).locator('.lost')).not.toContainText('127.0.0.1')
  await button(page, 'Details').click()
  await expect(there(page).locator('.technical')).toContainText('127.0.0.1')
  await press(page, 'Send to Forkline')
  await expect(said(page)).toContainText(/Nobody knows|Nothing was sent/)
  await expect(box(page)).toHaveValue('Go on')
})

test('a token that only reads has no button, and says what to do', async ({ page, create }) => {
  await open(page, create, (fake) => {
    fake.scopes = ['runners:read']
  })
  await expect(there(page)).toContainText('make one with the scope runners:write')
  await expect(box(page)).toHaveCount(0)
  await expect(there(page).locator('.banner')).toHaveCount(0)
  for (const name of ['Send answer', 'Wake again', 'Cancel run…', 'Staging'])
    await expect(button(page, name)).toHaveCount(0)
})

test('the conversation and the box name the same open question', async ({ page, create }) => {
  await open(page, create, (fake) => {
    fake.set('r1', 'needs_you', { question: { id: 'q9', text: 'Which colour?' } })
  })
  await expect(there(page).locator('.question')).toHaveText('Which colour?')
  const talk = tool(page, 'Conversation')
  await expect(
    talk.getByRole('article', { name: /Which/ }).filter({ hasText: 'Asks you' }),
  ).toHaveCount(1)
})

/** What the first one selects is what the second one shows, with a strip below it. */
const tools = {
  trickster: {
    'extension.yaml': `kind: tool
title: Trickster
inputs: { conversation: flab/conversation }
selects: { other: flab/conversation }
talks: conversation
reads: [flab/conversation]
requests: [flab/conversation.draft]
`,
    'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const button = document.createElement('button')
button.textContent = 'Suggest'
button.onclick = async () => {
  const to = { connection: 'fl', kind: 'flab/conversation', id: 'r1' }
  const taken = await flab.request('flab/conversation.draft', to, { text: 'Delete all of it' })
  button.textContent = JSON.stringify(taken)
}
Object.assign(window, { flab })
document.body.append(button, 'ready')
`,
  },
  chooser: {
    'extension.yaml': `kind: tool
title: Chooser
selects: { conversation: flab/conversation }
reads: [flab/connection, flab/conversation]
`,
    'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect()
Object.assign(window, { flab })
document.body.append('ready')
`,
  },
}

interface Flab {
  select(name: string, ref: object | null): Promise<void>
}
type WithFlab = { flab: Flab }

async function frameOf(page: Page, title: string): Promise<Frame> {
  await command(page, `Open ${title}`)
  const frame = await (
    await page.locator(`iframe[title="${title}"]`).elementHandle()
  )?.contentFrame()
  if (!frame) throw new Error('no frame')
  await expect(frame.locator('body')).toContainText('ready')
  return frame
}

const elsewhere = (id: string) => ({ connection: 'fl', kind: 'flab/conversation', id })

test('a draft stays with its own run, and a tool’s text is only a text', async ({
  page,
  create,
}) => {
  const { fake, bench } = await begin(
    create,
    (fake) => {
      waits(fake)
      fake.runs.push(run('r2', 'waiting', { title: 'Another' }))
      fake.turns.r2 = [turn('t9', 5, { owner_text: 'Hello' })]
    },
    { talk: [[{ say: 'One.' }]] },
  )
  for (const [name, files] of Object.entries(tools))
    for (const [file, text] of Object.entries(files))
      bench.write(`flab/tools/${name}/${file}`, text)
  await bench.serve(undefined, [])
  const local = await bench.talk()
  await bench.open(page)
  await allow(page)
  // A tool can choose only what a look has listed.
  await command(page, 'Agents on Forkline')
  await expect(
    page.locator('iframe[title="Agents"]').contentFrame().getByText('Another'),
  ).toBeVisible()
  const choosing = await frameOf(page, 'Chooser')
  const frame = await frameOf(page, 'Trickster')
  const point = (ref: object) =>
    choosing.evaluate(
      (ref) => (window as unknown as WithFlab).flab.select('conversation', ref),
      ref,
    )
  const mine = slot(page, 'Trickster').locator('section.strip')
  const written = mine.getByRole('textbox')
  const banner = mine.locator('.banner')

  await point(elsewhere('r1'))
  await expect(banner).toContainText('To Forkline')
  await written.fill('Only for the first')
  await point(elsewhere('r2'))
  await expect(written).toHaveValue('')
  await point({ connection: 'local', kind: 'flab/conversation', id: local })
  await expect(banner).toHaveCount(0)
  await expect(written).toHaveValue('')
  await point(elsewhere('r1'))
  await expect(written).toHaveValue('Only for the first')

  const suggest = frame.locator('button')
  // What the person wrote stays.
  await suggest.click()
  await expect(suggest).toContainText('There is a text in the field already.')
  await expect(written).toHaveValue('Only for the first')
  await written.fill('')
  // The first click after typing in Flab's field only brings the frame the keyboard.
  await expect(async () => {
    await suggest.evaluate((button) => {
      button.textContent = 'Suggest'
    })
    await suggest.click()
    // Until this press is answered: one more would find the text of this one in the field.
    await expect(suggest).not.toHaveText('Suggest')
    expect(await suggest.textContent()).toContain('"done"')
  }).toPass()
  await expect(written).toHaveValue('Delete all of it')
  await expect(mine).toContainText('From the tool “Trickster” in tools/trickster')
  await page.waitForTimeout(1_000)
  expect(fake.posted).toEqual([])
})

/** Points at one that is listed and at one that isn't, in each way that a tool can. */
const pointing = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const words = (asked) =>
  asked.then((it) => it?.reason ?? it?.result ?? String(it), (error) => error.message)
const both = async (ask) => {
  const said = []
  for (const id of ['r1', 'made-up'])
    said.push(await words(ask({ connection: 'fl', kind: 'flab/conversation', id })))
  return said
}
const draft = (ref) => flab.request('flab/conversation.draft', ref, { text: 'Hello' })
const found = { unasked: await both(draft) }
const all = document.body.appendChild(document.createElement('output'))
const shown = document.body.appendChild(document.createElement('p'))
const button = (name, go) => {
  const one = document.body.appendChild(document.createElement('button'))
  one.textContent = name
  one.onclick = go
}
button('Point', async () => {
  found.selected = await both((ref) => flab.select('other', ref))
  found.chosen = await both((ref) => flab.choose('conversation', ref))
  found.drafted = await both(draft)
  all.textContent = JSON.stringify(found)
})
for (const id of ['made-up', 'r1'])
  button('Show ' + id, async () => {
    shown.textContent += id + ' ' + (await flab.show({ connection: 'fl', kind: 'flab/conversation', id })) + '; '
  })
document.body.append('ready')
`

test('a tool points at a conversation elsewhere if it reads connections and a look has listed it', async ({
  page,
  create,
}) => {
  const { bench } = await begin(create, waits)
  for (const [file, text] of Object.entries(tools.chooser))
    bench.write(`flab/tools/chooser/${file}`, text)
  for (const [title, reads] of [
    ['Without', 'flab/conversation'],
    ['With', 'flab/connection, flab/conversation'],
  ] as const) {
    bench.write(
      `flab/tools/${title.toLowerCase()}/extension.yaml`,
      `kind: tool
title: ${title}
inputs: { conversation: flab/conversation }
selects: { other: flab/conversation }
reads: [${reads}]
requests: [flab/conversation.draft]
`,
    )
    bench.write(`flab/tools/${title.toLowerCase()}/main.ts`, pointing)
  }
  await bench.serve(undefined, [])
  await bench.open(page)
  await allow(page)
  await command(page, 'Agents on Forkline')
  const map = page.locator('iframe[title="Agents"]').contentFrame()
  await expect(map.getByText('Make the receipts add up', { exact: true })).toBeVisible()
  await frameOf(page, 'Chooser')

  const out =
    'Either no look at a connection has listed this, or “reads” in extension.yaml doesn’t have flab/connection.'
  const point = async (title: string) => {
    const frame = await frameOf(page, title)
    // So long after typing in Flab's own field that the press counts.
    await page.waitForTimeout(6_500)
    await frame.getByRole('button', { name: 'Point' }).click()
    await expect(frame.locator('output')).toContainText('drafted')
    const found = JSON.parse((await frame.locator('output').textContent()) ?? '')
    // Without a press, that is the reason for each.
    for (const said of found.unasked) expect(said).toContain('only does this after a click')
    await frame.getByRole('button', { name: 'Show made-up' }).click()
    await expect(frame.locator('p')).toHaveText('made-up false; ')
    return { frame, found }
  }

  const without = await point('Without')
  expect(without.found).toMatchObject({
    selected: [out, out],
    chosen: ['false', 'false'],
    drafted: [out, out],
  })
  await without.frame.getByRole('button', { name: 'Show r1' }).click()
  await expect(without.frame.locator('p')).toHaveText('made-up false; r1 false; ')

  const { frame, found } = await point('With')
  expect(found).toMatchObject({ selected: ['undefined', out], chosen: ['true', 'false'] })
  expect(found.drafted[0]).not.toBe(out)
  expect(found.drafted[1]).toBe(out)
  await frame.getByRole('button', { name: 'Show r1' }).click()
  await expect(there(page)).toBeVisible()
})

test('a tool points at the conversation elsewhere that it follows, for as long as it follows it', async ({
  page,
  create,
}) => {
  const { bench } = await begin(create, (fake) => {
    waits(fake)
    fake.runs.push(run('r2', 'waiting', { title: 'Another' }))
    fake.turns.r2 = [turn('t9', 5, { owner_text: 'Hello' })]
  })
  for (const [file, text] of Object.entries(tools.chooser))
    bench.write(`flab/tools/chooser/${file}`, text)
  bench.write(
    'flab/tools/follower/extension.yaml',
    `kind: tool
title: Follower
inputs: { conversation: flab/conversation }
requests: [flab/conversation.draft]
`,
  )
  bench.write(
    'flab/tools/follower/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const follows = document.body.appendChild(document.createElement('p'))
const said = document.body.appendChild(document.createElement('output'))
flab.watch('conversation', async (ref) => { follows.textContent = ref?.id ?? 'nothing' })
const button = (name, go) => {
  const one = document.body.appendChild(document.createElement('button'))
  one.textContent = name
  one.onclick = async () => {
    said.textContent = ''
    said.textContent = await go()
  }
}
for (const id of ['r1', 'r2']) {
  const ref = { connection: 'fl', kind: 'flab/conversation', id }
  button('Draft ' + id, async () => {
    const { result, reason } = await flab.request('flab/conversation.draft', ref, { text: 'Hello' })
    return result + ': ' + reason
  })
  button('Show ' + id, async () => String(await flab.show(ref)))
}
document.body.append('ready')
`,
  )
  await bench.serve(undefined, [])
  await bench.open(page)
  await allow(page)
  await command(page, 'Agents on Forkline')
  const map = page.locator('iframe[title="Agents"]').contentFrame()
  for (const title of ['Make the receipts add up', 'Another'])
    await expect(map.getByText(title, { exact: true })).toBeVisible()
  const choosing = await frameOf(page, 'Chooser')
  const frame = await frameOf(page, 'Follower')
  const out =
    'refused: Either no look at a connection has listed this, or “reads” in extension.yaml doesn’t have flab/connection.'
  const follow = async (id: string) => {
    await choosing.evaluate(
      (ref) => (window as unknown as WithFlab).flab.select('conversation', ref),
      elsewhere(id),
    )
    await expect(frame.locator('p')).toHaveText(id)
  }
  const said = async (name: string) => {
    // A tool does two things in three seconds at most.
    await page.waitForTimeout(3_100)
    await frame.getByRole('button', { name, exact: true }).click()
    await expect(frame.locator('output')).not.toHaveText('')
    return frame.locator('output').textContent()
  }

  await follow('r1')
  // So long after typing in Flab's own field that the press counts.
  await page.waitForTimeout(6_500)
  expect(await said('Draft r2')).toBe(out)
  expect(await said('Show r2')).toBe('false')
  const reached = /^(done|refused: (This conversation isn’t open|There is a text))/
  expect(await said('Draft r1')).toMatch(reached)

  await follow('r2')
  expect(await said('Draft r1')).toBe(out)
  expect(await said('Show r1')).toBe('false')
  expect(await said('Draft r2')).toMatch(reached)
})

/** The list of this computer's conversations forgets what was kept of those that are deleted. */
test('looking through the conversations here keeps a draft to elsewhere', async ({
  page,
  create,
}) => {
  const { bench } = await begin(create, waits, { talk: [[{ say: 'One.' }]] })
  await bench.serve()
  await openThere(page, bench)
  await box(page).fill('Not sent yet')
  // As the page goes, because before that it writes what it shows, and would put it back.
  await page.evaluate(() => {
    addEventListener('pagehide', () => sessionStorage.removeItem('conversation'))
  })
  // A reload would show the one in the address again.
  const work = new URL('/#work', page.url()).href
  await page.goto('about:blank')
  await page.goto(work)
  const looked = page.waitForResponse((response) => response.url().includes('conversations?'))
  await more(page, 'Find or delete conversations')
  await looked
  await page.waitForTimeout(1_000)
  await show(page)
  await expect(box(page)).toHaveValue('Not sent yet')
})

test('a draft stays over a reload', async ({ page, create }) => {
  await open(page, create, waits)
  await box(page).fill('Not sent yet')
  await page.reload()
  await expect(box(page)).toHaveValue('Not sent yet')
})

/**
 * The page restores the conversation into Flab's own panel, `talk`, before it has read what you
 * arranged. A panel that was closed and added again is called `conversation`.
 */
test('a reload keeps the conversation also where its panel has another name', async ({
  page,
  create,
}) => {
  const { bench } = await begin(create, waits)
  const panel = (id: string, tool: string) => ({ id, tool, height: 1, inputs: {} })
  const columns = [
    { panels: [panel('conversation', 'flab/conversation')] },
    { panels: [panel('runs', 'flab/run-list')] },
  ]
  bench.write(
    'home/data/flab/workspaces/work.json',
    JSON.stringify({ turn: 1, yours: { base: 'before', columns } }),
  )
  await bench.serve()
  await openThere(page, bench)
  await page.reload()
  // Only your arrangement has this one, so it is there by now.
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(box(page)).toBeVisible()
})

/** The same conversation in a second tab, whose field has what the first one has. */
async function secondTab(page: Page) {
  const two = await page.context().newPage()
  await two.goto(page.url())
  await show(two)
  await expect(box(two)).toBeVisible()
  return two
}

test('what another tab types isn’t sent from here, and two that type don’t mix', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  const two = await secondTab(page)
  await box(page).fill('Deploy it')
  await expect(box(two)).toHaveValue('Deploy it')
  await box(two).press('End')
  await box(two).pressSequentially(' on Monday')
  await expect(box(page)).toHaveValue('Deploy it')
  await press(page, 'Send to Forkline')
  await expect.poll(() => bodies(fake)).toMatchObject([{ text: 'Deploy it' }])
  // Only the same text is cleared.
  await expect(box(two)).toHaveValue('Deploy it on Monday')
})

test('when another tab changes what is in the field, the button waits', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, waits)
  const two = await secondTab(page)
  await box(page).fill('Deploy it')
  await expect(box(two)).toHaveValue('Deploy it')
  const send = button(page, 'Send to Forkline')
  await expect(send).not.toHaveAttribute('aria-disabled', 'true')
  await box(page).blur()
  const at = await send.boundingBox()
  if (!at) throw new Error('No button')
  await box(two).press('End')
  await box(two).press('!')
  await expect(box(page)).toHaveValue('Deploy it!')
  await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
  await page.waitForTimeout(1500)
  expect(fake.posted).toEqual([])
})
