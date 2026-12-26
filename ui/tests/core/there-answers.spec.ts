/** A foreman on a fake Forkline writes `flab` blocks into its answer. A press writes, and only a person sends. */
import type { Page } from '@playwright/test'
import { slot } from '../flab.ts'
import { bars, choice, fence } from './answers.ts'
import { expect, test } from './base.ts'
import type { Bench as Options } from './bench.ts'
import { talk } from './talking.ts'
import { allow, asking, box, connect, Forkline, press, show, there, turn } from './there.ts'

test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

/** A foreman whose last answer is `answer`. It waits, unless it is left with its open question. */
async function open(
  page: Page,
  create: typeof Options.create,
  answer: string,
  prepare: (fake: Forkline) => void = (fake) => fake.set('r1', 'waiting'),
) {
  const fake = new Forkline()
  stop = await fake.start()
  asking(fake)
  fake.turns.r1 = [turn('t1', 5, { kind: 'start', prompt: 'Name it.', answer })]
  prepare(fake)
  const bench = await create()
  connect(bench, fake)
  await bench.serve()
  await bench.open(page)
  await allow(page)
  await show(page, 'r1')
  await expect(there(page)).toBeVisible()
  return fake
}

const called = (page: Page) =>
  talk(page).getByRole('group', { name: `${choice.label}, from the agent` })
const say = (page: Page) => called(page).getByRole('button', { name: /flab say/ })

/** Right after something appeared, a press doesn't count. So a test presses again. */
async function pressBlock(page: Page, then: () => Promise<void>) {
  await expect(async () => {
    await say(page).click()
    await then()
  }).toPass({ intervals: [700], timeout: 20_000 })
}

const words = 'What should it be called? flab say'

test('a choice puts its words into the strip for Forkline, and only its button sends them', async ({
  page,
  create,
}) => {
  const fake = await open(page, create, fence(choice))
  await pressBlock(page, () => expect(box(page)).toHaveValue(words, { timeout: 700 }))
  await expect(there(page)).toContainText('From the tool “Conversation”. Read it first.')
  // No field of an engine here has them, and nothing has left.
  await expect(
    slot(page, 'Conversation').getByRole('region', { name: 'Write to the engine' }),
  ).toHaveCount(0)
  expect(fake.posted).toEqual([])
  await press(page, 'Send to Forkline')
  await expect.poll(() => fake.posted.map(({ body }) => body)).toMatchObject([{ text: words }])
  // From the entries: what was sent is the option.
  await expect(called(page)).toContainText('Your answer', { timeout: 45_000 })
  await expect(called(page).getByRole('button')).toHaveCount(0)
})

test('other words than an option leave the block answered below', async ({ page, create }) => {
  await open(page, create, fence(choice))
  await expect(say(page)).toBeVisible()
  await box(page).fill('Something else')
  await press(page, 'Send to Forkline')
  await expect(called(page)).toContainText('Answered below', { timeout: 45_000 })
})

test('while Forkline asks something, a press says why it puts nothing into the field', async ({
  page,
  create,
}) => {
  const fake = await open(page, create, fence(choice), () => {})
  await expect(there(page)).toContainText('Forkline asks')
  await pressBlock(page, () =>
    expect(called(page).getByRole('status')).toHaveText(
      'Forkline asks you something below. Answer that first.',
      { timeout: 700 },
    ),
  )
  await expect(box(page)).toHaveValue('')
  expect(fake.posted).toEqual([])
})

test('a block that Forkline cut in its middle says that it isn’t complete', async ({
  page,
  create,
}) => {
  await open(page, create, fence(bars).slice(0, -20), (fake) => fake.set('r1', 'working'))
  const answer = talk(page).getByRole('article', { name: /^Answer, / })
  await expect(answer).toContainText('It ended before it was complete.')
  await expect(talk(page).locator('.flab-drawing')).toHaveCount(0)
})
