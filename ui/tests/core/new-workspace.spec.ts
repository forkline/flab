/**
 * New ones: a person makes a workspace in the page alone, up to the dashboard of
 * `docs/decisions/0089-dashboards-are-configured.md`, and orders, copies, hides and removes them.
 */
import { existsSync, readFileSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'
import { command, readIt, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { addTracker, printing } from './tickets.ts'

const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString()
const ticket = (number: number, title: string, waited: number, facts: object = {}) => ({
  id: `acme/shop#${number}`,
  title,
  url: `https://forge.example/acme/shop/issues/${number}`,
  state: 'open',
  container: 'acme/shop',
  author: 'robin',
  from: 'outside',
  opened: daysAgo(waited),
  unanswered_since: daysAgo(waited),
  ...facts,
})
const lastFrom = (who: 'outside' | 'you', days: number) => ({
  answered: 'yes',
  last_from: who,
  last_at: daysAgo(days),
})
const tickets = [
  ticket(41, 'Orders are sent twice', 2, { answered: 'no' }),
  ticket(38, 'Which plan has invoices?', 12, lastFrom('outside', 1)),
  ticket(35, 'The export stops at 500 rows', 20, lastFrom('you', 3)),
  ticket(31, 'A dark theme', 90, { ...lastFrom('you', 45), labels: ['accepted'] }),
  ticket(22, 'A bot found an old library', 5, { from: 'bot' }),
  ticket(19, 'Tidy up the build', 7, { from: 'you', answered: 'no' }),
]

/**
 * The lines of the case that the form doesn't start with: a title, a field, a value, where "Add a
 * line" puts it, and how often it goes forward from there.
 */
const added: [string, string, string, number, number][] = [
  ['An agent asks', 'agents', 'asking', 4, 3],
  ['Agents at work', 'agents', 'working', 5, 3],
  ['To close', 'waiting_for', 'close', 6, 3],
  ['Accepted', 'labels', 'accepted', 7, 1],
  ['Accepted', 'work', 'open', 8, 1],
]
/** All lines of the case, in their order. */
const titles = [
  'An agent asks',
  'Agents at work',
  'To close',
  'New',
  'Answer them',
  'Accepted',
  'Accepted',
  'Waits for them',
  'Not known',
]

/** Each thing that the person does with a hand, counted for the report. */
function hands(page: Page) {
  let count = 0
  const done = async (act: Promise<unknown>) => {
    count++
    await act
  }
  return {
    count: () => count,
    press: (target: Locator) => done(target.click()),
    type: (target: Locator, text: string) => done(target.fill(text).then(() => target.blur())),
    pick: (target: Locator, value: string) => done(target.selectOption(value)),
    key: (key: string) => done(page.keyboard.press(key)),
  }
}

const main = (page: Page) => page.getByRole('main')
const dialog = (page: Page) => page.getByRole('dialog')
const form = (page: Page) => page.locator('main form')
const nav = (page: Page) => page.getByRole('navigation', { name: 'Workspaces' })
const button = (page: Page | Locator, name: string) =>
  page.getByRole('button', { name, exact: true })

async function open(page: Page, bench: Bench, asked: object[] = tickets) {
  addTracker(bench, 'mine', 'My repositories', printing(asked))
  await bench.serve(undefined, [])
  await bench.open(page)
}

/** Makes an empty one with the commands, as on any screen. */
async function make(page: Page, name: string) {
  await command(page, 'New workspace')
  await dialog(page).getByLabel('Name', { exact: true }).fill(name)
  await button(dialog(page), 'Make it').click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText(name)
}

/** A panel of a tool that there is. */
async function add(page: Page, title: string) {
  await button(main(page), 'Add a panel').click()
  await dialog(page)
    .getByRole('combobox', { name: 'Tool', exact: true })
    .selectOption({ label: title })
  await button(dialog(page), 'Add').click()
}

test('from "New workspace" to the dashboard of the case, with the page alone', async ({
  page,
  create,
}) => {
  test.slow()
  const bench = await create()
  await open(page, bench)
  page.setDefaultTimeout(15_000)
  const person = hands(page)
  const field = (label: string, at = 0) => form(page).getByLabel(label, { exact: true }).nth(at)

  await person.press(button(nav(page), 'Workspaces'))
  await person.press(button(dialog(page), 'New workspace'))
  await person.type(dialog(page).getByLabel('Name', { exact: true }), 'Requests')
  await person.press(button(dialog(page), 'Make it'))

  // It is empty, arranging, and says what to do with one button.
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Requests')
  await expect(button(main(page), 'Done')).toBeVisible()
  await expect(button(main(page), 'Add a panel')).toHaveCount(1)
  await person.press(button(main(page), 'Add a panel'))
  await person.press(button(dialog(page), 'Make a panel'))

  await person.type(field('Title'), 'External requests')
  await person.pick(field('Show'), 'flab/ticket')
  await person.pick(field('Add a condition for a field'), 'state')
  await person.type(field('Where state is'), 'open')
  await person.pick(field('Add a condition for a field'), 'from')
  await person.type(field('Where from is'), 'outside, bot')
  await person.pick(field('Sort by'), 'unanswered_since')
  await person.type(field('Let others follow a kind'), 'flab/ticket')
  await person.pick(field('Show it as'), 'board')
  await person.press(button(form(page), 'Write lines for the columns yourself'))
  // It begins with New, Answer them, Waits for them and Not known, which are lines of the case.
  const column = (at: number) =>
    form(page).getByRole('group', { name: `Column ${at}`, exact: true })
  await expect(field('Title of column 4')).toHaveValue('Not known')
  // The new ones go in before the last line, and then forward to their place.
  for (const [name, by, value, at, forward] of added) {
    await person.press(button(form(page), 'Add a line'))
    await person.type(field(`Title of column ${at}`), name)
    await person.pick(field(`Add a condition to column ${at}`), by)
    await person.type(column(at).getByLabel(`Where ${by} is`, { exact: true }), value)
    // The first line about your agents needs your work items: one press at it.
    if (by === 'agents' && value === 'asking') {
      await person.press(button(form(page), 'Also read my work items'))
      await expect(form(page).getByLabel('Also read my work items,')).toBeChecked()
    }
    for (let step = 0; step < forward; step++) {
      await person.press(button(form(page), `Move column ${at - step} forward`))
    }
  }
  await person.pick(field('Second line'), 'container')
  await person.pick(field('Add to the second line'), 'author')
  await person.pick(field('Add to the second line'), 'unanswered_since')
  await person.pick(field('Part 3 looks like'), 'age')

  // It says which of the two it becomes, and why.
  await expect(form(page)).toContainText('This panel goes into “Requests” itself')
  // Closing the page in the middle loses nothing, and the workspace says so.
  await page.reload()
  await expect(form(page)).toContainText('wrote here before')
  await expect(field('Title')).toHaveValue('External requests')
  await person.press(button(form(page), 'Put it into the workspace'))

  await expect(slot(page, 'External requests')).toBeVisible()
  await person.press(button(main(page), 'Done'))
  await expect(main(page)).toContainText('Only on this computer')
  await person.press(
    button(slot(page, 'External requests'), 'Look at the command of My repositories'),
  )
  await readIt(page)
  await person.press(button(dialog(page), 'Allow'))
  const board = tool(page, 'External requests')
  await expect(board.locator('h3 .flab-name').first()).toHaveText('An agent asks')
  await expect(
    board.locator('.flab-title').filter({ hasText: 'Orders are sent twice' }),
  ).toBeVisible()
  await expect(board.locator('.flab-title').filter({ hasText: 'Tidy up the build' })).toHaveCount(0)

  await person.press(button(main(page), 'Arrange'))
  await person.press(button(main(page), 'Add a panel'))
  await person.pick(
    dialog(page).getByRole('combobox', { name: 'Tool', exact: true }),
    'flab/agents',
  )
  await person.pick(dialog(page).getByRole('combobox', { name: 'Where', exact: true }), 'right')
  await person.press(button(dialog(page), 'Add'))
  await person.press(button(main(page), 'Done'))
  await expect(slot(page, 'Agents')).toBeVisible()

  await person.press(button(main(page), 'Save to the file'))
  await person.press(button(dialog(page), 'Save to the file'))
  await expect(dialog(page)).toHaveCount(0)
  console.log(`From “New workspace” to the saved dashboard: ${person.count()} presses`)

  const file = readFileSync(bench.path('flab/workspaces/requests.yaml'), 'utf8')
  expect(file).toContain('title: Requests')
  // The panel was made in the page. After the reload below, Flab may still show the tool as it built
  // it before this file, so what the file says is read here.
  expect(file).toContain('title: External requests')
  expect([...file.matchAll(/\{ title: ([^,}]+?)(?=,| \})/g)].map(([, name]) => name)).toEqual(
    titles,
  )
  expect(file).toContain('format: age')
  expect(file).toContain('sort: unanswered_since')
  expect(file).toContain('tool: flab/agents')
  expect(file).toMatch(/follow: external-requests\.ticket/)
  expect(await bench.flab('check', bench.path('flab'))).toMatchObject({
    valid: true,
    workspaces: 1,
  })
  expect(bench.git('flab', 'log', '--format=%s', '-1')).toBe('Add the workspace requests')

  // It is a file like any other now, and the same after a reload.
  await page.reload()
  await expect(main(page)).not.toContainText('Only on this computer')
  await expect(slot(page, 'External requests')).toBeVisible()
  await expect(slot(page, 'Agents')).toBeVisible()
})

test('the file calls a panel made here what the page does, also in a copy', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  await make(page, 'Mine')
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  await form(page).getByLabel('Title', { exact: true }).fill('External requests')
  await form(page).getByLabel('Show', { exact: true }).selectOption('flab/ticket')
  await button(form(page), 'Put it into the workspace').click()
  await button(main(page), 'Done').click()
  await command(page, 'New workspace')
  await dialog(page).getByLabel('Name', { exact: true }).fill('Theirs')
  await dialog(page).getByLabel('Start from').selectOption({ label: 'A copy of Mine' })
  await button(dialog(page), 'Make it').click()

  for (const name of ['Theirs', 'Mine']) {
    await command(page, `Go to ${name}`)
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(name)
    await expect(slot(page, 'External requests')).toBeVisible()
    await button(main(page), 'Save to the file').click()
    await button(dialog(page), 'Save to the file').click()
    await expect(dialog(page)).toHaveCount(0)
    const file = bench.path(`flab/workspaces/${name.toLowerCase()}.yaml`)
    expect(readFileSync(file, 'utf8')).toContain('title: External requests')
  }
})

