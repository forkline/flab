/** Finding words in conversations, and removing the copy of one or all of it, on the page. */
import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { ended, field, more, openTalk, status, strip, talk, write } from './talking.ts'

const finder = (page: Page) => page.getByRole('dialog', { name: 'All conversations' })
const sure = (page: Page) => page.getByRole('dialog', { name: /^(Delete|Remove)/ })

/** A button of the question counts once it has been there for a moment. */
async function push(page: Page, name: string) {
  const button = sure(page).getByRole('button', { name, exact: true })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await button.click()
}

async function said(page: Page, bench: Bench, message: string) {
  await openTalk(page, bench)
  await write(page, message)
  await expect(status(page)).toContainText('It’s your turn.')
}

test('a search leads to the place, and what it quotes stays apart', async ({ page, create }) => {
  const long = Array.from({ length: 60 }, (_, at) => `Line ${at}\n\n`).join('')
  const bench = await create({
    talk: [[{ say: `The zebra is <img src=x> **here**\u202e\n\n${long}` }]],
  })
  await bench.serve()
  await said(page, bench, 'Where is it?')
  await more(page, 'Find or delete conversations')
  await finder(page).getByRole('searchbox').fill('zebr')
  const hit = finder(page).getByRole('button', { name: /The engine wrote/ })
  await expect(hit).toContainText('<img src=x>')
  await expect(hit).toContainText('⟨202E⟩')
  await expect(hit.locator('mark')).toHaveText('zebra')
  await expect(finder(page).locator('img')).toHaveCount(0)
  await hit.click()
  await expect(finder(page)).toHaveCount(0)
  const sought = talk(page).locator('article.sought')
  await expect(sought).toContainText('The zebra is')
  // Its beginning is on the screen, although the page was at its end.
  await expect(talk(page).getByText('The zebra is')).toBeInViewport()
})

test('a copy is removed and then all of it, each after saying what goes', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]],
  })
  await bench.serve()
  await said(page, bench, 'Change the greeting')
  await field(page).fill('What I never sent')
  await more(page, 'Remove the copy…')
  await expect(sure(page)).toContainText('greeting.txt')
  await expect(sure(page).getByRole('button', { name: 'Keep it' })).toBeVisible()
  // Too early, and twice as fast, does nothing.
  await sure(page).getByRole('button', { name: 'Remove the copy' }).dblclick({ force: true })
  await expect(sure(page)).toContainText('greeting.txt')
  await push(page, 'Remove the copy')
  await expect(finder(page)).toContainText('The private copy is removed.')
  await finder(page).getByRole('button', { name: 'Close' }).click()
  await expect(status(page)).toContainText('You can read it, but not go on.')
  await expect(field(page)).toBeHidden()
  await more(page, 'About this conversation')
  const facts = page.getByRole('dialog', { name: 'About this conversation' })
  await facts.getByText('The patch', { exact: true }).click()
  await expect(facts).toContainText('+changed')
  await page.keyboard.press('Escape')
  await expect(facts).toHaveCount(0)

  await more(page, 'Delete…')
  await expect(sure(page)).toContainText('1 message of yours')
  await push(page, 'Delete for good')
  await expect(finder(page)).toContainText('The conversation is deleted.')
  await expect(finder(page)).toContainText('There is none yet.')
  const kept = () => page.evaluate(() => JSON.stringify({ ...localStorage, ...sessionStorage }))
  expect(await kept()).not.toContain('What I never sent')
  await finder(page).getByRole('button', { name: 'Close' }).click()
  await expect(strip(page).getByRole('textbox', { name: 'First message' })).toBeVisible()
})

test('a deletion that goes on is asked about until it is done', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done' }]] })
  await bench.serve()
  await said(page, bench, 'Say done')
  // As after a request that waited as long as it does: Flab is asked, and the answer says less.
  await page.route(/\/delete$/, async (route) => {
    if (!route.request().postData()?.includes('sure')) return route.fallback()
    await route.fetch()
    await route.fulfill({ json: { done: false, going_on: true } })
  })
  await more(page, 'Delete…')
  await push(page, 'Delete for good')
  await expect(finder(page)).toContainText('Flab is deleting the conversation.')
  await expect(finder(page)).toContainText('The conversation is deleted.')
})

