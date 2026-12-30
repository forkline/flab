/** Dragging, which is only a faster way for what "Place" does in words, and the lines. */
import type { Page } from '@playwright/test'
import { selectRun, slot, title, tool } from '../flab.ts'
import { expectReadable } from '../look.ts'
import { type Bench, expect, test } from './base.ts'

const workspace = `title: X
layout:
  columns:
    - panels:
        - { id: list, tool: flab/run-list }
    - panels:
        - { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }
        - { id: work, tool: flab/work-list }
`

async function open(page: Page, bench: Bench) {
  await page.setViewportSize({ width: 1440, height: 900 })
  bench.write('flab/workspaces/x.yaml', workspace)
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#x', url).href)
  await bench.start()
  await selectRun(page, /Answer right/)
}

const bar = (page: Page) => page.getByRole('group', { name: 'Arranging' })
const said = (page: Page) => page.locator('main .workspace:visible p.said')
const settled = (page: Page) => expect(page.locator('.cover.settling')).toHaveCount(0)
const handle = (page: Page, name: string) => page.getByRole('button', { name, exact: true })

async function start(page: Page) {
  await page.getByRole('button', { name: 'Arrange', exact: true }).click()
  await expect(bar(page)).toBeVisible()
}

async function middle(selector: ReturnType<Page['locator']>) {
  await expect(selector).toBeVisible()
  const box = await selector.boundingBox()
  if (!box) throw new Error('it has no box')
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
}

const frames = ['Runs', 'Run', 'Work items']
const count = async (page: Page) => {
  for (const name of frames) {
    await tool(page, name)
      .locator('body')
      .evaluate((body) => {
        body.dataset.count = '1'
      })
  }
}
const stillCounted = async (page: Page) => {
  for (const name of frames) {
    await expect(tool(page, name).locator('body')).toHaveAttribute('data-count', '1')
  }
}

type Pointer = {
  down(x: number, y: number): Promise<void>
  move(x: number, y: number): Promise<void>
  up(): Promise<void>
}

const mouse = (page: Page): Pointer => ({
  async down(x, y) {
    await page.mouse.move(x, y)
    await page.mouse.down()
  },
  move: (x, y) => page.mouse.move(x, y, { steps: 4 }),
  up: () => page.mouse.up(),
})

/** A finger, as the browser itself says it. */
async function finger(page: Page): Promise<Pointer> {
  const session = await page.context().newCDPSession(page)
  await session.send('Emulation.setTouchEmulationEnabled', { enabled: true })
  let at = { x: 0, y: 0 }
  const send = async (type: 'touchStart' | 'touchMove' | 'touchEnd', points: object[]) => {
    await session.send('Input.dispatchTouchEvent', { type, touchPoints: points as never })
  }
  return {
    async down(x, y) {
      at = { x, y }
      await send('touchStart', [at])
    },
    async move(x, y) {
      for (let step = 1; step <= 4; step++) {
        await send('touchMove', [
          { x: at.x + ((x - at.x) * step) / 4, y: at.y + ((y - at.y) * step) / 4 },
        ])
      }
      at = { x, y }
    },
    up: () => send('touchEnd', []),
  }
}

/** Takes a panel by its name to a place on another one. */
async function drag(page: Page, pointer: Pointer, from: string, to: string, zone: string) {
  await settled(page)
  const start = await middle(handle(page, from))
  await pointer.down(start.x, start.y)
  const over = await middle(slot(page, to))
  await pointer.move(over.x, over.y)
  const target = await middle(page.locator(`[data-zone=${zone}]`))
  await pointer.move(target.x, target.y)
  await expect(page.locator(`[data-zone=${zone}]`)).toHaveClass(/aimed/)
  await pointer.up()
}

const places: [string, RegExp][] = [
  ['above', /“Work items” is now in column 1 of 2, above “Runs”\./],
  ['below', /“Work items” is now in column 1 of 2, below “Runs”\./],
  ['left', /“Work items” is now in column 1 of 3/],
  ['right', /“Work items” is now in column 2 of 3/],
  ['tab', /as a tab with “Runs”/],
  ['swap', /“Work items” and “Runs” have changed places\./],
]