test('a copy is yours alone, ordered, hidden, removed and brought back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  await command(page, 'New workspace')
  await dialog(page).getByLabel('Name', { exact: true }).fill('Work')
  await button(dialog(page), 'Make it').click()
  await expect(dialog(page)).toContainText('There is a workspace called “Work” already')
  await dialog(page).getByLabel('Name', { exact: true }).fill('My runs')
  await dialog(page).getByLabel('Start from').selectOption({ label: 'A copy of Runs' })
  await dialog(page).getByLabel('Flag').check()
  await button(dialog(page), 'Make it').click()
  await expect(page).toHaveURL(/#my-runs$/)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('My runs')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Run')).toBeVisible()
  // Nothing of it is in the repository.
  expect(existsSync(bench.path('flab/workspaces'))).toBe(false)

  // Moving it to the front is what Flab opens on, and survives a reload.
  await button(nav(page), 'Workspaces').click()
  for (let at = 0; at < 5; at++) await button(dialog(page), 'Move My runs up').click()
  await expect(dialog(page).getByRole('listitem').first()).toContainText('Opens first')
  await expect(dialog(page).getByRole('listitem').first()).toContainText('My runs')
  // Said when Flab has it.
  await expect(dialog(page)).toContainText('My runs is now 1 of 6.')
  await button(dialog(page), 'Close').click()
  await expect(nav(page).getByRole('list').getByRole('link').first()).toHaveText(/My runs/)
  await page.goto(new URL('/', page.url()).href)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('My runs')

  // Flab's own can be hidden, but not all of them.
  await button(nav(page), 'Workspaces').click()
  for (const one of ['Today', 'Queue', 'Work', 'Runs', 'Factories']) {
    await button(dialog(page), `Hide ${one}`).click()
    await expect(button(dialog(page), `Show ${one}`)).toBeVisible()
  }
  await button(dialog(page), 'Hide My runs').click()
  await expect(dialog(page)).toContainText('One workspace has to stay')
  await button(dialog(page), 'Show Today').click()
  await button(dialog(page), 'Close').click()
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([
    /My runs/,
    /Today/,
    /Tools/,
  ])
  // A hidden one is still in the commands.
  await command(page, 'Go to Work')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')

  // Removing what is only yours can be taken back.
  await command(page, 'Go to My runs')
  await button(nav(page), 'Workspaces').click()
  await button(dialog(page), 'Remove My runs').click()
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([/Today/, /Tools/])
  await button(dialog(page), 'Bring back My runs').click()
  await button(dialog(page), 'Close').click()
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([
    /My runs/,
    /Today/,
    /Tools/,
  ])
})

