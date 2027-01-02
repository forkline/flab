import { execFileSync } from 'node:child_process'
import { slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { messageOf, three, withOpenCode, withTurns } from './going-back.ts'
import { field, openList, press, strip, talk, write } from './talking.ts'

const isInstalled = () => {
  try {
    execFileSync('opencode', ['--version'])
    return true
  } catch {
    return false
  }
}
test.skip(!process.env.FLAB_REQUIRE_HARNESSES && !isInstalled(), 'OpenCode isn’t installed')
test.slow()

test('one goes back to a message with its files, and undoes it', async ({ page, create }) => {
  const bench = await create()
  const end = await withOpenCode(bench, [...three, { text: 'Another way, then.' }])
  await bench.serve()
  await withTurns(page, bench)
  const [{ ref }] = (await bench.flab('conversations')).conversations
  const copy = bench.path(`home/data/flab/conversations/${ref.id}/worktree`)
  expect(bench.exists(`${copy}/two.txt`)).toBe(true)

  const second = messageOf(page, 'Make two')
  await second.hover()
  await second.getByRole('button', { name: 'Go back to here' }).click()
  const left = talk(page).getByRole('button', { name: '2 turns left behind' })
  await expect(left).toBeVisible()
  await expect(second).toBeHidden()
  await expect(messageOf(page, 'Make one')).toBeVisible()
  await expect(field(page)).toHaveValue('Make two')
  await expect.poll(() => bench.exists(`${copy}/two.txt`)).toBe(false)
  expect(bench.exists(`${copy}/one.txt`)).toBe(true)

  // What was left behind can be read, and nothing can be done there.
  await left.click()
  await expect(second).toBeVisible()
  await expect(second.getByRole('button')).toHaveCount(0)

  await talk(page).getByRole('button', { name: 'Undo' }).click()
  await expect(left).toBeHidden()
  await expect(second).toBeVisible()
  await expect(field(page)).toHaveValue('')
  await expect.poll(() => bench.exists(`${copy}/two.txt`)).toBe(true)

  // With the keys: the row is there where the keyboard is.
  await messageOf(page, 'Make three').focus()
  await page.keyboard.press('Tab')
  await expect(talk(page).getByRole('button', { name: 'Go back to here' }).last()).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(talk(page).getByRole('button', { name: '1 turn left behind' })).toBeVisible()
  await write(page, 'Another way')
  await expect(talk(page).getByText('Another way, then.')).toBeVisible()
  await expect(talk(page).getByRole('button', { name: 'Undo' })).toBeHidden()
  await end()
})

test('one goes on from a message in a new conversation', async ({ page, create }) => {
  const bench = await create()
  const end = await withOpenCode(bench, three)
  await bench.serve()
  await withTurns(page, bench)
  const second = messageOf(page, 'Make two')
  await second.hover()
  await second.getByRole('button', { name: 'Go on from here in a new conversation' }).click()
  await expect(talk(page).getByText('Went on from')).toBeVisible()
  await expect(field(page)).toHaveValue('Make two')
  // It leads back to the one that it came from, where everything is as it was.
  await talk(page).locator('#from').getByRole('button').click()
  await expect(messageOf(page, 'Make three')).toBeVisible()
  await expect(talk(page).getByText('Went on from')).toBeHidden()
  await end()
})

test('one asks something on the side while the agent works', async ({ page, create }) => {
  const bench = await create()
  const script = [
    ...three.slice(0, 2),
    { text: 'The long work is done.', after_ms: 9_000 },
    { text: 'Because it is short.' },
  ]
  const end = await withOpenCode(bench, script)
  await bench.serve()
  await withTurns(page, bench, ['one'])
  await write(page, 'Work for long')
  await field(page).fill('Why this name?')
  await press(page, 'Ask on the side').click()
  const beside = slot(page, 'Conversation').nth(1)
  await expect(beside).toBeVisible()
  const asks = beside.getByRole('region', { name: 'Write to the engine' })
  await expect(asks.getByRole('textbox')).toHaveValue('Why this name?')
  await expect(asks.getByRole('textbox')).toBeFocused()
  await expect(slot(page, 'Conversation').first().getByRole('textbox')).toHaveValue('')
  await asks.getByRole('button', { name: 'Send' }).click()
  await expect(beside.frameLocator('iframe').getByText('Because it is short.')).toBeVisible({
    timeout: 30_000,
  })
  await expect(strip(page).first()).toBeVisible()
  const list = await openList(page)
  await expect(list.locator('.aside')).toHaveCount(1)
  await end()
})
