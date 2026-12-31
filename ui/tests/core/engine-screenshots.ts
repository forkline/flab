/**
 * Pictures of what is said of the engines, in Setup, Settings and the popup of the field: `pnpm --dir
 * ui build:tests`, and then `node tests/core/engine-screenshots.ts`.
 */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { Bench } from './bench.ts'
import { answers, broken, saying, waiting, withClaude } from './engines-said.ts'
import { menu, openChoice, openTalk } from './talking.ts'

const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/engines')
mkdirSync(folder, { recursive: true })
const browser = await chromium.launch({ channel: 'chromium' })

async function open(bench: Bench, page: Page, address: string) {
  await bench.openToday(page)
  await page.evaluate((address) => {
    location.hash = address
  }, address)
  await page.waitForTimeout(400)
}

for (const theme of ['paper', 'night']) {
  for (const width of [320, 390, 1280]) {
    const page = await browser.newPage({ viewport: { width, height: 860 } })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const take = async (name: string) => {
      await page.waitForTimeout(250)
      await page.screenshot({ path: join(folder, `${name}-${width}-${theme}.png`) })
    }

    const setup = await Bench.create()
    setup.standIn()
    setup.changeSettings({
      engines: {
        opencode: waiting(setup, 'first'),
        'another-one': waiting(setup, 'second'),
        broken: broken(setup),
      },
      tool_maker: undefined,
    })
    await setup.serve()
    await open(setup, page, 'setup')
    await take('setup-before')
    await page.getByRole('button', { name: 'Check your engines' }).click()
    await page.getByText('Didn’t answer', { exact: true }).waitFor()
    await take('setup-trying')
    setup.let('first')
    await page.getByText('is still being checked').waitFor()
    await take('setup-one-works')
    await page.getByRole('listitem', { name: 'An engine' }).locator('.line').first().click()
    await take('setup-results')
    await setup.close()

    const last = await Bench.create()
    last.standIn()
    withClaude(last)
    last.changeSettings({ engines: { opencode: waiting(last, 'first') }, tool_maker: undefined })
    await last.serve()
    await open(last, page, 'setup')
    await page.getByRole('button', { name: 'Check your engines' }).click()
    await page.getByText('answers too, new conversations').waitFor()
    await take('setup-nobody-waits')
    await last.close()

    const named = await Bench.create()
    named.standIn()
    named.changeSettings({
      engines: { opencode: named.engine('talk', []), broken: broken(named) },
      conversation: { engine: 'broken' },
      tool_maker: undefined,
    })
    await named.serve()
    await open(named, page, 'setup')
    await page.getByRole('button', { name: 'Check your engines' }).click()
    await page.getByText('answered, but new conversations').waitFor()
    await page.getByText('Didn’t answer', { exact: true }).waitFor()
    await take('setup-another-works')
    await named.close()

    const said = await Bench.create()
    said.standIn()
    await saying(page, said)
    await said.serve()
    for (const name of Object.keys(answers)) {
      await open(said, page, `settings/engines/engine-${name}`)
      await take(`settings-${name}`)
    }
    await openTalk(page, said)
    await openChoice(page)
    await take('popup')
    await menu(page).getByText('aren’t known').scrollIntoViewIfNeeded()
    await take('popup-end')
    await said.close()
    await page.close()
  }
}
await browser.close()
