/** What you arranged goes into the file of the workspace, as one commit. */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { pods, writePanel } from './panels.ts'
import { doYours } from './yours.ts'

const before = `# Ours.
title: X
layout:
  columns:
    # The list.
    - panels: [{ id: list, tool: flab/run-list }]
    - panels:
        - { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } } # as picked
`

const panel = (id: string, tool: string, inputs = {}) => ({ id, tool, height: 1, inputs })
const column = (...panels: object[]) => ({ panels })

/** What Flab keeps of an arrangement. */
function arrange(bench: Bench, name: string, columns: object[]) {
  const yours = { base: 'before', columns }
  bench.write(`home/data/flab/workspaces/${name}.json`, JSON.stringify({ turn: 1, yours }))
}

async function open(page: Page, bench: Bench, name: string) {
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL(`/#${name}`, url).href)
  return url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
}

const line = (page: Page) =>
  page.getByRole('status').filter({ hasText: /yours|arrange|different|saved/i })
const dialog = (page: Page) => page.getByRole('dialog')
const save = (page: Page) => doYours(page, 'Save to the file')
const yes = (page: Page, name = 'Save to the file') =>
  dialog(page).getByRole('button', { name, exact: true }).click()

/** Keeps a picture, if whoever runs this asks for them. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (folder) await page.screenshot({ path: `${folder}/${name}.png` })
}

test('saving is one commit of that file, with what others have', async ({ page, create }) => {
  const bench = await create()
  writePanel(bench, 'pods', pods)
  bench.write('flab/workspaces/x.yaml', before)
  bench.write('flab/notes.txt', 'one\n')
  bench.commit('flab')
  // The person's own work, which stays as it is.
  bench.write('flab/notes.txt', 'two\n')
  bench.git('flab', 'add', 'notes.txt')
  bench.write('flab/draft.txt', 'not yet\n')
  const status = bench.git('flab', 'status', '--porcelain')
  arrange(bench, 'x', [
    column(
      panel('run', 'flab/run-viewer', { run: { from: 'pin', id: 'run-1a2b' } }),
      panel('pods', 'local/pods'),
    ),
    column(panel('list', 'flab/run-list')),
  ])
  await open(page, bench, 'x')

  await save(page)
  await expect(dialog(page)).toContainText(
    'the input “run” is pinned to run-1a2b, which only this computer has',
  )
  await expect(dialog(page)).toContainText('Tools with commands wait there')
  await expect(dialog(page)).toContainText('The file changed since you began to arrange')
  await expect(dialog(page)).toContainText('at their next git pull')
  await expect(dialog(page)).toContainText('Flab pushes nothing')
  await picture(page, 'save-1440')
  await page.setViewportSize({ width: 390, height: 780 })
  await picture(page, 'save-390')
  await page.setViewportSize({ width: 1360, height: 820 })
  const head = bench.git('flab', 'rev-parse', 'HEAD')
  await yes(page)
  await expect(line(page)).toContainText('Saved to the file.')

  expect(bench.git('flab', 'rev-parse', 'HEAD~1')).toBe(head)
  expect(bench.git('flab', 'diff', '--name-only', 'HEAD~1', 'HEAD')).toBe('workspaces/x.yaml')
  expect(bench.git('flab', 'log', '-1', '--format=%an %s')).toBe('Someone Arrange the workspace x')
  expect(bench.git('flab', 'status', '--porcelain')).toBe(status)
  const text = bench.git('flab', 'show', 'HEAD:workspaces/x.yaml')
  expect(readFileSync(bench.path('flab/workspaces/x.yaml'), 'utf8')).toBe(`${text}\n`)
  for (const kept of ['# Ours.', '# The list.', '# as picked', 'follow: list.run', 'local/pods']) {
    expect(text).toContain(kept)
  }
  expect(text).not.toContain('run-1a2b')
  await expect(line(page)).not.toContainText('Arranged only')

  await line(page).getByRole('button', { name: 'Bring it back' }).click()
  await expect(line(page)).toContainText('You see yours.')
})

test('a tool that isn’t committed is said, as others wouldn’t have it', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', before)
  bench.commit('flab')
  writePanel(bench, 'pods', pods)
  arrange(bench, 'x', [column(panel('pods', 'local/pods'))])
  await open(page, bench, 'x')
  await save(page)
  await expect(dialog(page)).toContainText('The tool “pods” has changes that nobody committed')
})

test('one of Flab’s own gets its file, and counts here at once', async ({ page, create }) => {
  const bench = await create()
  bench.commit('flab')
  // The list stays out while there is nothing for it.
  await bench.flab('add', 'Move billing', '--as-is')
  arrange(bench, 'work', [column(panel('list', 'flab/work-list'))])
  await open(page, bench, 'work')
  await save(page)
  await expect(dialog(page)).toContainText('only after they press “Use the file”')
  await yes(page)
  await expect(line(page)).toContainText('Saved to the file.')
  const text = bench.git('flab', 'show', 'HEAD:workspaces/work.yaml')
  expect(text).toContain('title: Work')
  expect(text).not.toContain("Flab's own")
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')
  await expect(page.getByRole('button', { name: 'Show Flab’s own' })).toBeVisible()
  await expect(slot(page, 'Work items')).toBeVisible()
  await expect(slot(page, 'Work item')).toHaveCount(0)

  // Arranged again, saved again, and back to how it was.
  arrange(bench, 'work', [column(panel('list', 'flab/run-list'))])
  await page.reload()
  await save(page)
  await yes(page)
  await expect(slot(page, 'Runs')).toBeVisible()
  await command(page, 'History of the file of “Work”')
  await dialog(page)
    .getByRole('button', { name: /Go back to .*Add the workspace work/ })
    .click()
  await yes(page, 'Go back to this')
  await expect(slot(page, 'Work items')).toBeVisible()
  await command(page, 'History of the file of “Work”')
  await yes(page, 'Remove the file')
  await expect(dialog(page)).toContainText('Flab makes one commit')
  await yes(page, 'Remove the file')
  await expect(slot(page, 'Conversation')).toBeVisible()
  expect(existsSync(bench.path('flab/workspaces/work.yaml'))).toBe(false)
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')
})

test('it refuses with what to do, and only for Flab’s page', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/workspaces/x.yaml', before)
  bench.commit('flab')
  arrange(bench, 'x', [column(panel('list', 'flab/run-list'))])
  const address = await open(page, bench, 'x')
  const head = bench.git('flab', 'rev-parse', 'HEAD')
  const refused = async (words: string | RegExp) => {
    await save(page)
    await expect(dialog(page)).toContainText(words)
    await dialog(page).getByRole('button', { name: 'Close' }).click()
  }

  bench.write('flab/.git/MERGE_HEAD', `${head}\n`)
  await refused('in the middle of a merge. Finish it first')
  bench.git('flab', 'merge', '--quit')
  bench.write('flab/workspaces/x.yaml', `${before}# By hand.\n`)
  await refused('Commit them first')

  // It changes after the difference was shown: nothing happens, and the new one is shown.
  bench.git('flab', 'checkout', 'workspaces/x.yaml')
  await save(page)
  await expect(dialog(page)).toContainText('Flab makes one commit')
  bench.write('flab/workspaces/x.yaml', before.replace('title: X', 'title: Theirs'))
  bench.commit('flab')
  const theirs = bench.git('flab', 'rev-parse', 'HEAD')
  await yes(page)
  await expect(dialog(page)).toContainText('Something changed meanwhile, so nothing happened')
  await expect(dialog(page)).toContainText('Theirs')
  expect(bench.git('flab', 'rev-parse', 'HEAD')).toBe(theirs)

  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const answer = await fetch(`${address}/api/workspaces/x/file`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ do: 'save', seen: 1 }),
  })
  expect(answer.status).toBe(403)
})
