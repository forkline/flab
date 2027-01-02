/** "Stop" at one of the agents: in the conversation and in the list of agents. */
import { tool } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import { openTalk, talk, write } from './talking.ts'

const status = (id: string, title: string, state: string, parent = 's1'): Step => ({
  send: [
    'opencode/session/child_update',
    {
      rootSessionId: 's1',
      childSessionId: id,
      parentSessionId: parent,
      title,
      type: 'status',
      status: state,
    },
  ],
})

test('each running agent has its own Stop, and only that one ends', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const turn: Step[] = [
    // The scripted engine says with this that it is OpenCode, which can be asked to close one.
    { closes: {} },
    status('a', 'Look at the tests', 'running'),
    status('a1', 'Run one of them', 'running', 'a'),
    status('b', 'Look at the docs', 'running'),
    status('c', 'Look at the build', 'running'),
    { say: 'Started.' },
    // The one below first, then the one above it.
    { until_closed: 3 },
    { say: ' I heard.' },
    Bench.until('go'),
    status('c', 'Look at the build', 'completed'),
  ]
  const bench = await create({ talk: [turn] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Let them look')

  const agent = (title: string) => talk(page).getByRole('article', { name: new RegExp(title) })
  const stop = (title: string) => talk(page).getByRole('button', { name: `Stop ${title}` })
  await expect(stop('Look at the tests')).toBeVisible()
  await expect(stop('Look at the docs')).toBeVisible()

  await stop('Look at the tests').click()
  await expect(agent('Look at the tests')).toContainText('You stopped it')
  await expect(stop('Look at the tests')).toHaveCount(0)
  await expect(agent('Look at the docs')).not.toContainText('You stopped it')
  await expect(stop('Look at the docs')).toBeVisible()

  await talk(page)
    .getByRole('button', { name: /\d agents/ })
    .click()
  const map = tool(page, 'Agents')
  const row = (title: string) => map.getByRole('treeitem', { name: new RegExp(`^${title}`) })
  await expect(row('Look at the tests')).toContainText('You stopped it')
  await expect(row('Look at the tests').getByRole('button')).toHaveCount(0)
  // With the keyboard: from its line to its button.
  await row('Look at the docs').focus()
  await page.keyboard.press('Tab')
  const button = map.getByRole('button', { name: 'Stop Look at the docs' })
  await expect(button).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(row('Look at the docs')).toContainText('You stopped it')
  await expect(button).toHaveCount(0)
  await expect(map.getByRole('button', { name: 'Stop Look at the build' })).toBeVisible()
  await expect(talk(page).getByText('I heard.')).toBeVisible()
  bench.let('go')
})
