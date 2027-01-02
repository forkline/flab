/** Finding words in a conversation, and putting a passage of it at the field. */
import type { Page } from '@playwright/test'
import { slot } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { choose, ended, field, openTalk, ran, strip, talk, write } from './talking.ts'

const bar = (page: Page) => talk(page).getByRole('search')
const words = (page: Page) => bar(page).getByRole('textbox', { name: 'Find in this conversation' })
const says = (page: Page) => bar(page).getByRole('status')
const going = (page: Page) => strip(page).getByRole('region', { name: 'What goes along' })
const steps = (count: number, from = 0): Step[] =>
  Array.from({ length: count }, (_, n) => {
    const at = from + n
    return ran(`s${at}`, `cat part-${at}.txt`, `The output of ${at}.\n`)
  })
const update = (update: object): Step => ({ send: ['session/update', { sessionId: 's1', update }] })
const child = (id: string, title: string, more: object, parent = 's1'): Step => ({
  send: [
    'opencode/session/child_update',
    { rootSessionId: 's1', childSessionId: id, parentSessionId: parent, title, ...more },
  ],
})
const long = Array.from({ length: 60 }, (_, n) => `Line ${n} of the answer.`).join('\n\n')

/** What is marked as the one that one is at, and whether it can be seen. */
const marked = (page: Page) =>
  talk(page)
    .getByRole('main')
    .evaluate(() => {
      const [one] = CSS.highlights.get('found-now') ?? []
      if (!one) return
      const range = document.createRange()
      range.setStart(one.startContainer, one.startOffset)
      range.setEnd(one.endContainer, one.endOffset)
      const { top, bottom, height } = range.getBoundingClientRect()
      const isSeen = height > 0 && top >= 0 && bottom <= innerHeight
      return { text: String(range), isSeen }
    })
const top = (page: Page) =>
  talk(page)
    .getByRole('main')
    .evaluate((main) => main.scrollTop)

test('words are found in folded steps, in a thought and in what another agent did', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        update({
          sessionUpdate: 'agent_thought_chunk',
          content: { type: 'text', text: 'Is the Needle in a thought?' },
        }),
        ...steps(3),
        ran('n', 'rg needle', 'src/hay.ts: a needle, and a needle\n'),
        child('a', 'Find callers', { type: 'status', status: 'running' }),
        child('a', 'Find callers', {
          type: 'update',
          update: {
            sessionUpdate: 'agent_message_chunk',
            content: { type: 'text', text: 'It is a **nee**dle too.' },
          },
        }),
        child('a', 'Find callers', { type: 'status', status: 'completed' }),
        { say: `It is done. No pin here.\n\n${long}\n\nThe last needle.` },
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Look for it')
  await ended(bench, 1)
  await expect(
    talk(page).getByRole('button', { name: /^Ran 4 commands, 1 agent worked/ }),
  ).toBeVisible()
  const before = await top(page)

  // The usual key, also while one writes, and the browser's own search stays away.
  await field(page).fill('Half a message')
  await page.keyboard.press('ControlOrMeta+F')
  await expect(words(page)).toBeFocused()
  await page.keyboard.type('NEEDLE')
  await expect(says(page)).toHaveText(/^\d of 6$/)
  const seen = new Set<string>()
  for (let n = 0; n < 6; n++) {
    await expect.poll(() => marked(page)).toMatchObject({ isSeen: true })
    expect((await marked(page))?.text.toLowerCase()).toBe('needle')
    seen.add((await says(page).textContent()) ?? '')
    await page.keyboard.press('Enter')
  }
  expect(seen.size).toBe(6)
  await bar(page).getByRole('button', { name: 'The one before' }).click()
  await expect(says(page)).toHaveText(/^\d of 6$/)

  // Nothing is changed for who only looked.
  await words(page).fill('the output of 1')
  await expect(says(page)).toHaveText('1 of 1')
  await expect(talk(page).getByText('The output of 1.')).toBeVisible()
  await words(page).press('Escape')
  await expect(bar(page)).toBeHidden()
  await expect(
    talk(page).getByRole('button', { name: /^Ran 4 commands, 1 agent worked/ }),
  ).toHaveAttribute('aria-expanded', 'false')
  await expect.poll(async () => Math.abs((await top(page)) - before)).toBeLessThan(3)
  await expect(field(page)).toHaveValue('Half a message')

  // The one that was found stays open for who closes it there.
  await slot(page, 'Conversation')
    .getByRole('button', { name: 'More about this conversation' })
    .click()
  await page.getByRole('button', { name: /^Find in it/ }).click()
  await expect(words(page)).toBeFocused()
  await words(page).fill('nothing like it')
  await expect(says(page)).toHaveText('Nothing found')
  await words(page).fill('the output of 2')
  await expect(says(page)).toHaveText('1 of 1')
  await bar(page).getByRole('button', { name: 'Close' }).click()
  await expect(talk(page).getByText('The output of 2.')).toBeVisible()
})

