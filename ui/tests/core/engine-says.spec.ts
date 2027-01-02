/** What the popup in the field says of each engine: why it can't be used, and what it can't do. */
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { resize, slot } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  chooseAbout,
  chooseEngine,
  letItAsk,
  menu,
  modeButton,
  more,
  openChoice,
  openTalk,
  openWhere,
  press,
  silent,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'
import { parts } from './today.ts'

const scripted = (name: string) =>
  join(process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'), 'debug', name)

/** An installed Claude Code, in which nobody is signed in unless it is said. */
function claude(bench: Bench, script: object = { turns: [], signed_out: true }) {
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify(script))
}

const engineOf = (page: Page, name: string) => menu(page).getByRole('radio', { name })
const denied = (page: Page, title: string) =>
  menu(page).getByRole('button', { name: `What ${title} can’t do` })

// The page asks for the engines by itself, also in the moment when a test is through. What is passed on
// then finds no Flab any more.
test.afterEach(async ({ page }) => await page.unrouteAll({ behavior: 'ignoreErrors' }))

test('an engine that can’t be used says so as soon as the list is open, and why on a press', async ({
  page,
  create,
}) => {
  const bench = await create()
  claude(bench)
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode'), other: ['no-such-engine', 'acp'] },
    tool_maker: undefined,
  })
  await bench.serve()
  await openTalk(page, bench)
  await openChoice(page)
  await expect(engineOf(page, 'other')).toBeDisabled()
  await expect(engineOf(page, 'other')).toHaveAccessibleDescription(
    'Flab can’t find its program no-such-engine on this computer.',
  )
  await expect(engineOf(page, 'Claude Code')).toHaveAccessibleDescription(
    'Nobody is signed in. Run claude in a terminal, and sign in there.',
  )
  await expect(engineOf(page, 'OpenCode')).toBeEnabled()
  await expect(engineOf(page, 'OpenCode')).toHaveAccessibleDescription('')
  // One line for each, with only what is wrong, and the rest is one press away.
  for (const [what, why] of [
    ['Not installed', 'Flab can’t find its program'],
    ['Not signed in', 'Nobody is signed in.'],
  ] as const) {
    const more = menu(page).getByRole('button', { name: `${what}: ` })
    await expect(more).toHaveText(what)
    const wide = () =>
      menu(page)
        .getByText(why)
        .evaluate((it) => it.getBoundingClientRect().width)
    expect(await wide()).toBeLessThan(2)
    await more.click()
    await expect.poll(wide).toBeGreaterThan(100)
  }

  // Somebody can sign in later, so it can be chosen, as before.
  await engineOf(page, 'Claude Code').check()
  await page.keyboard.press('Escape')
  await expect(strip(page).getByText('Claude Code isn’t signed in.')).toBeVisible()
  // And once they did, the list says so the next time.
  claude(bench, { turns: [] })
  await openChoice(page)
  await expect(menu(page).getByText('Nobody is signed in.')).toHaveCount(0)
  await expect(strip(page).getByText('Claude Code isn’t signed in.')).toHaveCount(0)
})