for (const kind of ['mouse', 'touch']) {
  test(`a panel is dragged to all six places by ${kind}, and no frame loads again`, async ({
    page,
    create,
    browserName,
  }) => {
    test.skip(browserName === 'webkit' && kind === 'touch', 'A finger is moved with CDP')
    const bench = await create()
    await open(page, bench)
    await count(page)
    await start(page)
    const pointer = kind === 'mouse' ? mouse(page) : await finger(page)
    for (const [zone, words] of places) {
      await drag(page, pointer, 'Work items', 'Runs', zone)
      await expect(said(page)).toHaveText(words)
      await bar(page).getByRole('button', { name: 'Undo' }).click()
      await expect(said(page)).toHaveText('Undone.')
    }
    await stillCounted(page)
    await expect(title(page)).toHaveText('Answer right')
  })
}

test('Escape stops a drag, a line between two panels is dragged, and Flab stays quick', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  await count(page)
  await start(page)
  await settled(page)
  const from = await middle(handle(page, 'Work items'))
  await page.mouse.move(from.x, from.y)
  await page.mouse.down()
  const over = await middle(slot(page, 'Runs'))
  await page.mouse.move(over.x, over.y, { steps: 5 })
  await expect(page.locator('[data-zone]')).toHaveCount(6)
  for (const zone of await page.locator('[data-zone]').all()) {
    const box = await zone.boundingBox()
    expect(Math.min(box?.width ?? 0, box?.height ?? 0)).toBeGreaterThanOrEqual(24)
  }
  await page.keyboard.press('Escape')
  await expect(page.locator('[data-zone]')).toHaveCount(0)
  await page.mouse.up()
  // It stopped the drag, and nothing else.
  await expect(bar(page)).toBeVisible()
  await expect(said(page)).toContainText('Arranging.')

  const width = async () => (await slot(page, 'Runs').boundingBox())?.width ?? 0
  const before = await width()
  const line = page.locator('.pull.upright')
  await expect(line).toHaveCount(1)
  expect((await line.boundingBox())?.width).toBeGreaterThanOrEqual(24)
  const at = await middle(line)
  await page.mouse.move(at.x, at.y)
  await page.mouse.down()
  await page.mouse.move(at.x + 130, at.y, { steps: 5 })
  // Nothing moves before it is let go.
  expect(await width()).toBe(before)
  await page.mouse.up()
  await expect.poll(width).toBeGreaterThan(before + 60)
  await expect(page.locator('.pull.level')).toHaveCount(1)
  await stillCounted(page)

  // Many moves while the tools answer.
  await page.evaluate(() => {
    const long: number[] = []
    Object.assign(window, { long })
    new PerformanceObserver((list) => {
      long.push(...list.getEntries().map((entry) => entry.duration))
    }).observe({ entryTypes: ['longtask'] })
  })
  await settled(page)
  const again = await middle(handle(page, 'Work items'))
  await page.mouse.move(again.x, again.y)
  await page.mouse.down()
  for (let i = 0; i < 60; i++) {
    await page.mouse.move(100 + ((i * 97) % 1200), 150 + ((i * 53) % 600), { steps: 2 })
    if (i % 10 === 0) await bench.start()
  }
  await page.mouse.up()
  const long = await page.evaluate(() => (window as unknown as { long: number[] }).long)
  console.log('tasks over 50 ms while dragging:', long)
  expect(long.filter((duration) => duration > 100)).toEqual([])
})

test('the lines say who follows whom without their colour, in every theme, and only here', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  const lines = page.getByRole('list', { name: 'Connections' }).getByRole('listitem')
  await expect(lines).toHaveCount(0)
  await start(page)
  await expect(lines).toHaveCount(0)
  await bar(page).getByRole('button', { name: 'Connections' }).click()
  await expect(lines).toHaveText(['Run follows Runs: run'])
  await expect(page.locator('svg path.line')).toHaveAttribute('marker-end', /arrow/)
  for (const theme of ['Paper', 'Ink', 'Night', 'Blueprint']) {
    await page.getByRole('button', { name: 'Commands' }).click()
    await page.getByRole('combobox', { name: 'Find a command' }).fill(`Theme: ${theme}`)
    await page.keyboard.press('Enter')
    await expect(lines).toHaveCount(1)
    await expectReadable(page)
  }
  await bar(page).getByRole('button', { name: 'Done' }).click()
  await expect(lines).toHaveCount(0)
})