test('words are found in a part that the page hasn’t read yet', async ({ page, create }) => {
  const bench = await create({
    talk: [[...steps(300), { say: 'The first answer.' }], [{ say: 'The second answer.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Read all parts')
  await ended(bench, 1)
  await write(page, 'And now?')
  await ended(bench, 2)
  await page.reload()
  await expect(talk(page).getByText('The second answer.')).toBeVisible()
  await page.keyboard.press('ControlOrMeta+F')
  await expect(words(page)).toBeFocused()
  await page.keyboard.type('the output of 7.')
  await expect(says(page)).toHaveText('1 of 1')
  await expect.poll(() => marked(page)).toEqual({ text: 'The output of 7.', isSeen: true })
})

test('a passage goes to the field as a card that leads back to it', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ say: `The total is rounded twice.\n\n${long}` }], [{ say: 'I see both.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is it a cent off?')
  await ended(bench, 1)
  const passage = talk(page).getByRole('article').getByText('The total is rounded twice.').first()
  const beside = talk(page).getByRole('group', { name: 'What you selected' })
  const comment = talk(page).getByRole('textbox', { name: 'Your comment on the passage' })
  // With the pointer.
  await passage.click({ clickCount: 3 })
  await beside.getByRole('button', { name: 'Quote' }).click()
  const card = going(page).getByRole('listitem')
  await expect(card).toHaveCount(1)
  await expect(card).toContainText('The total is rounded twice.')
  await expect(beside).toBeHidden()

  // With a word of one's own, and with the keyboard once one is there.
  await passage.click()
  await expect(
    talk(page).getByRole('article').filter({ hasText: 'The total is rounded' }),
  ).toBeFocused()
  await page.keyboard.press('q')
  await expect(beside).toBeVisible()
  await page.keyboard.press('c')
  await expect(comment).toBeFocused()
  await page.keyboard.type('Half a wo')
  // It is kept three times a second.
  await page.waitForTimeout(700)
  // It's still there after one went elsewhere.
  await page.reload()
  await choose(page, /a cent off/)
  await expect(comment).toHaveValue('Half a wo')
  // The keyboard is in the field of Flab until somebody goes there.
  await comment.click()
  await comment.press('End')
  await page.keyboard.type('rd')
  await page.keyboard.press('Enter')
  await expect(comment).toBeHidden()
  // The same passage is the same card, with the word about it now.
  await expect(card).toContainText('Half a word')
  await expect(card).toHaveCount(1)

  // A press on a card says more and goes to its message.
  await talk(page)
    .getByRole('main')
    .evaluate((main) => main.scrollTo(0, main.scrollHeight))
  await expect(passage).not.toBeInViewport()
  await card.getByRole('button').first().click()
  await expect(passage).toBeInViewport()

  await write(page, 'What about these?')
  await ended(bench, 2)
  await expect(card).toHaveCount(0)
  const sent = talk(page).getByRole('article', { name: /^You/ }).last()
  await expect(sent).toContainText('Half a word')
})
