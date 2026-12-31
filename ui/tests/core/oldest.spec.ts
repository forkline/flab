/**
 * The desktop app runs with WebKitGTK 2.42 or later, which lacks some of what a newer browser has.
 * In Chromium too, so that every run of the tests sees it. See `tests/oldest.ts`.
 */
import { command } from '../flab.ts'
import { asOldest } from '../oldest.ts'
import { expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { openTalk, talk, write } from './talking.ts'
import { goToWork } from './work.ts'

const edited: Step = {
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: {
        sessionUpdate: 'tool_call',
        toolCallId: '1',
        title: 'Edit',
        kind: 'edit',
        status: 'completed',
        content: [{ type: 'diff', path: '/copy/a.txt', oldText: 'one\n', newText: 'two\n' }],
      },
    },
  ],
}

test('the oldest window of the app opens a change, and has the work items', async ({
  page,
  context,
  create,
}) => {
  await context.addInitScript(asOldest)
  const bench = await create({
    talk: [[edited, { say: 'Read [the notes](https://example.com/notes).' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Change it')
  const answer = talk(page).getByRole('article', { name: /^Answer/ })
  await expect(answer.getByRole('link', { name: 'the notes' })).toBeVisible()
  const change = talk(page).locator('details.change')
  await change.locator('summary').click()
  await expect(change).toContainText('two')
  // All that WebKit tells a tool of its own complaints, such as about a `ResizeObserver`. It isn't
  // an error of the tool. Whoever shows it fails this test at its end.
  await talk(page)
    .locator('body')
    .evaluate(() => window.dispatchEvent(new ErrorEvent('error', { message: 'Script error.' })))
  await goToWork(page)
  await command(page, 'Open Work items')
  await expect(
    page.frameLocator('iframe[title="Work items"]').getByText('No work items yet.'),
  ).toBeVisible()
})
