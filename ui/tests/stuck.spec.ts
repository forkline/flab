import { readFile } from 'node:fs/promises'
import { type Browser, expect, type Frame } from '@playwright/test'
import { test } from './base.ts'
import { oneProcess, openRaw, openRuns, selectRun, slot, title, tool } from './flab.ts'

// Every test here has a tool that loops, or counts what it takes of the processor, as Chromium says it.
test.skip(({ browserName }) => browserName === 'webkit', oneProcess)

const loop = () => {
  for (;;);
}

/** Starts something that never returns, without waiting for it. */
const start = (frame: Frame, code: () => void) => void frame.evaluate(code).catch(() => {})

/** Processor time used by all page processes, in ticks of 10 ms. */
async function busy(browser: Browser) {
  const session = await browser.newBrowserCDPSession()
  const { processInfo } = await session.send('SystemInfo.getProcessInfo')
  await session.detach()
  let ticks = 0
  for (const { id, type } of processInfo) {
    if (type !== 'renderer') continue
    const stat = await readFile(`/proc/${id}/stat`, 'utf8').catch(() => '')
    const [user, system] = stat
      .slice(stat.lastIndexOf(')') + 2)
      .split(' ')
      .slice(11, 13)
    ticks += Number(user ?? 0) + Number(system ?? 0)
  }
  return ticks
}

test('a tool in an endless loop freezes nothing else and can be closed', async ({
  page,
  browser,
}) => {
  await openRuns(page)
  await expect(tool(page, 'Runs').getByRole('button')).toHaveCount(3)
  const stuck = await openRaw(page)
  const twin = await openRaw(page)
  start(stuck, loop)

  const alert = slot(page, 'Raw').first().getByRole('alert')
  await expect(alert).toHaveText(/isn’t responding/, { timeout: 7_000 })
  await expect(page.getByRole('alert')).toHaveCount(1)

  // The shell, the other tools and a second copy of the same tool all keep working.
  const longest = await page.evaluate(async () => {
    let longest = 0
    let last = performance.now()
    for (let frame = 0; frame < 60; frame++) {
      await new Promise(requestAnimationFrame)
      longest = Math.max(longest, performance.now() - last)
      last = performance.now()
    }
    return longest
  })
  expect(longest).toBeLessThan(200)
  expect(await twin.evaluate(() => 1 + 1)).toBe(2)
  await selectRun(page, /Update dependencies/)
  await expect(title(page)).toHaveText('Update dependencies')

  // Closing ends the process. Otherwise the loop would keep a processor core busy.
  await slot(page, 'Raw').first().getByRole('button', { name: 'Close Raw' }).click()
  await expect(slot(page, 'Raw')).toHaveCount(1)
  // The browser ends it a moment later, and on a busy computer that moment is long.
  await expect
    .poll(async () => {
      const before = await busy(browser)
      await page.waitForTimeout(1_000)
      return (await busy(browser)) - before
    })
    .toBeLessThan(50)
})

test('a stuck tool can be reloaded', async ({ page }) => {
  await openRuns(page)
  start(await openRaw(page), loop)
  await slot(page, 'Raw').getByRole('button', { name: 'Reload' }).click()
  await expect(tool(page, 'Raw').getByText('Raw tool')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('a tool that was only slow recovers by itself', async ({ page }) => {
  await openRuns(page)
  start(await openRaw(page), () => {
    const end = Date.now() + 6_000
    while (Date.now() < end);
  })
  await expect(page.getByRole('alert')).toHaveText(/isn’t responding/)
  await expect(page.getByRole('alert')).toHaveCount(0)
})

for (const [where, flood] of Object.entries({
  'its channel': () => {
    for (;;) window.port.postMessage({ type: 'alive' })
  },
  'the window': () => {
    setInterval(() => {
      for (let n = 0; n < 10_000; n++) parent.postMessage('x', '*')
    })
  },
})) {
  test(`flooding ${where} with messages stops the tool`, async ({ page }) => {
    await openRuns(page)
    start(await openRaw(page), flood)
    await expect(slot(page, 'Raw').getByRole('alert')).toContainText('Flab stopped this tool')
    await expect(page.locator('iframe[title="Raw"]')).toHaveCount(0)
    await selectRun(page, /Update dependencies/)
    await expect(title(page)).toHaveText('Update dependencies')
  })
}

test('without a host of its own, a stuck tool would freeze the other tools', async ({ page }) => {
  await openRuns(page)
  // The address of a real one, with the same host for both. The core only gives its files to a
  // host with the right key at its end.
  const src = (await openRaw(page)).url().replace(/\/\/[0-9a-f]+/, '//5ba2ed')
  const [first, second] = await page
    .evaluate(async (src) => {
      for (const name of ['first', 'second']) {
        const frame = Object.assign(document.createElement('iframe'), { name, src })
        frame.sandbox.add('allow-scripts')
        await new Promise((resolve) => {
          frame.onload = resolve
          document.body.append(frame)
        })
      }
    }, src)
    .then(() => [page.frame('first'), page.frame('second')])
  start(first as Frame, loop)
  const answer = (second as Frame).evaluate(() => 'works').catch(() => 'closed')
  const timeout = page.waitForTimeout(1_500).then(() => 'frozen')
  expect(await Promise.race([answer, timeout])).toBe('frozen')
  expect(await page.evaluate(() => 'works')).toBe('works')
})
