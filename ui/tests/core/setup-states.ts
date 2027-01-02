/** What Setup and Settings can look like, for the pictures and for the test of what is cut off. */
import { mkdirSync, rmSync, symlinkSync } from 'node:fs'
import { delimiter, join } from 'node:path'
import type { Page } from '@playwright/test'
import { Bench, type Turns } from './bench.ts'
import { addTickets, connect, setTickets, ticket } from './tickets.ts'

export interface State {
  name: string
  bench: () => Promise<Bench>
  path: string
  act?: (page: Page, bench: Bench) => Promise<void>
}

const someone = {
  GIT_AUTHOR_NAME: 'Someone',
  GIT_AUTHOR_EMAIL: 'someone@example.com',
  GIT_COMMITTER_NAME: 'Someone',
  GIT_COMMITTER_EMAIL: 'someone@example.com',
}

/** Only these programs, and no `gh`, however much this computer has. */
function onlyThese(bench: Bench) {
  mkdirSync(bench.path('programs'), { recursive: true })
  for (const name of ['git', 'sh', 'bash', 'grep', 'cat', 'echo']) {
    const found = (process.env.PATH ?? '')
      .split(delimiter)
      .map((folder) => join(folder, name))
      .find((path) => bench.exists(path))
    if (found) symlinkSync(found, bench.path(`programs/${name}`))
  }
  bench.variables = { ...bench.variables, PATH: bench.path('programs'), DISPLAY: ':none' }
}

/** Somebody with a folder of their own and nothing set up. */
export async function nothing() {
  const bench = await Bench.create({ products: [] })
  bench.standIn()
  bench.write('cart/justfile', 'test:\n  true\nlint:\n  true\n')
  bench.git('cart', 'init', '--quiet', '--initial-branch=main')
  bench.commit('cart')
  onlyThese(bench)
  bench.variables = {
    ...bench.variables,
    GIT_CONFIG_GLOBAL: bench.path('home/gitconfig'),
    ...Object.fromEntries(Object.keys(someone).map((name) => [name, undefined])),
  }
  await bench.serve()
  return bench
}

/** Git and the repository are there, and an engine and a product aren’t. */
export async function half() {
  const bench = await Bench.create({ products: [] })
  bench.standIn()
  bench.write('cart/justfile', 'test:\n  true\nlint:\n  true\n')
  bench.git('cart', 'init', '--quiet', '--initial-branch=main')
  bench.commit('cart')
  bench.write('flab/README.md', 'Flab\n')
  bench.git('flab', 'init', '--quiet', '--initial-branch=main')
  bench.commit('flab')
  bench.settings({ flab_repository: bench.path('flab'), repositories: {} })
  onlyThese(bench)
  await bench.serve()
  return bench
}

/** Many models, in groups, as a real engine has them. */
const choices = ['Anthropic', 'OpenAI', 'Local'].map((name) => ({
  group: name.toLowerCase(),
  name,
  options: ['Large', 'Middle', 'Small', 'Small, with a longer name than most'].map((size, at) => ({
    value: `${name.toLowerCase()}/${size.toLowerCase().replaceAll(/[^a-z]+/g, '-')}`,
    name: `${name} ${size}`,
    ...(at === 0 && { description: 'For long work with many steps' }),
  })),
}))

/** The engine of this name, which says these models, and the levels of effort of some of them. */
export function withModels(
  bench: Bench,
  name: string,
  turns: Turns = [],
  efforts?: Record<string, string[]>,
) {
  const current = 'openai/middle'
  bench.write(`${name}.models`, JSON.stringify({ current, choices, ...(efforts && { efforts }) }))
  return [...bench.engine(name, turns), `models=${bench.path(`${name}.models`)}`]
}

/** Everything is set up, with a `gh`, three connections and a product with a long name. */
export async function all() {
  const long = 'a-shop-with-a-rather-long-name-for-receipts'
  const bench = await Bench.create({ products: ['shop', long] })
  bench.standIn()
  addTickets(bench)
  setTickets(bench, [ticket(1), ticket(2), ticket(3)])
  bench.variables = { ...bench.variables, DISPLAY: ':none' }
  bench.write(
    'home/data/flab/connections/mine.yaml',
    'uses: github\ntitle: Reviews that wait for me\nsettings:\n  give: pull requests\n  filter: is:open review-requested:@me\n',
  )
  connect(
    bench,
    'forge',
    'Our forge, with a long title that somebody wrote',
    { from: 'acme/shop' },
    'forgejo',
  )
  bench.commit('flab')
  bench.changeSettings({
    engines: {
      builder: bench.engine('builder', []),
      reviewer: bench.engine('reviewer', []),
      opencode: withModels(bench, 'opencode'),
      broken: ['sh', '-c', 'echo this one is broken >&2; exit 1'],
    },
    tool_maker: undefined,
  })
  await bench.serve()
  return bench
}

/** As `all`, and the engine has answered, which the first state sees to. */
export async function ready() {
  return all()
}

async function answered(page: Page) {
  const check = page.getByRole('button', { name: 'Check your engines' })
  const run = page.getByRole('heading', { name: 'Try it with a small task' })
  await check.or(run).first().waitFor()
  if (await check.isVisible()) await check.click()
  await run.waitFor()
}

/** Without an engine on this computer. */
export async function noEngine() {
  const bench = await half()
  rmSync(bench.path('programs/opencode'), { force: true })
  return bench
}

/** As `half`, with a connection to GitHub and without `gh`. */
export async function withoutGh() {
  const bench = await half()
  bench.write(
    'home/data/flab/connections/mine.yaml',
    'uses: github\ntitle: My bugs\nsettings:\n  filter: is:open\n',
  )
  return bench
}

