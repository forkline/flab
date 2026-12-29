/**
 * One conversation for a tool and for the workspace that it is in. The agent follows a script, and
 * the draft of the workspace is made up, so this is about the page.
 */
import type { Page } from '@playwright/test'
import { untilItCounts } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { counter } from './asking.ts'
import { type Bench, expect, test } from './base.ts'
import { Bench as Benches } from './bench.ts'
import { FakeDraft } from './fake-draft.ts'
import { endedTurns, idOfMaking, openMaking, send, shows, side, stage } from './making.ts'

const shown = { tool: 'counter', revision: 1 }
const count = { id: 'count', tool: 'local/counter', draft: 'new' as const, shown }
const runs = { id: 'runs', tool: 'flab/run-list', draft: 'new' as const }
const beside = {
  title: 'Costs',
  columns: [
    { width: 30, panels: [runs] },
    { width: 70, panels: [count] },
  ],
}
const waits = { id: 'waits', tool: 'flab/needs-you', draft: 'new' as const }
const three = {
  title: 'Costs',
  columns: [
    { width: 30, panels: [runs] },
    { width: 70, panels: [{ ...count, height: 2 }, waits] },
  ],
}

/** The counter is there alone, and was pressed once. Then the agent makes a workspace around it. */
async function begin(page: Page, create: (engines: object) => Promise<Bench>) {
  const bench = await create({
    maker: [
      [shows('counter', counter), { say: 'It counts.' }],
      [Benches.until('beside'), { say: 'Your runs are at its left.' }],
      [Benches.until('three'), { say: 'And below it what waits for you.' }],
    ],
  })
  await bench.serve(undefined, [])
  const draft = new FakeDraft()
  await draft.on(page)
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  if ((page.viewportSize()?.width ?? 0) < 760) await side(page, 'Look').click()
  const pressed = stage(page)
    .frameLocator('iframe[title="Counter"]')
    .getByText(/^Pressed/)
  await pressed.click()
  await expect(pressed).toHaveText('Pressed 1 times')
  await endedTurns(bench, await idOfMaking(page), 1)
  return { bench, draft, pressed }
}
/** A preview in it has the same name. */
const panel = (page: Page, name: string) =>
  stage(page).getByRole('region', { name, exact: true }).first()
const bar = (page: Page) => stage(page).getByRole('group', { name: 'What to do with it' })

