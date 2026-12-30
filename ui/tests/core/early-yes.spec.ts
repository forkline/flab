/**
 * A tool can have a question of Flab's open right where somebody clicks on and on. None of those
 * presses is a yes. See `docs/decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared`.
 */
import type { Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { approve } from './bench.ts'
import { goTo } from './forms.ts'
import { restingBox } from './previewing.ts'

const workspace = `title: One
layout:
  columns:
    - panels:
        - { id: fast, tool: local/fast, title: Fast }
`

/** Everything of it is one button, and each press asks for the same. */
const asking = (rest: string, ask: string) => ({
  'extension.yaml': `kind: tool\ntitle: Fast\nwide: true\nreads: [flab/run]\n${rest}`,
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const button = document.body.appendChild(document.createElement('button'))
button.textContent = 'Faster'
button.style.cssText = 'position: fixed; inset: 0; width: 100%'
const said = document.body.appendChild(document.createElement('p'))
let run
const say = ({ result, reason = '' }) => { said.textContent += result + ' ' + reason + '; ' }
button.onclick = async () => { ${ask} }
flab.watch(async (_, view) => {
  run = (await view.list('flab/run'))[0]
  if (run) button.dataset.ready = 'true'
})
`,
})

const questions = {
  'a command': {
    files: asking(
      `kinds: { acme/thing: { title: Thing } }
writes: [acme/thing]
requests: [acme/thing.mark]
actions: { acme/thing.mark: { title: Mark, run: mark } }
commands: { mark: "touch {id}" }
`,
      `const { ref } = await flab.create('acme/thing', {})
say(await flab.request('acme/thing.mark', ref))`,
    ),
    yes: 'Allow',
    no: 'Don’t allow',
  },
  'the end of a run': {
    files: asking(
      'requests: [flab/run.cancel]\n',
      `say(await flab.request('flab/run.cancel', run.ref))`,
    ),
    yes: 'Cancel the run',
    no: 'Keep it',
  },
  'an address': {
    files: asking('', `say({ result: String(await flab.open('https://example.com/')) })`),
    yes: 'Open them',
    no: 'Don’t open them',
  },
}

const dialog = (page: Page) => page.locator('dialog[open]')

async function begin(page: Page, bench: Bench, files: Record<string, string>) {
  for (const [name, text] of Object.entries(files)) bench.write(`flab/tools/fast/${name}`, text)
  bench.write('flab/workspaces/one.yaml', workspace)
  bench.commit('flab')
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'one')
  // A file that opens a tool with commands says so first.
  if (files['extension.yaml']?.includes('commands:'))
    await page.getByRole('main').getByRole('button', { name: 'Open it' }).click()
  const button = tool(page, 'Fast').getByRole('button', { name: 'Faster' })
  await expect(button).toHaveAttribute('data-ready', 'true')
  return { run, button }
}

for (const [name, { files, yes, no }] of Object.entries(questions))
  test(`none of many fast presses says yes to ${name}`, async ({ page, create }) => {
    const bench = await create({ reviewer: approve(1) })
    const { run, button } = await begin(page, bench, files)
    let opened = 0
    page.context().on('page', () => opened++)

    // Where the yes will be, which a tool can know too.
    await button.click()
    const place = await restingBox(dialog(page).getByRole('button', { name: yes, exact: true }))
    const [x, y] = [place.x + place.width / 2, place.y + place.height / 2]
    await dialog(page).getByRole('button', { name: no, exact: true }).click()
    await expect(dialog(page)).toHaveCount(0)
    // A tool can have something open twice in three seconds.
    await page.waitForTimeout(3_100)

    const press = async () => {
      await page.mouse.down()
      await page.mouse.up()
    }
    await page.mouse.move(x, y)
    // The second press of a double click, as soon as the question is there.
    await press()
    await expect(dialog(page)).toBeVisible()
    await press()
    // And on and on, for longer than any button waits.
    for (let time = 0; time < 12; time++) {
      await page.waitForTimeout(120)
      await press()
    }
    await page.waitForTimeout(500)
    expect(opened).toBe(0)
    expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })
    await expect(tool(page, 'Fast').locator('p')).not.toContainText('done')
    await expect(dialog(page).getByRole('button', { name: yes, exact: true })).toBeVisible()

    // Who has seen it can say yes.
    const now = dialog(page).getByRole('button', { name: yes, exact: true })
    await expect(now).not.toHaveAttribute('aria-disabled', 'true')
    await press()
    await expect(dialog(page)).toHaveCount(0)
    if (name === 'an address') await expect.poll(() => opened).toBe(1)
    else await expect(tool(page, 'Fast').locator('p')).toContainText('done')
  })

test('a key that somebody holds in a tool says no at most', async ({ page, create }) => {
  const bench = await create({ reviewer: approve(1) })
  const { run, button } = await begin(page, bench, questions['the end of a run'].files)
  for (const key of ['Enter', 'Space']) {
    await button.focus()
    for (let time = 0; time < 40; time++) {
      await page.keyboard.down(key)
      await page.waitForTimeout(40)
    }
    await page.keyboard.up(key)
    // One can still be on its way.
    await expect(async () => {
      await page.keyboard.press('Escape')
      await expect(dialog(page)).toHaveCount(0, { timeout: 500 })
    }).toPass()
    await page.waitForTimeout(3_100)
  }
  expect(await bench.flab('show', run)).toMatchObject({ state: 'waiting' })
  await expect(tool(page, 'Fast').locator('p')).not.toContainText('done')
})

test('“No” counts at once', async ({ page, create }) => {
  const bench = await create({ reviewer: approve(1) })
  const { button } = await begin(page, bench, questions['a command'].files)
  await button.click()
  await expect(dialog(page)).toBeVisible()
  // The keyboard is on it.
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  await expect(tool(page, 'Fast').locator('p')).toContainText('declined')
})
