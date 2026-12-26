/** Pictures of the map with what is on a fake Forkline on this computer. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { Bench, type Step, write as writes } from './bench.ts'
import { click, openTalk, talk, write } from './talking.ts'
import { ago, allow, asking, connect, Forkline, run, startCall, worker } from './there.ts'

const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/there-map')
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const only = process.env.SCENES?.split(',')
const sizes = process.env.SIZES?.split(',') ?? ['desktop', 'phone']

const child = (id: string, title: string, status: string): Step => ({
  send: [
    'opencode/session/child_update',
    {
      rootSessionId: 's1',
      childSessionId: id,
      parentSessionId: 's1',
      title,
      type: 'status',
      status,
    },
  ],
})
const here: Step[] = [
  child('a', 'Find callers', 'running'),
  child('a', 'Find callers', 'completed'),
  child('b', 'Change billing', 'running'),
]

/** A foreman that asks, started from here as task `t1`. */
function ours(fake: Forkline) {
  asking(fake, { foreman: { root_task_id: 't1' } })
}

/** So many more that somebody else started, in all states. */
function others(fake: Forkline, count: number) {
  const states = ['working', 'working', 'waiting', 'finished', 'stopped', 'cancelled']
  const titles = [
    'Move to the new mailer',
    'Drop the old API',
    'Speed up the search',
    'Fix the flaky login test',
    'Update the dependencies',
    'Write the upgrade guide',
  ]
  for (let number = 0; number < count; number++) {
    const state = states[number % states.length] as string
    const over = ['finished', 'stopped', 'cancelled'].includes(state)
    fake.runs.push(
      run(`x${number}`, state, {
        title: titles[number % titles.length],
        ...(over && { ended_at: ago(number + 3) }),
        ...(state === 'stopped' && {
          stop: { reason: 'failed', text: 'The last turn failed.' },
        }),
      }),
    )
  }
  if (count > 2) fake.workers.x0 = [worker('y1', 'Send with the new client', 'running')]
}

interface Scene {
  fake(fake: Forkline): void
  /** What the agent does in its turn. Without it, nobody talks and the map follows Forkline. */
  turn?: Step[]
  /** A run of this computer is made from the conversation. */
  withRun?: boolean
  show?(page: Page, fake: Forkline): Promise<void>
}

const map = (page: Page) => tool(page, 'Agents')
const reads = (page: Page) => page.waitForTimeout(5_500)

const both = (fake: Forkline) => {
  ours(fake)
  others(fake, 3)
}

const scenes: Record<string, Scene> = {
  conversation: { fake: both, turn: [...here, ...startCall('f1', 't1')], withRun: true },
  lanes: {
    fake: both,
    turn: [...here, ...startCall('f1', 't1')],
    withRun: true,
    async show(page) {
      await map(page).getByRole('button', { name: 'Time', exact: true }).click()
    },
  },
  group: { fake: both, turn: [...here, ...startCall('f1')] },
  'group-open': {
    fake: both,
    turn: [...here, ...startCall('f1')],
    async show(page) {
      await map(page)
        .getByRole('treeitem', { name: /^Elsewhere: Forkline/ })
        .click()
    },
  },
  'follow-0': { fake: () => {} },
  'follow-1': {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'working')
    },
  },
  'follow-12': {
    fake(fake) {
      asking(fake)
      others(fake, 11)
    },
  },
  'follow-lanes': {
    fake(fake) {
      asking(fake)
      others(fake, 11)
    },
    async show(page) {
      await map(page).getByRole('button', { name: 'Time', exact: true }).click()
    },
  },
  waiting: {
    fake: both,
    turn: [...here, ...startCall('f1', 't1')],
    async show(page, fake) {
      fake.tooMany = true
      await expect(map(page).locator('#as-of')).toContainText('wait until', { timeout: 70_000 })
    },
  },
  lost: {
    fake: both,
    async show(page, fake) {
      fake.lost = true
      await expect(map(page).locator('#as-of')).toContainText('No connection', { timeout: 70_000 })
    },
  },
}

async function talkThenMap(page: Page, bench: Bench, scene: Scene) {
  await openTalk(page, bench)
  await write(page, 'Fix the totals on Forkline')
  const line = talk(page).locator('#agents')
  await expect(line).toContainText('on Forkline', { timeout: 20_000 })
  if (scene.withRun) {
    await click(page, 'Next step')
    const make = page
      .getByRole('dialog', { name: 'Next step' })
      .getByRole('button', { name: 'Make the work item', exact: true })
    await expect(make).not.toHaveAttribute('aria-disabled', 'true')
    await make.click()
    const [item] = (await bench.flab('work')).work
    await bench.flab('run', '--work', item.ref.id)
    await expect(line).toContainText('in a run', { timeout: 20_000 })
  }
  await reads(page)
  await line.click()
  await expect(map(page).getByRole('treeitem').first()).toBeVisible()
}

for (const theme of themes) {
  for (const [name, scene] of Object.entries(scenes)) {
    if (only && !only.includes(name)) continue
    for (const [size, width, height] of [
      ['desktop', 1440, 900],
      ['phone', 390, 844],
    ] as const) {
      if (!sizes.includes(size)) continue
      const fake = new Forkline()
      const stop = await fake.start()
      scene.fake(fake)
      const bench = await Bench.create({
        talk: [[...(scene.turn ?? []), { say: 'I started it on Forkline.' }]],
        builder: [[Bench.until('go'), writes('right')]],
      })
      connect(bench, fake)
      await bench.serve()
      const context = await browser.newContext({
        viewport: { width, height },
        ...(size === 'phone' && { hasTouch: true, isMobile: true }),
      })
      const page = await context.newPage()
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      try {
        await bench.open(page)
        await allow(page)
        if (scene.turn) await talkThenMap(page, bench, scene)
        else {
          await page.reload()
          await command(page, 'Agents on Forkline')
          await expect(map(page).locator('#as-of')).toContainText('as of', { timeout: 20_000 })
        }
        await page.waitForTimeout(500)
        await scene.show?.(page, fake)
        await page.locator('iframe[title="Agents"]').scrollIntoViewIfNeeded()
        await page.waitForTimeout(800)
        await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
        // The panel alone, to put states side by side.
        await slot(page, 'Agents').screenshot({
          path: join(folder, `panel-${name}-${size}-${theme}.png`),
        })
        console.log(name, size, theme)
      } catch (error) {
        console.log(name, size, theme, 'FAILED', (error as Error).message.slice(0, 600))
        await page.screenshot({ path: join(folder, `failed-${name}-${size}-${theme}.png`) })
      } finally {
        bench.let('go')
        await context.close()
        await bench.close().catch((error: Error) => console.log(error.message))
        await stop()
      }
    }
  }
}
await browser.close()
