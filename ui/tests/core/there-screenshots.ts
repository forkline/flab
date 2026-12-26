/** Pictures of a conversation with a foreman elsewhere, with a fake Forkline. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { Bench } from './bench.ts'
import {
  ago,
  asking,
  box,
  button,
  connect,
  Forkline,
  openThere,
  press,
  there,
  turn,
  worker,
} from './there.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'there',
)
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const only = process.env.SCENES?.split(',')
const sizes = process.env.SIZES?.split(',') ?? ['desktop', 'phone']

const scenes: Record<
  string,
  { fake(fake: Forkline): void; show?(page: Page, fake: Forkline): Promise<void> }
> = {
  working: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'working', {
        open_workers: [{ task_id: 'w2', title: 'Change shop', status: 'running' }],
      })
      fake.turns.r1?.pop()
    },
  },
  asks: {
    fake: (fake) => asking(fake),
    async show(page) {
      await press(page, 'Staging')
    },
  },
  'asks-freely': {
    fake: (fake) =>
      asking(fake, {
        question: { id: 'q2', text: 'How should a total of exactly half a cent be rounded?' },
      }),
  },
  waits: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'waiting', {
        on_hold: true,
        open_workers: [{ task_id: 'w2', title: 'Change shop', status: 'pending' }],
      })
    },
  },
  stopped: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'stopped', {
        stop: { reason: 'failed', text: 'The last turn failed: the runner ran out of memory.' },
      })
    },
  },
  finished: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'finished', {
        ended_at: ago(1),
        final_report: { done: 2, failed: 0, cancelled: 0 },
      })
    },
  },
  cancelled: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'cancelled', { ended_at: ago(1) })
    },
  },
  cancel: {
    fake(fake) {
      asking(fake, {
        open_launches: [{ task_id: 'l1', routine_name: 'Nightly', status: 'running' }],
      })
    },
    async show(page) {
      await press(page, 'Cancel run…')
      await expect(button(page, 'Cancel run')).not.toHaveAttribute('aria-disabled', 'true')
    },
  },
  'read-only': {
    fake(fake) {
      asking(fake)
      fake.scopes = ['runners:read']
    },
  },
  lost: {
    fake: (fake) => asking(fake),
    async show(page, fake) {
      fake.lost = true
      await expect(there(page).locator('.lost')).toBeVisible({ timeout: 30_000 })
    },
  },
  unclear: {
    fake(fake) {
      asking(fake)
      fake.set('r1', 'waiting')
    },
    async show(page, fake) {
      fake.vanishes = true
      await box(page).fill('Use the copy of production.')
      await press(page, 'Send to Forkline')
      await expect(button(page, 'Send again')).toBeVisible()
    },
  },
  long: {
    fake(fake) {
      asking(fake)
      fake.turns.r1 = Array.from({ length: 30 }, (_, at) =>
        turn(`t${at}`, 300 - at * 9, {
          owner_text: `Step ${at + 1}, please.`,
          answer: `Step ${at + 1} is done.\n\n- The tests pass\n- Nothing else changed`,
        }),
      )
      fake.workers.r1 = [worker('w1', 'Find the callers', 'completed', { ended_at: ago(100) })]
    },
    async show(page) {
      // The capture leaves a small frame empty until something in it has moved.
      const tool = page.frameLocator('iframe[title="Conversation"]').locator('main')
      await tool.hover()
      await page.mouse.wheel(0, -120)
    },
  },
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
      const bench = await Bench.create()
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
        await openThere(page, bench)
        await page.waitForTimeout(800)
        await scene.show?.(page, fake)
        await page.waitForTimeout(800)
        await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
        console.log(name, size, theme)
      } catch (error) {
        console.log(name, size, theme, 'FAILED', (error as Error).message.slice(0, 600))
        await page.screenshot({ path: join(folder, `failed-${name}-${size}-${theme}.png`) })
      } finally {
        await context.close()
        await bench.close()
        await stop()
      }
    }
  }
}
await browser.close()