test('a panel with a command becomes a tool, and another tab and a git pull are heard', async ({
  page,
  context,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  await make(page, 'Cluster')
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  const field = (label: string) => form(page).getByLabel(label, { exact: true })
  await field('Title').fill('Pods')
  await field('Show').selectOption('+')
  await field('Name of the command').fill('pods')
  await field('Name of the command').blur()
  await field('Command').fill('echo []')
  await field('Command').blur()
  await field('Show it as').selectOption('list')
  await field('First line').fill('name')
  await field('First line').blur()
  await expect(form(page)).toContainText('it becomes a tool in tools/pods')
  await button(form(page), 'Save').click()
  await button(dialog(page), 'Save it').click()
  await expect(slot(page, 'Pods')).toBeVisible()
  await expect(page).toHaveURL(/#cluster$/)
  expect(existsSync(bench.path('flab/tools/pods/extension.yaml'))).toBe(true)

  // Another tab has it, and a panel added there shows here.
  const other = await context.newPage()
  await other.goto(new URL('/#cluster', page.url()).href)
  await expect(slot(other, 'Pods')).toBeVisible()
  await button(main(other), 'Arrange').click()
  await add(other, 'Waiting')
  await button(main(other), 'Done').click()
  await expect(slot(page, 'Waiting')).toBeVisible()
  await other.close()

  // A colleague's file of the same name comes with `git pull`: yours gets another one.
  bench.write(
    'flab/workspaces/cluster.yaml',
    'title: Theirs\nlayout:\n  columns:\n    - panels:\n        - { id: runs, tool: flab/run-list }\n',
  )
  await expect(page).toHaveURL(/#cluster-2$/)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Cluster')
  await expect(main(page)).toContainText(
    'workspaces/cluster.yaml now, so yours is called cluster-2',
  )
  await expect(slot(page, 'Pods')).toBeVisible()
  await page.goto(new URL('/#cluster', page.url()).href)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Theirs')
})

test('without a Flab repository it is still made, with a panel of its own, and by keys', async ({
  page,
  create,
}) => {
  const bench = await create({ products: [] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await page.keyboard.press('Control+k')
  await page.keyboard.type('New workspace')
  await page.keyboard.press('Enter')
  await page.keyboard.type('Mine')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Mine')
  await button(main(page), 'Add a panel').focus()
  await page.keyboard.press('Enter')
  await button(dialog(page), 'Make a panel').focus()
  await page.keyboard.press('Enter')
  const title = form(page).getByLabel('Title', { exact: true })
  await title.focus()
  await page.keyboard.type('My runs')
  await button(form(page), 'Put it into the workspace').focus()
  await expect(button(form(page), 'Put it into the workspace')).toHaveAttribute(
    'aria-disabled',
    'false',
  )
  await page.keyboard.press('Enter')
  // It is saved when the person is back at the workspace. Before that, the preview beside the form
  // looks like the panel.
  await expect(page).toHaveURL(/#mine$/)
  await expect(slot(page, 'My runs')).toBeVisible()
  // Not by its title alone: the preview, which has the same one, can still be there, hidden.
  await expect(slot(page, 'My runs').frameLocator('iframe').locator('body')).not.toBeEmpty()
  await expect(button(main(page), 'Save to the file')).toHaveCount(0)
  await page.reload()
  await expect(slot(page, 'My runs')).toBeVisible()

  // A copy has the panel as its own, which goes on when the first one is removed.
  await command(page, 'New workspace')
  await dialog(page).getByLabel('Name', { exact: true }).fill('Second')
  await dialog(page).getByLabel('Start from').selectOption({ label: 'A copy of Mine' })
  await button(dialog(page), 'Make it').click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Second')
  await command(page, 'Workspaces')
  await button(dialog(page), 'Remove Mine').click()
  await button(dialog(page), 'Close').click()
  // The one of the removed workspace can still be in the page, hidden.
  await expect(slot(page, 'My runs').frameLocator('iframe').locator('body')).not.toBeEmpty()

  // Also one of Flab's own takes a new panel, which is yours.
  await command(page, 'Go to Today')
  await button(main(page), 'Arrange').click()
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  await form(page).getByLabel('Title', { exact: true }).fill('By state')
  await button(form(page), 'Put it into the workspace').click()
  await expect(page).toHaveURL(/#today$/)
  await expect(slot(page, 'By state').frameLocator('iframe').locator('body')).not.toBeEmpty()
  await expect(button(main(page), 'Done')).toBeVisible()
})

test('a reload while a panel is being saved keeps what was written', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await command(page, 'New workspace')
  await dialog(page).getByLabel('Name', { exact: true }).fill('Mine')
  await button(dialog(page), 'Make it').click()
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  await form(page).getByLabel('Title', { exact: true }).fill('My runs')
  // What saves it doesn't arrive.
  const held = /\/api\/workspaces\/mine\/arrange$/
  await page.route(held, () => {})
  const sent = page.waitForRequest(held)
  await button(form(page), 'Put it into the workspace').click()
  await sent
  await page.reload()
  await expect(form(page).getByLabel('Title', { exact: true })).toHaveValue('My runs')
  await expect(form(page)).toContainText('didn’t save')
  await page.unroute(held)
  await button(form(page), 'Put it into the workspace').click()
  await expect(page).toHaveURL(/#mine$/)
  await expect(slot(page, 'My runs')).toBeVisible()
})

test('on a phone, everything of it is in the commands and fits', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await resize(page, { width: 390, height: 844 })
  // Nothing needs you in what the bar has no room for.
  await expect(page.getByRole('button', { name: 'Commands' })).toHaveAccessibleName('Commands')
  await command(page, 'New workspace')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await dialog(page).getByLabel('Name', { exact: true }).fill('Small')
  await button(dialog(page), 'Make it').click()
  await expect(button(main(page), 'Add a panel')).toBeVisible()
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await add(page, 'Runs')
  await expect(
    main(page).getByRole('list', { name: 'Panels, in the order on a phone' }),
  ).toBeVisible()
  // The form for a new panel, and the way back into the workspace.
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  await form(page).getByLabel('Title', { exact: true }).fill('By state')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await button(form(page), 'Put it into the workspace').click()
  // Flab arranges again once the panel is there, and on a phone that shows the list instead of them.
  await expect(
    main(page).getByRole('list', { name: 'Panels, in the order on a phone' }),
  ).toContainText('By state')
  expect(await sticksOut(page)).toEqual(fits)
  await button(main(page), 'Done').click()
  await button(main(page).getByRole('group', { name: 'Panels' }), 'By state').click()
  await expect(slot(page, 'By state')).toBeVisible()
  expect(await sticksOut(page)).toEqual(fits)
  await command(page, 'Workspaces')
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await button(dialog(page), 'Move Small up').click()
  await expect(dialog(page)).toContainText('Small is now 5 of 6')
})

test('the form of a panel says what a line shows that nobody chose', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  await make(page, 'Mine')
  await button(main(page), 'Add a panel').click()
  await button(dialog(page), 'Make a panel').click()
  const field = (label: string) => form(page).getByLabel(label, { exact: true })
  for (const from of ['flab/run', 'flab/ticket']) {
    await field('Show').selectOption(from)
    await field('Show it as').selectOption('list')
    for (const [label, words] of [
      ['First line', 'Its title'],
      ['State', 'Its state'],
    ] as const) {
      await expect(field(label).locator('option:checked')).toHaveText(words)
    }
  }
  // A board with a column for each state doesn’t say it on the cards again.
  await field('Show it as').selectOption('board')
  await expect(field('State').locator('option:checked')).toHaveText('None')
  await expect(field('First line').locator('option:checked')).toHaveText('Its title')
})
