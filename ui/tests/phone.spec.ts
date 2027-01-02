import { expect, type Frame, type Page } from '@playwright/test'
import { command, openRuns, slot, title, tool } from './flab.ts'
import { fits, lowControls, sticksOut } from './look.ts'
import { test } from './pressing.ts'

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

const nav = (page: Page) => page.getByRole('navigation', { name: 'Workspaces' })

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`${theme}: nothing scrolls sideways, and every control is easy to hit`, async ({ page }) => {
    await page.addInitScript((theme) => localStorage.setItem('theme', theme), theme)
    await openRuns(page)
    await tool(page, 'Runs')
      .getByRole('button', { name: /Receipt/ })
      .tap()
    await expect(tool(page, 'Run').getByText('$1.87')).toBeVisible()
    await tool(page, 'Run').getByRole('button', { name: 'build', exact: true }).tap()
    await expect(tool(page, 'Run').getByText('expected 1234 cents')).toBeVisible()
    const frames = page.frames().filter((frame) => frame !== page.mainFrame())
    expect(frames).toHaveLength(2)
    const check = async (target: Page | Frame) => {
      expect(await sticksOut(target)).toEqual(fits)
      expect(await lowControls(target)).toEqual([])
    }
    for (const target of [page, frames[1] as Frame]) await check(target)
    await page.getByRole('button', { name: 'Runs', exact: true }).tap()
    for (const target of [page, frames[0] as Frame]) await check(target)
    for (const name of ['Today', 'Work', 'Factories', 'Tools']) {
      await command(page, `Go to ${name}`)
      if (name === 'Work') {
        await expect(slot(page, 'Conversation')).toBeVisible()
        await check(page)
        // The sample data has no conversations, so their list is only there for who opens it.
        await command(page, 'Open Conversations')
        await expect(slot(page, 'Conversations')).toBeVisible()
        await check(page)
        // Beside it a new conversation has the whole screen, and an arrow leads to the list.
        await command(page, 'New conversation')
        await expect(slot(page, 'Conversation')).toBeVisible()
        await check(page)
        await page.getByRole('button', { name: 'All conversations' }).tap()
      }
      await expect(page.getByRole('heading', { name, level: 1, exact: true })).toBeVisible()
      await check(page)
    }
    await command(page, 'Settings')
    await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
    // The navigation is at the bottom here, so there is nothing to choose.
    await expect(page.getByRole('radiogroup', { name: 'Navigation' })).toHaveCount(0)
    await check(page)
    await page.getByRole('button', { name: 'Commands' }).tap()
    await expect(page.getByRole('dialog')).toBeVisible()
    await check(page)
  })
}

test('the navigation is at the bottom, with one panel at a time', async ({ page }) => {
  await page.goto('/#today')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await expect(nav(page).getByRole('link')).toHaveText([/^\s*Today/, /^\s*Queue/, /^\s*Work/])
  const box = await nav(page).boundingBox()
  expect((box?.y ?? 0) + (box?.height ?? 0)).toBeCloseTo(844, 0)

  // The bar has no room for Runs. The button of the commands says that something there needs you,
  // and so does the line that leads there.
  const commands = page.getByRole('button', { name: 'Commands' })
  await expect(commands).toHaveAccessibleName('Commands, 1 needs you in Runs')
  await expect(commands).toHaveText('1')
  await commands.tap()
  await page.getByRole('option', { name: 'Go to Runs 1 needs you' }).tap()
  await expect(slot(page, 'Runs')).toBeVisible()
  // The list selects a run by itself when it opens. That isn't a reason to leave it.
  await expect(tool(page, 'Runs').locator('[aria-current]')).toHaveCount(1)
  await expect(slot(page, 'Run')).toBeHidden()

  await tool(page, 'Runs')
    .getByRole('button', { name: /Update dependencies/ })
    .tap()
  await expect(title(page)).toHaveText('Update dependencies')
  await expect(slot(page, 'Runs')).toBeHidden()
  await page.getByRole('button', { name: 'Runs', exact: true }).tap()
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Run')).toBeHidden()
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`${theme}: the names of the three panels of Work are all in sight`, async ({ page }) => {
    await page.addInitScript((theme) => localStorage.setItem('theme', theme), theme)
    await page.goto('/#work')
    const tabs = page.getByRole('group', { name: 'Panels' }).getByRole('button')
    await expect(tabs).toHaveText(['Conversation', 'Work items', 'Work item'])
    for (const tab of await tabs.all()) await expect(tab).toBeInViewport({ ratio: 1 })
    // With the list of conversations, one that is open is behind it and has no tab. The list stands
    // in its place, as it is before the others in Work.
    await command(page, 'Open Conversations')
    await expect(tabs).toHaveText(['Conversations', 'Work items', 'Work item'])
    for (const tab of await tabs.all()) await expect(tab).toBeInViewport({ ratio: 1 })
  })
}

test('with many panels, their names stay on one line and the open one is in sight', async ({
  page,
}) => {
  await openRuns(page)
  const tabs = page.getByRole('group', { name: 'Panels' }).getByRole('button')
  const low = (await tabs.first().boundingBox())?.height
  await command(page, 'Open Cost by factory')
  for (let n = 0; n < 4; n++) await command(page, 'Another Cost by factory')
  await expect(tabs).toHaveCount(7)
  await expect(tabs.last()).toHaveAttribute('aria-pressed', 'true')
  await expect(tabs.last()).toBeInViewport({ ratio: 1 })
  expect((await tabs.last().boundingBox())?.height).toBe(low)
  expect(await sticksOut(page)).toEqual(fits)
})