test('work in another working copy inside the copy is said to be lost with it', async ({
  page,
  create,
}) => {
  // As Claude Code does with `EnterWorktree`, and one beside the copy, whose files stay.
  const inside = '../repo.git/.claude/worktrees/one'
  const add = (folder: string, branch: string) =>
    `git worktree add -q -b ${branch} ${folder} && echo new > ${folder}/note`
  const bench = await create({
    talk: [[{ run: add(inside, 'one') }, { say: 'Done' }], [{ run: add('../beside', 'two') }]],
  })
  await bench.serve()
  await said(page, bench, 'Work elsewhere')
  await more(page, 'Remove the copy…')
  const others = sure(page).locator('p', { hasText: 'Not committed in other working copies' })
  await expect(sure(page)).toContainText('repo.git/.claude/worktrees/one/note')
  await expect(others).toContainText('lost. No patch has them')
  await expect(others).not.toContainText('stay')
  await sure(page).getByRole('button', { name: 'Keep it' }).click()
  await finder(page).getByRole('button', { name: 'Close' }).click()

  await write(page, 'And beside it')
  // The page still says that it's the person's turn for a moment, from before. Until the engine is
  // done, Flab refuses to look, and the question closes with the reason.
  await ended(bench, 2)
  // The place is still open.
  await more(page, 'Remove the copy…')
  await expect(sure(page)).toContainText('beside/note', { timeout: 30_000 })
  await expect(others).toContainText(
    'What is under worktree/ or repo.git/ is lost. Other files stay',
  )
})

test('names that look the same are all listed, also after another look', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes' }]] })
  await bench.serve()
  await said(page, bench, 'Stay')
  // Two names that aren't UTF-8 arrive as the same text.
  let looks = 0
  await page.route(/\/api\/conversations\/\w+\/delete$/, async (route) => {
    const own_files = looks++ === 0 ? ['a', 'n�', 'n�', 'z'] : ['n�', 'b', 'n�', 'n�']
    const loses = { title: 'Stay', size: 1, messages: 1, answers: 1, own_files }
    const counts = { work: 0, runs: 0, branches: [] }
    const json = { done: false, sure: 'x', changed: looks > 1, loses: { ...loses, ...counts } }
    await route.fulfill({ json })
  })
  await more(page, 'Delete…')
  const listed = sure(page).getByRole('listitem')
  await expect(listed).toHaveText(['a', 'n�', 'n�', 'z'])
  await push(page, 'Delete for good')
  await expect(sure(page)).toContainText('Something changed')
  await expect(listed).toHaveText(['n�', 'b', 'n�', 'n�'])
})

test('what was kept of a deleted one goes, also when the list is not all', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes' }]] })
  await bench.serve()
  await said(page, bench, 'Stay')
  // As with more conversations than the list has.
  await page.route(/\/api\/conversations\?sizes/, async (route) => {
    const answer = await route.fetch()
    await route.fulfill({ response: answer, json: { ...(await answer.json()), more: true } })
  })
  await page.evaluate(() => localStorage.setItem('draft gone4567', '{"text":"x","key":"k"}'))
  await more(page, 'Find or delete conversations')
  await expect(finder(page)).toContainText('There are older ones.')
  const kept = () => page.evaluate(() => localStorage.getItem('draft gone4567'))
  await expect.poll(kept).toBeNull()
  // The page asks again by itself, and the core stops after the test.
  await page.unrouteAll({ behavior: 'wait' })
})

test('the buttons that remove name a conversation that has no title', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes' }]] })
  await bench.serve()
  // Nothing of it can be seen.
  await said(page, bench, '\u200b')
  await more(page, 'Find or delete conversations')
  const button = (name: string) => finder(page).getByRole('button', { name, exact: true })
  await expect(button('Delete “Without a title”')).toBeVisible()
  await expect(button('Remove the copy of “Without a title”')).toBeVisible()
})
