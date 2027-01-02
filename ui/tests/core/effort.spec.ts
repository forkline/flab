/** How much effort a model takes, chosen in the list of the models. */
import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  chooseEngine,
  menu,
  modeButton,
  openChoice,
  openTalk,
  status,
  strip,
  talk,
  write,
} from './talking.ts'

const levels = {
  'openai/middle': ['low', 'medium', 'high', 'xhigh'],
  'anthropic/large': ['medium', 'high'],
}

const efforts = (page: Page) => menu(page).getByRole('group', { name: 'Effort' })

async function takeEffort(page: Page, name: string) {
  await openChoice(page)
  await efforts(page)
    .getByRole('button', { name: new RegExp(`^${name}`) })
    .click()
  await expect(menu(page)).toHaveCount(0)
}

const only = async (bench: Bench) => {
  const [first] = (await bench.flab('conversations')).conversations
  return bench.flab('show', first.ref.id)
}

/** A page with an engine that said its models, and no conversation yet. */
async function begin(page: Page, bench: Bench, turns: Turns) {
  const opencode = withModels(bench, 'opencode', turns, levels)
  bench.changeSettings({ engines: { opencode }, tool_maker: undefined })
  await bench.serve()
  await openTalk(page, bench)
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /^Ask .* for its models$/ })
    .click()
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
}

test('the effort stands in the list of the model, and in the field if it isn’t the usual one', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begin(page, bench, [[{ say: 'One.' }], [{ say: 'Two.' }, Bench.until('go')]])
  await expect(efforts(page).getByRole('button')).toHaveText([
    'Low',
    'Medium, its usual',
    'High',
    'Extra high',
  ])
  await expect(efforts(page).getByRole('button', { pressed: true })).toHaveText('Medium, its usual')
  await page.keyboard.press('Escape')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle')

  await takeEffort(page, 'Extra high')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle · Extra high')
  await write(page, 'First')
  await expect(talk(page).getByText('One.')).toBeVisible()
  expect((await only(bench)).effort).toBe('xhigh')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle · Extra high')

  // It counts from the next message, also while a turn works.
  await write(page, 'Second')
  await expect(status(page)).toHaveText('It works.')
  await takeEffort(page, 'Low')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle · Low')
  await expect(
    strip(page)
      .getByRole('status')
      .filter({ hasText: /^From / }),
  ).toHaveText(
    'From your next message on: OpenAI Middle, Low. This turn goes on with OpenAI Middle, Extra high.',
  )
  const now = await only(bench)
  expect([now.effort, now.chosen_effort]).toEqual(['xhigh', 'low'])
  bench.let('go')
  await expect(status(page)).not.toHaveText('It works.')
})

test('another model takes the same effort if it has it, and else its own', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begin(page, bench, [[{ say: 'One.' }], [{ say: 'Two.' }], [{ say: 'Three.' }]])
  // Nobody knows the levels of this one before the engine used it, so the list offers none.
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await openChoice(page)
  await expect(efforts(page)).toHaveCount(0)
  await page.keyboard.press('Escape')
  await write(page, 'First')
  await expect(talk(page).getByText('One.')).toBeVisible()
  await openChoice(page)
  await expect(efforts(page).getByRole('button')).toHaveText([/^Medium/, /^High/])
  await menu(page)
    .getByRole('option', { name: /OpenCode’s own|^OpenAI Middle/ })
    .first()
    .click()
  await write(page, 'Second')
  await expect(talk(page).getByText('Two.')).toBeVisible()
  await takeEffort(page, 'High')
  await openChoice(page)
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Anthropic Large')
  await write(page, 'Third')
  await expect(talk(page).getByText('Three.')).toBeVisible()
  const now = await only(bench)
  expect([now.model, now.effort]).toEqual(['anthropic/large', 'high'])
})

test('a new conversation begins with the engine, the model and the effort of the last one', async ({
  page,
  create,
}) => {
  const bench = await create()
  const mine = withModels(bench, 'mine', [[{ say: 'One.' }]], levels)
  const opencode = withModels(bench, 'opencode', [], levels)
  bench.changeSettings({ engines: { opencode, mine }, tool_maker: undefined })
  await bench.serve()
  await openTalk(page, bench)
  await chooseEngine(page, 'mine')
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /^Ask .* for its models$/ })
    .click()
  await takeEffort(page, 'Extra high')
  const last = await choice(page).textContent()
  expect(last).toMatch(/mine.*Extra high/)
  const mode = await modeButton(page).textContent()
  await write(page, 'First')
  await expect(talk(page).getByText('One.')).toBeVisible()
  await openTalk(page, bench)
  await expect(choice(page)).toHaveText(last ?? '')
  await expect(modeButton(page)).toHaveText(mode ?? '')
})