/** All that the pages can show. The names of the pictures are those of the states. */
export const states: State[] = [
  { name: 'setup-nothing', bench: nothing, path: 'setup' },
  {
    name: 'setup-plan',
    bench: nothing,
    path: 'setup',
    async act(page) {
      await page.getByLabel('Name', { exact: true }).fill('Ana')
      await page.getByLabel('Email').fill('ana@example.com')
      await page.getByRole('button', { name: 'Review' }).click()
      await page.getByRole('region', { name: 'What Flab will do' }).waitFor()
    },
  },
  { name: 'setup-no-engine', bench: noEngine, path: 'setup' },
  { name: 'setup-half', bench: half, path: 'setup' },
  {
    name: 'setup-product',
    bench: half,
    path: 'setup',
    async act(page) {
      await page.getByRole('button', { name: /^A product/ }).click()
    },
  },
  {
    name: 'setup-product-plan',
    bench: half,
    path: 'setup/product',
    async act(page, bench) {
      const form = page.getByRole('listitem', { name: 'A product' })
      const folder = form.getByRole('combobox', { name: 'Folder of the product' })
      if (!(await folder.isVisible())) await form.getByRole('button').first().click()
      await folder.fill(bench.path('cart'))
      await form.getByRole('button', { name: 'Next' }).click()
      await form.getByRole('button', { name: 'Review' }).click()
      await page.getByRole('region', { name: 'What Flab will do' }).waitFor()
    },
  },
  { name: 'setup-all', bench: all, path: 'setup/first-run' },
  { name: 'setup-ready', bench: ready, path: 'setup', act: answered },
  {
    name: 'setup-ready-model',
    bench: ready,
    path: 'setup',
    async act(page) {
      await answered(page)
      await page.getByRole('combobox', { name: 'Model' }).click()
    },
  },
  { name: 'settings', bench: all, path: 'settings' },
  { name: 'settings-products', bench: all, path: 'settings/products' },
  { name: 'settings-product', bench: all, path: 'settings/products/shop' },
  { name: 'settings-product-new', bench: all, path: 'settings/products/new' },
  { name: 'settings-engines', bench: all, path: 'settings/engines' },
  { name: 'settings-engine-missing', bench: half, path: 'settings/engines/engine-opencode' },
  {
    name: 'settings-engine-broken',
    bench: all,
    path: 'settings/engines/engine-broken',
    async act(page) {
      await page.getByRole('button', { name: 'Check that broken answers' }).click()
      await page.getByText('Didn’t answer').waitFor()
    },
  },
  {
    name: 'settings-engine-model',
    bench: all,
    path: 'settings/engines/engine-opencode',
    async act(page) {
      const row = page.getByRole('listitem', { name: 'OpenCode' })
      await row.getByRole('button', { name: /^Ask/ }).click()
      await row.getByText('12 models').waitFor()
      await row.getByRole('combobox', { name: 'Usual model' }).click()
    },
  },
  {
    name: 'settings-engine-model-own',
    bench: all,
    path: 'settings/engines/engine-builder',
    async act(page) {
      await page.getByRole('combobox', { name: 'Usual model' }).fill('some/other')
    },
  },
  { name: 'settings-day', bench: all, path: 'settings/day' },
  {
    name: 'settings-day-wrong',
    bench: all,
    path: 'settings/day',
    async act(page) {
      await page.getByRole('textbox', { name: 'Daily file' }).fill('notes/{week}.md')
      await page.getByRole('textbox', { name: 'Daily file' }).press('Enter')
      await page.getByText('nothing else in braces').waitFor()
    },
  },
  { name: 'settings-repository', bench: all, path: 'settings/repository' },
  { name: 'settings-git', bench: all, path: 'settings/repository/git' },
  { name: 'connections-none', bench: half, path: 'settings/connections' },
  { name: 'connections', bench: all, path: 'settings/connections' },
  { name: 'connection-github', bench: all, path: 'settings/connections/new/github' },
  {
    name: 'connection-github-own',
    bench: all,
    path: 'settings/connections/new/github',
    async act(page) {
      await page.getByLabel('Something else…').check()
      await page.getByText('More options').click()
    },
  },
  {
    name: 'connection-github-wrong',
    bench: all,
    path: 'settings/connections/new/github/bugs',
    async act(page) {
      await page.getByLabel('Something else…').check()
      await page.getByLabel('Search, as on GitHub').fill('')
      await page.getByRole('button', { name: 'Add', exact: true }).click()
    },
  },
  {
    name: 'connection-allow',
    bench: all,
    path: 'settings/connections',
    async act(page) {
      const row = page.getByRole('listitem', { name: 'Reviews that wait for me' })
      if ((await row.getByRole('button', { name: /^Allow/ }).count()) === 0)
        await row.locator('.line').click()
      await row.getByRole('button', { name: /^Allow/ }).click()
      await page.getByRole('dialog').waitFor()
    },
  },
  { name: 'connection-github-no-gh', bench: withoutGh, path: 'settings/connections/new/github' },
  { name: 'connection-forgejo', bench: all, path: 'settings/connections/new/forgejo' },
  { name: 'connection-forkline', bench: all, path: 'settings/connections/new/forkline' },
  { name: 'connection-change', bench: all, path: 'settings/connections/work' },
  { name: 'connection-set-up', bench: all, path: 'settings/connections/forge/set-up' },
  { name: 'connection-share', bench: all, path: 'settings/connections/mine/share' },
  { name: 'connections-no-gh', bench: withoutGh, path: 'settings/connections' },
]
