/**
 * How long the list beside the conversation takes on the page, with 1,000 conversations: until it is
 * there, until another one is shown, and until a new one that asks is in it. See experiment 156. Run
 * it with `node`, after `pnpm build:tests`. For a release build, set `FLAB_TARGET` as for
 * `measure-list.ts`.
 */
import { cpSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { Bench } from './bench.ts'
import { asks, openTalk, rowOf, talk } from './talking.ts'

const conversations = Number(process.env.CONVERSATIONS ?? 1_000)
const rounds = 9
const bench = await Bench.create()
if (!readFileSync(join(bench.data, 'settings.json'), 'utf8').includes('fake-engine'))
  throw new Error('the settings don’t name the fake engine')
const said = async () => (await bench.flab('conversations')).conversations
const ready = async (id: string, state: string) => {
  const one = async () =>
    (await said()).find((one: { ref: { id: string } }) => one.ref.id === id)?.state
  await expect.poll(one, { timeout: 20_000 }).toBe(state)
}
const ids: string[] = []
for (const title of ['One of two', 'Two of two']) {
  const turn = [{ say: 'Each line is rounded. '.repeat(40) }]
  bench.changeSettings({ engines: { opencode: bench.engine(`talk-${ids.length}`, [turn]) } })
  const id = await bench.talk(title)
  await ready(id, 'ready')
  ids.push(id)
}
const all = join(bench.data, 'conversations')
for (let at = ids.length; at < conversations; at++)
  cpSync(join(all, ids[0] as string), join(all, `a${String(at).padStart(7, '0')}`), {
    recursive: true,
  })

const median = (times: number[]) => times.toSorted((a, b) => a - b)[times.length >> 1] as number
const ms = (times: number[]) =>
  `median ${median(times).toFixed(0)} ms, ${Math.min(...times).toFixed(0)} to ${Math.max(...times).toFixed(0)} ms`

const server = await bench.serve('0', [])
const browser = await chromium.launch({ channel: 'chromium' })
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  await openTalk(page, bench)
  const row = rowOf(page, /^Two of two/)
  await expect(row).toBeVisible({ timeout: 60_000 })

  const there: number[] = []
  for (let round = 0; round < rounds; round++) {
    await page.reload()
    await row.waitFor()
    there.push(await page.evaluate(() => performance.now()))
  }
  console.log(`${conversations} conversations`)
  console.log('from a reload until the list is there:', ms(there))
  console.log('rows on the page:', await slot(page, 'Conversations').locator('li').count())

  // From the press until the row is marked, and until its words are in the tool.
  await rowOf(page, /^Two of two/)
    .first()
    .click()
  await talk(page).getByText('Two of two', { exact: true }).first().waitFor()
  await page.waitForTimeout(600)
  const shown: number[] = []
  const marked: number[] = []
  for (let round = 0; round < rounds * 2; round++) {
    const title = round % 2 ? 'Two of two' : 'One of two'
    const one = rowOf(page, new RegExp(`^${title}`)).first()
    await one.scrollIntoViewIfNeeded()
    // Both ends are taken where they happen, as asking from here takes up to 100 ms by itself.
    const frame = await talk(page).locator('body').elementHandle()
    const words = frame?.evaluate(async (body, title) => {
      while (!body.textContent?.includes(title))
        await new Promise((next) => requestAnimationFrame(next))
      return Date.now()
    }, title)
    const [pressed, took] = await one.evaluate(async (row: HTMLElement) => {
      const [at, start] = [Date.now(), performance.now()]
      row.click()
      while (row.getAttribute('aria-current') !== 'true')
        await new Promise((next) => requestAnimationFrame(next))
      return [at, performance.now() - start] as const
    })
    marked.push(took)
    shown.push(((await words) ?? Number.NaN) - pressed)
    await page.waitForTimeout(600)
  }
  console.log('from the press until its row is marked:', ms(marked))
  console.log('from the press until its words are there:', ms(shown))

  // From when the record says so until the row does.
  await command(page, 'New conversation')
  const late: number[] = []
  for (let round = 0; round < 5; round++) {
    // Each with its own, as an engine goes through its turns once, whoever asks.
    bench.changeSettings({
      engines: { opencode: bench.engine(`asking-${round}`, [[asks('make'), 'answered']]) },
    })
    const id = await bench.talk(`It asks ${round}`)
    ids.push(id)
    await rowOf(page, new RegExp(`^It asks ${round}`))
      .and(page.locator('[data-mark=asks] button'))
      .waitFor({ timeout: 60_000 })
    const now = Date.now()
    const { since } = (await said()).find((one: { ref: { id: string } }) => one.ref.id === id)
    late.push(now - Date.parse(since))
  }
  console.log('from the question until the list has it:', ms(late))
} finally {
  await browser.close()
  // Only the real ones have an engine. Not `close`, which would ask about each of the 1,000.
  for (const id of ids) {
    const one = async () => await bench.flab('show', id)
    if ((await one()).state === 'asking') await bench.flab('stop', id)
    await expect.poll(async () => (await one()).runner, { timeout: 60_000 }).toBeFalsy()
  }
  await server.stop()
  rmSync(bench.folder, { recursive: true, force: true })
}