test('one press more says what an engine can’t do, also with the keyboard and later', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  claude(bench, { turns: [[{ say: 'Done.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await openChoice(page)
  const why = menu(page).getByText('Delete its own copy of a conversation')
  await expect(denied(page, 'Claude Code')).toHaveAttribute('aria-expanded', 'false')
  await expect(why).toHaveCount(0)
  await denied(page, 'Claude Code').focus()
  await page.keyboard.press('Enter')
  await expect(denied(page, 'Claude Code')).toHaveAttribute('aria-expanded', 'true')
  await expect(why).toHaveText(
    "Delete its own copy of a conversation: this engine doesn't offer to delete a session",
  )
  // It chose nothing.
  await expect(engineOf(page, 'OpenCode')).toBeChecked()
  await page.keyboard.press('Enter')
  await expect(why).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)

  await chooseEngine(page, 'Claude Code')
  await write(page, 'Hello')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('Done.')
  await openChoice(page)
  await expect(menu(page).getByRole('radio')).toHaveCount(0)
  await denied(page, 'Claude Code').click()
  await expect(why).toBeVisible()
})

/**
 * Flab's core with a harness that this page has never heard of, as the engine `third`. Somebody is
 * signed in with it once the page has the mark `data-signed-in`.
 */
async function third(page: Page, bench: Bench, turns: Turns) {
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode'), third: withModels(bench, 'third', turns) },
    tool_maker: undefined,
  })
  const change = (address: RegExp, by: (answer: Record<string, unknown>) => void) =>
    page.route(address, async (route) => {
      const response = await route.fetch()
      const json = await response.json()
      by(json)
      await route.fulfill({ response, json })
    })
  await change(/\/api\/engines$/, (all) => {
    const about = all.about as Record<string, object>
    about.third = {
      ...about.third,
      kind: 'third',
      title: 'Third Engine',
      looks_in_repository: true,
      harness: {
        id: 'third',
        name: 'Third Engine',
        operations: {
          continue_session: { state: 'can' },
          delete_session: { state: 'unknown', reason: 'nobody asked it' },
          say_if_working: { state: 'cannot', reason: 'it \u202enever says it' },
          choose_model: { state: 'cannot', reason: 'it says so itself' },
          choose_mode: { state: 'only on Sundays', reason: 'a newer word' },
          fold_the_laundry: { state: 'cannot', reason: 'an operation of later' },
        },
      },
    }
  })
  await page.route(/\/api\/engines\/third$/, async (route) => {
    const signedIn = await page.evaluate(() => 'signedIn' in document.documentElement.dataset)
    await route.fulfill({
      json: {
        name: 'Third Engine',
        sign_in_with: 'third login',
        version: '3.0.0',
        tried: { state: 'tried', versions: ['3.0.0'] },
        signed_in: signedIn,
      },
    })
  })
  await change(/\/(flab-)?place(\?|$)/, (where) => {
    const start = { file: 'third.toml', kind: 'server', name: 'docs', runs: 'serve-docs' }
    where.starts = [
      { kind: 'third', name: 'Third Engine', starts: [start] },
      // No engine here is one of these.
      { kind: 'fourth', name: 'Fourth', starts: [{ ...start, name: 'other' }] },
    ]
  })
  await change(/\/api\/ready$/, (now) => {
    for (const one of now.engines as Record<string, unknown>[])
      if (one.name === 'third')
        Object.assign(one, { title: 'Third Engine', asks_link: 'https://example.com/asks' })
  })
}

test('a harness that the page has never heard of has all of it', async ({ page, create }) => {
  const bench = await create()
  await third(page, bench, [[{ say: 'Hello.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await openChoice(page)
  await expect(engineOf(page, 'Third Engine')).toHaveAccessibleDescription(
    'Nobody is signed in. Run third login in a terminal, and sign in there.',
  )
  await denied(page, 'Third Engine').click()
  // What it can, what nobody knows, and what this page has no words for aren't among them.
  await expect(menu(page).getByRole('listitem')).toHaveText([
    'Say whether it still works: it ⟨202E⟩never says it',
    'Let you choose the model: it says so itself',
  ])
  await page.keyboard.press('Escape')

  await chooseEngine(page, 'Third Engine')
  const notice = strip(page).getByText('Third Engine isn’t signed in.')
  await expect(notice).toBeVisible()
  await expect(strip(page)).toContainText('Run third login in a terminal')
  // With the press, because the page also asks by itself when it learns more of the engines.
  await page.evaluate(() => {
    const signIn = () => {
      document.documentElement.dataset.signedIn = ''
    }
    document.addEventListener('click', signIn, { capture: true, once: true })
  })
  await press(page, 'Check again').click()
  await expect(notice).toHaveCount(0)

  const where = await openWhere(page)
  const said = where.getByRole('status').filter({ hasText: 'these of the repository' })
  await expect(said).toContainText('Third Engine starts or uses these')
  await expect(said.getByRole('listitem')).toHaveText(['MCP server docs: serve-docs (third.toml)'])
  await page.keyboard.press('Escape')

  // What it says of itself decides nothing: a model can be chosen.
  await openChoice(page)
  await menu(page).getByRole('button', { name: 'Ask Third Engine for its models' }).click()
  await menu(page)
    .getByRole('option', { name: /^Local Large/ })
    .click()
  await expect(choice(page)).toHaveText('Engine and model: Third Engine · Local Large')
  // A new conversation has full access also with it. In its own mode, Flab knows no words for it.
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await letItAsk(page)
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await write(page, 'Good morning')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('Hello.')
  await expect(choice(page)).toHaveText('Engine and model: Third Engine · Local Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
})

test('a harness that the page has never heard of is named where a run is started, and in Settings', async ({
  page,
  create,
}) => {
  const bench = await create()
  await third(page, bench, [])
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Product', { exact: true }).selectOption('shop')
  const said = dialog.getByRole('status').filter({ hasText: 'without asking you' })
  await expect(said).toHaveCount(1)
  await expect(said).toContainText('A worker that is Third Engine starts or uses these')
  await page.keyboard.press('Escape')

  await page.evaluate(() => {
    location.hash = 'settings/engines/engine-third'
  })
  await page
    .getByRole('listitem', { name: 'Third Engine' })
    .getByText('Details', { exact: true })
    .click()
  await expect(page.getByRole('link', { name: 'Change what it asks first' })).toHaveAttribute(
    'href',
    'https://example.com/asks',
  )
  await expect(page.getByRole('button', { name: 'Check that Third Engine answers' })).toBeVisible()
})

test('it is named in “Next step”, at the end of the day and in your Flab repository', async ({
  page,
  create,
}) => {
  const bench = await create()
  await third(page, bench, [[{ say: 'Hello.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await chooseAbout(page, /^Your Flab repository/)
  await chooseEngine(page, 'Third Engine')
  const where = await openWhere(page)
  await expect(where.getByRole('status').filter({ hasText: 'without asking you' })).toContainText(
    'Third Engine starts or uses these',
  )
  await page.keyboard.press('Escape')

  await chooseAbout(page, /^shop/)
  await write(page, 'Good morning')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('Hello.')
  await more(page, 'Next step…')
  const next = page.getByRole('dialog', { name: 'Next step' })
  await next.getByRole('radio', { name: 'A run of a factory' }).check()
  const said = next.getByRole('status').filter({ hasText: 'without asking you' })
  await expect(said).toHaveCount(1)
  await expect(said).toContainText('A worker that is Third Engine starts or uses these')
  await page.keyboard.press('Escape')
  await expect(next).toHaveCount(0)

  await page.goto(new URL('/#today', page.url()).href)
  await slot(page, parts.end).getByRole('button', { name: 'Use my own' }).click()
  const day = page.getByRole('dialog', { name: 'Your end of the day' })
  const starts = day.getByRole('status').filter({ hasText: 'without asking you' })
  await day.getByLabel('About').selectOption('shop')
  await day.getByLabel('Engine').selectOption('opencode')
  await expect(starts).toHaveCount(0)
  await day.getByLabel('Engine').selectOption('third')
  await expect(starts).toContainText('Third Engine starts or uses these')
})

test('all that is said of the engines can be got to in a low window', async ({ page, create }) => {
  const bench = await create()
  await third(page, bench, [])
  claude(bench)
  await bench.serve()
  await openTalk(page, bench)
  for (const [width, height] of [
    [1024, 768],
    [390, 844],
    [390, 420],
    [1360, 500],
  ] as const) {
    await resize(page, { width, height })
    await openChoice(page)
    for (const title of ['Claude Code', 'Third Engine']) await denied(page, title).click()
    for (const part of [
      engineOf(page, 'OpenCode'),
      ...(await menu(page).getByRole('listitem').all()),
      menu(page).getByRole('combobox', { name: 'Model' }),
      menu(page).getByRole('button', { name: /for its models$/ }),
    ]) {
      // To the middle: at an edge, half a pixel of a line can stay behind it, which nobody sees.
      await part.evaluate((one) => one.scrollIntoView({ block: 'center' }))
      await expect(part).toBeInViewport({ ratio: 1 })
    }
    // Nothing is wider than the list.
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    await page.keyboard.press('Escape')
  }
})