for (const [width, height] of [
  [1360, 820],
  [390, 844],
] as const)
  test(`one tool becomes a workspace, and nothing loads again, at ${width}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const { bench, draft, pressed } = await begin(page, create)
    const isPhone = width < 760
    // The bar is there for one tool already, and it stays where it is.
    const keep = bar(page).getByRole('button', { name: 'Keep', exact: true })
    await expect(bar(page)).toContainText('Not kept yet')
    // The field below it can be higher while the agent works.
    const place = async () => {
      const [all, button] = await Promise.all([stage(page).boundingBox(), keep.boundingBox()])
      const end = (box: typeof all) => [
        (box?.x ?? 0) + (box?.width ?? 0),
        (box?.y ?? 0) + (box?.height ?? 0),
      ]
      return end(button).map((at, axis) => Math.round((end(all)[axis] as number) - at))
    }
    const before = await place()

    await send(page, 'Put my runs at its left')
    draft.show(beside)
    bench.let('beside')
    await expect(stage(page).getByRole('textbox', { name: 'Title of the workspace' })).toHaveValue(
      'Costs',
    )
    const undo = bar(page).getByRole('button', { name: 'Undo', exact: true })
    await expect(undo).toBeVisible()
    await expect(bar(page)).toContainText('Not kept yet')
    expect(await place()).toEqual(before)
    if (isPhone)
      await stage(page)
        .getByRole('button', { name: /^Counter/ })
        .click()
    // The very same page of the tool: what was done in it is still there.
    await expect(pressed).toHaveText('Pressed 1 times')
    if (!isPhone) {
      await expect(panel(page, 'Runs')).toBeVisible()
      const [left, right] = await Promise.all(
        ['Runs', 'Counter'].map(async (name) => (await panel(page, name).boundingBox())?.x ?? 0),
      )
      expect(left).toBeLessThan(right as number)
    }

    await send(page, 'And below it, what waits for me')
    draft.show(three)
    bench.let('three')
    const last = stage(page).getByRole('button', { name: /^Needs you/ })
    if (isPhone) await expect(last).toHaveAccessibleName('Needs you has something new')
    else {
      // The new one, and the one that got lower. Marked for a moment, and all of it is new, so no
      // panel says that.
      const marked = stage(page).locator('.slot.marked')
      await expect(marked).toHaveCount(2)
      await expect(marked).toHaveCount(0)
      await expect(stage(page).getByText('New', { exact: true })).toHaveCount(0)
    }
    await expect(pressed).toHaveText('Pressed 1 times')

    // The line above the field goes then, and the bar moves with it.
    await endedTurns(bench, await idOfMaking(page), 3)
    const press = async (name: string) => {
      const button = bar(page).getByRole('button', { name, exact: true })
      await untilItCounts(button)
      await button.click()
    }
    await press('Undo')
    await expect(isPhone ? last : panel(page, 'Needs you')).toHaveCount(0)
    await expect(pressed).toHaveText('Pressed 1 times')

    await press('Keep')
    await expect(bar(page)).toContainText('Kept.')
    // One press for all of it, and no question.
    await expect(page.getByRole('dialog')).toHaveCount(0)
    expect(draft.sent.map(({ to }) => to)).toEqual(['change', 'keep'])
    expect(draft.sent.at(-1)?.body).toMatchObject({ turn: 3, title: 'Costs' })
    await expect(bar(page).getByRole('link', { name: 'Open it' })).toHaveAttribute('href', '#costs')
    await press('Take it back')
    await expect(bar(page)).toContainText('Not kept yet')
  })

test('what the person arranges is a step like any other, and one that they close too', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, draft, pressed } = await begin(page, create)
  await send(page, 'Put my runs at its left')
  draft.show(beside)
  bench.let('beside')
  await stage(page).getByRole('button', { name: 'Arrange', exact: true }).click()
  await page.keyboard.press('Shift+ArrowRight')
  await expect.poll(() => draft.sent.at(-1)?.body).toMatchObject({ do: 'arrange', turn: 1 })
  await stage(page).getByRole('button', { name: 'Done' }).click()
  await expect(bar(page)).toBeVisible()
  await expect(pressed).toHaveText('Pressed 1 times')
  await panel(page, 'Runs').getByRole('button', { name: 'Close Runs' }).click()
  await expect(panel(page, 'Runs')).toHaveCount(0)
  await expect.poll(() => draft.sent.length).toBe(2)
  expect(JSON.stringify(draft.sent.at(-1)?.body)).not.toContain('flab/run-list')
  await expect(pressed).toHaveText('Pressed 1 times')
})

test('“Files” and “It may” are in the menu of a panel', async ({ page, create }) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, draft } = await begin(page, create)
  await send(page, 'Put my runs at its left')
  draft.show(beside)
  bench.let('beside')
  const made = panel(page, 'Counter')
  await made.getByRole('button', { name: 'Files, and what it may do' }).click()
  await made.getByRole('button', { name: 'It may', exact: true }).click()
  await expect(made.getByRole('listitem').filter({ hasText: /^Read: Run/ })).toBeVisible()
  await made.getByRole('button', { name: 'Back' }).click()
  await expect(made.getByText(/^Read: Run/)).toHaveCount(0)
})

test('in a workspace that you had, what is new and what changed says so', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1360, height: 820 })
  const { bench, draft } = await begin(page, create)
  await send(page, 'Put it into my runs')
  draft.name = 'runs'
  draft.show({
    title: 'Runs',
    columns: [{ panels: [{ ...runs, draft: 'changed' }] }, { panels: [count] }],
  })
  bench.let('beside')
  await expect(panel(page, 'Runs').getByText('Changed', { exact: true })).toBeVisible()
  await expect(panel(page, 'Counter').getByText('New', { exact: true })).toBeVisible()
  await expect(stage(page).getByRole('heading', { name: 'Runs' }).first()).toBeVisible()
  await expect(stage(page).getByRole('textbox')).toHaveCount(0)
})

for (const theme of ['paper', 'night'])
  for (const [width, height] of [
    [390, 844],
    [1360, 560],
    [1440, 900],
  ] as const)
    test(`a workspace in the making fits, in ${theme} at ${width} × ${height}`, async ({
      page,
      create,
    }) => {
      await page.setViewportSize({ width, height })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const { bench, draft } = await begin(page, create)
      await send(page, 'All of it')
      draft.show({ ...three, title: 'A_very_long_title_without_any_place_to_break_it_into_two' })
      bench.let('beside')
      await expect(bar(page).getByRole('button', { name: 'Undo', exact: true })).toBeVisible()
      const keep = bar(page).getByRole('button', { name: 'Keep', exact: true })
      await expect(keep).toBeInViewport({ ratio: 1 })
      if (process.env.SHOTS) await page.waitForTimeout(700)
      if (process.env.SHOTS)
        await page.screenshot({ path: `${process.env.SHOTS}/${width}-${height}-${theme}.png` })
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      if (width < 760) expect(await lowControls(page)).toEqual([])
    })
