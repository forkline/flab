/** What a list says of a conversation, on the page and in a tool of your own. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { command, slot, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { more, openTalk, write } from './talking.ts'

const peek = `kind: tool
title: Peek
reads: [flab/conversation]
`

/** Shows what it gets of the conversations with a list, with \`read\` and with a query. */
const code = `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const said = document.body.appendChild(document.createElement('pre'))
const words = ({ title, wanted, came, failed, held }) => ({ title, wanted, came, failed, held })
flab.watch(async (_, view) => {
  const list = await view.list('flab/conversation')
  const read = await Promise.all(list.map((one) => view.read(one.ref)))
  const { rows } = await view.query({ from: 'flab/conversation', sort: 'title' })
  said.textContent = JSON.stringify({
    list: list.map(words).sort((a, b) => a.title.localeCompare(b.title)),
    read: read.map(words).sort((a, b) => a.title.localeCompare(b.title)),
    held: rows.map(({ data }) => data.held ?? 'no'),
  })
})
`

test('a message that can’t be sent is under “Needs you”, and a tool of yours gets no words of it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'The cent is in the tax.' }]] })
  const listed = async () => (await bench.flab('conversations')).conversations
  await bench.serve()
  await bench.talk('A missing cent')
  await expect.poll(async () => (await listed())[0]?.came).toBe('The cent is in the tax.')
  const { engines } = JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  bench.changeSettings({ engines: { ...engines, opencode: [bench.path('no-such-engine')] } })
  await bench.talk('Book the hall')
  const unsent = async () => (await listed()).find((one: { held?: string }) => one.held)
  await expect.poll(async () => (await unsent())?.title).toBe('Book the hall')

  await bench.open(page)
  await command(page, 'Go to Today')
  const needs = tool(page, 'Needs you')
  await expect(needs.getByText('Your message wasn’t sent')).toBeVisible()
  await expect(needs.getByText('Not sent', { exact: true })).toBeVisible()
  await expect(needs.getByText('Stopped')).toBeHidden()
  await openTalk(page, bench)
  const list = tool(page, 'Conversations').getByRole('list', { name: 'Needs you' })
  await expect(list.getByRole('button', { name: /Book the hall/ })).toContainText(
    'Your message wasn’t sent',
  )
  await expect(list.getByRole('button')).toHaveCount(1)

  bench.write('flab/tools/peek/extension.yaml', peek)
  bench.write('flab/tools/peek/main.ts', code)
  await command(page, 'Go to Tools')
  await page.getByRole('button', { name: 'Open Peek' }).click()
  const said = tool(page, 'Peek').locator('pre')
  await expect(said).toContainText('Book the hall')
  const got = JSON.parse((await said.textContent()) ?? '')
  const missing = { title: 'A missing cent' }
  expect(got.list).toEqual([missing, { title: 'Book the hall', held: 'yes' }])
  const why = expect.stringContaining('no-such-engine')
  expect(got.read).toEqual([missing, { title: 'Book the hall', held: why }])
  expect(got.held).toEqual(['no', 'yes'])
})

test('the engine’s title arrives by itself, and yours is set from the keyboard, also when narrow', async ({
  page,
  create,
}) => {
  const update = { sessionUpdate: 'session_info_update', title: 'Round the totals' }
  const names: Step = { send: ['session/update', { sessionId: 's1', update }] }
  const bench = await create()
  const until = (name: string) => ({ until_exists: bench.path(name) })
  // A command that runs on keeps the engine after the turn.
  const runs = (commands: string[]): Step => {
    const meta = { 'flab/running': { by_itself: false, commands } }
    const running = { sessionUpdate: 'session_info_update', _meta: meta }
    return { send: ['session/update', { sessionId: 's1', update: running }] }
  }
  const script: Step[] = [
    { say: 'I look.' },
    'end_turn',
    runs(['sleep 1']),
    until('go'),
    names,
    until('seen'),
    runs([]),
  ]
  bench.changeSettings({ engines: { opencode: bench.engine('talk', [script]) } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is a cent missing?')
  const bar = (name: string) =>
    slot(page, 'Conversation').getByRole('heading', { name, exact: true })
  // The title comes after the turn, and alone: the list has read all that is before it.
  const record = async () => {
    const [one] = (await bench.flab('conversations')).conversations
    const file = one && join(bench.data, 'conversations', one.ref.id, 'events.jsonl')
    return file && bench.exists(file) ? readFileSync(file, 'utf8') : ''
  }
  await expect.poll(record).toContain('turn.ended')
  await expect.poll(record).toContain('flab/running')
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0]?.title)
    .toBe('Why is a cent missing?')
  await expect(bar('Why is a cent missing?')).toBeVisible()
  bench.let('go')
  await expect(bar('Round the totals')).toBeVisible()
  const list = tool(page, 'Conversations')
  await expect(list.getByRole('button', { name: /Round the totals/ })).toBeVisible()

  await page.setViewportSize({ width: 320, height: 640 })
  const form = page.getByRole('dialog', { name: 'Rename the conversation' })
  const field = form.getByRole('textbox', { name: 'Title' })
  const opener = slot(page, 'Conversation').getByRole('button', {
    name: 'More about this conversation',
  })
  await more(page, 'Rename…')
  await expect(field).toBeFocused()
  await expect(field).toHaveValue('Round the totals')
  const box = await form.boundingBox()
  expect(box && box.x >= 0 && box.x + box.width <= 320).toBe(true)
  await page.keyboard.type('Not this')
  await page.keyboard.press('Escape')
  await expect(form).toHaveCount(0)
  await expect(opener).toBeFocused()
  await expect(bar('Round the totals')).toBeVisible()

  // What is there is selected, so typing takes its place.
  await more(page, 'Rename…')
  await expect(field).toBeFocused()
  await page.keyboard.type('A missing cent')
  // A save that fails keeps the words and says why.
  const change = '**/api/conversations/*/change'
  await page.route(change, (route) =>
    route.fulfill({ status: 500, json: { error: 'the disk is full' } }),
  )
  await page.keyboard.press('Enter')
  await expect(form.getByRole('alert')).toHaveText('The disk is full.')
  await expect(field).toHaveValue('A missing cent')
  await page.unroute(change)
  await page.keyboard.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(opener).toBeFocused()
  await expect(bar('A missing cent')).toBeVisible()

  // The field holds as much as a title does, counted by characters and not by their parts.
  await more(page, 'Rename…')
  await field.fill('🧮'.repeat(250))
  await expect(field).toHaveValue('🧮'.repeat(200))
  await field.press('Escape')

  await more(page, 'Rename…')
  await field.fill('')
  await field.press('Enter')
  await expect(form).toHaveCount(0)
  await expect(bar('Round the totals')).toBeVisible()
  bench.let('seen')
})

test('a conversation whose message shows nothing says in the list and the bar that it has no title', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.serve()
  await bench.talk('\u200b')
  await openTalk(page, bench)
  const list = tool(page, 'Conversations')
  await list.getByRole('button', { name: /Without a title/ }).click()
  const bar = slot(page, 'Conversation').getByRole('heading', { name: 'Without a title' })
  await expect(bar).toBeVisible()
})
