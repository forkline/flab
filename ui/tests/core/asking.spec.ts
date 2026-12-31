/** A plan, a choice and a form in an answer. A press puts words into Flab's field. */
import type { Page } from '@playwright/test'
import { backup, branches, choice, fence, several, steps } from './answers.ts'
import { expect, test } from './base.ts'
import type { Bench, Step, Turns } from './bench.ts'
import { click, field, openTalk, strip, talk, write } from './talking.ts'

const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer, / })
const drawn = (page: Page, label: string) =>
  talk(page).getByRole('group', { name: `${label}, from the agent` })
const called = (page: Page) => drawn(page, choice.label)
const option = (page: Page, name: RegExp) => called(page).getByRole('button', { name })

async function ask(page: Page, create: typeof Bench.create, ...says: string[]) {
  const bench = await create({ talk: says.map((say) => [{ say }]) as Turns })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How is it?')
  return bench
}

/**
 * Right after something appeared, and right after Flab took the keys, a press doesn't count. So a
 * test presses again, as slowly as a person would.
 */
async function pressFor(press: () => Promise<void>, text: string | RegExp, page: Page) {
  await expect(async () => {
    await press()
    await expect(field(page)).toHaveValue(text, { timeout: 700 })
  }).toPass({ intervals: [700], timeout: 20_000 })
}

test('a press puts words into the field, a second one takes their place, and only you send', async ({
  page,
  create,
}) => {
  await ask(page, create, fence(choice), 'Good.')
  const say = option(page, /flab say/)
  await expect(say).toBeVisible()
  await expect(called(page)).toContainText('Or write your own answer in the field below.')
  await pressFor(() => say.click(), 'What should it be called? flab say', page)
  await expect(called(page).getByRole('status')).toHaveText(
    'It is in the field below. Nothing is sent yet.',
  )
  await expect(page.getByText(/From the tool “Conversation”/).first()).toBeVisible()
  await pressFor(
    () => option(page, /flab chat/).click(),
    'What should it be called? flab chat',
    page,
  )
  // Changed by hand, it stays.
  await field(page).fill('What should it be called? flab talk')
  await expect(async () => {
    await say.click()
    await expect(called(page).getByRole('status')).toHaveText(
      'There is a text in the field already.',
      { timeout: 700 },
    )
  }).toPass({ intervals: [700], timeout: 20_000 })
  await expect(field(page)).toHaveValue('What should it be called? flab talk')
  await expect(answers(page)).toHaveCount(1)
  await click(page, 'Send')
  await expect(called(page)).toContainText('Answered below')
  await expect(called(page).getByRole('button')).toHaveCount(0)
  await expect(called(page)).not.toContainText('Your answer')
  await expect(called(page).getByRole('listitem')).toHaveText([
    'flab chat What others call it',
    'flab say Free, but say isn’t obvious',
  ])
})

test('what was sent as an option had it is marked, also after a reload', async ({
  page,
  create,
}) => {
  await ask(page, create, fence(choice), 'Good.')
  await pressFor(() => option(page, /flab say/).click(), 'What should it be called? flab say', page)
  await click(page, 'Send')
  const said = called(page).getByRole('listitem').filter({ hasText: 'Your answer' })
  await expect(said).toContainText('flab say')
  await page.reload()
  await expect(said).toContainText('flab say')
  await expect(called(page).getByRole('button')).toHaveCount(0)
})

test('several and a form put lines into the field', async ({ page, create }) => {
  await ask(page, create, fence(several), fence(backup), 'Good.')
  const checks = drawn(page, several.label)
  const put = checks.getByRole('button', { name: 'Put into the field' })
  await expect(async () => {
    await put.click()
    await expect(checks.getByRole('status')).toHaveText('Tick at least one first.', {
      timeout: 700,
    })
  }).toPass({ intervals: [700], timeout: 20_000 })
  await checks.getByRole('checkbox', { name: 'Browser tests' }).check()
  await checks.getByRole('checkbox', { name: 'Lint' }).check()
  await pressFor(() => put.click(), `${several.label}\n- Lint\n- Browser tests`, page)
  await click(page, 'Send')
  await expect(checks.getByRole('listitem').filter({ hasText: 'Your answer' })).toHaveCount(2)

  // For 5 seconds after somebody sent something, Flab takes the keyboard back from any tool.
  await page.waitForTimeout(5_500)
  const form = drawn(page, backup.label)
  await expect(form).toContainText('Don’t enter passwords or keys here.')
  // Quiet like the other one, so that it isn't taken for Flab's own "Send".
  const fillOf = (button: Element) => getComputedStyle(button).backgroundColor
  const main = form.getByRole('button', { name: 'Put into the field' })
  const offered = await main.evaluate((button) => {
    const probe = button.ownerDocument.createElement('i')
    probe.style.background = 'var(--flab-quiet)'
    button.after(probe)
    const { backgroundColor } = getComputedStyle(probe)
    probe.remove()
    return backgroundColor
  })
  expect(await main.evaluate(fillOf)).toBe(offered)
  const folder = form.getByRole('textbox', { name: /^Folder/ })
  const send = form.getByRole('button', { name: 'Put into the field' })
  await expect(async () => {
    await send.click()
    await expect(form).toContainText('This is needed.', { timeout: 700 })
  }).toPass({ intervals: [700], timeout: 20_000 })
  await folder.fill('/srv/backup')
  // These letters lead to the next message everywhere else.
  await folder.press('End')
  await folder.pressSequentially('np')
  await expect(folder).toBeFocused()
  await expect(folder).toHaveValue('/srv/backupnp')
  await folder.fill('/srv/backup')
  await expect(field(page)).toHaveValue('')
  await pressFor(
    () => send.click(),
    'Nightly backup\n- Folder: /srv/backup\n- Copies to keep: 7',
    page,
  )
  await click(page, 'Send')
  await expect(form).toContainText('Answered below')
  await expect(form.getByRole('textbox')).toHaveCount(0)
})

test('a press in the moment in which a button appears does nothing', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: fence(choice) }]] })
  await bench.serve()
  await openTalk(page, bench)
  // As a click that was meant for what was there before.
  await talk(page)
    .locator('body')
    .evaluate((main) => {
      new MutationObserver((_, observer) => {
        const button = main.querySelector<HTMLButtonElement>('button.flab-option')
        if (!button) return
        observer.disconnect()
        button.click()
        button.dataset.clicked = 'yes'
      }).observe(main, { childList: true, subtree: true })
    })
  await write(page, 'How is it?')
  await expect(option(page, /flab chat/)).toHaveAttribute('data-clicked', 'yes')
  await page.waitForTimeout(500)
  await expect(field(page)).toHaveValue('')
  await expect(called(page).locator('[role=status]')).toHaveText('')
})

test('only the first question of an answer asks, and none below the main agent', async ({
  page,
  create,
}) => {
  const child = (more: object): Step => ({
    send: [
      'opencode/session/child_update',
      {
        rootSessionId: 's1',
        childSessionId: 'a',
        parentSessionId: 's1',
        title: 'Names',
        ...more,
      },
    ],
  })
  const bench = await create({
    talk: [
      [
        child({ type: 'status', status: 'running' }),
        child({
          type: 'update',
          update: {
            sessionUpdate: 'agent_message_chunk',
            content: { type: 'text', text: fence(choice) },
          },
        }),
        child({ type: 'status', status: 'completed' }),
        { say: `${fence(several)}\n\n${fence(backup)}` },
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How is it?')
  await expect(drawn(page, several.label).getByRole('checkbox')).toHaveCount(3)
  await expect(answers(page)).toContainText('Only the first question of an answer can be pressed.')
  await expect(answers(page).getByRole('textbox')).toHaveCount(0)
  await expect(drawn(page, backup.label)).toHaveCount(0)
  const agent = talk(page).getByRole('article').filter({ hasText: 'Names' }).first()
  await agent.locator('summary').first().click()
  await expect(called(page).getByRole('listitem')).toHaveCount(2)
  await expect(called(page).getByRole('button')).toHaveCount(0)
  await expect(called(page)).not.toContainText('Answered below')
})

test('a plan in a row is a short list, and one with a way back has lines', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await ask(page, create, `${fence(steps)}\n\n${fence(branches)}`)
  const list = drawn(page, steps.label)
  await expect(list.getByRole('listitem')).toHaveCount(6)
  await expect(list.locator('svg')).toHaveCount(0)
  // Numbered, for the eye and for a screen reader.
  await expect(list.getByRole('list')).toHaveCSS('list-style-type', 'decimal')
  await expect(list).not.toContainText(/Nobody|Not reached/)
  const height = (await list.getByRole('list').boundingBox())?.height ?? 0
  expect(height).toBeLessThanOrEqual(250)

  const plan = drawn(page, branches.label)
  const items = plan.getByRole('listitem')
  await expect(items.nth(1)).toContainText('Then Writer and Reader')
  await expect(items.nth(4)).toContainText('Then Switch over and Write the format down')
  await expect(items.nth(2)).toContainText('Then Compare')
  await expect(items.nth(0)).not.toContainText('Then')
  // A line for each way, one of them back.
  await expect(plan.locator('svg g')).toHaveCount(7)
  await expect(plan.locator('svg g.flab-back')).toHaveCount(1)
  const overflow = await plan.evaluate((element) => element.scrollWidth - element.clientWidth)
  expect(overflow).toBeLessThanOrEqual(0)
})

// The first line is higher while it also says that no engine runs, so both are looked at, each once
// it's there: the engine ends by itself, at a time that no test can count on.
for (const { when, idle, says } of [
  { when: 'its engine still runs', idle: 0.25, says: 'It’s your turn.' },
  { when: 'its engine has ended', idle: 0.005, says: /No engine is running/ },
]) {
  test(`on a phone a press adds at most a line below while ${when}, and what was pressed stays in sight`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    const before = Array.from({ length: 12 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
    const bench = await create({ talk: [[{ say: `${before}\n\n${fence(choice)}` }]] })
    bench.changeSettings({ idle_minutes: idle })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'How is it?')
    const chat = option(page, /flab chat/)
    await expect(chat).toBeVisible()
    const state = strip(page).getByRole('group', { name: 'State of the conversation' })
    await expect(state.getByRole('status')).toHaveText(says)
    // Without the field, which grows with what is in it.
    const height = async () =>
      ((await strip(page).boundingBox())?.height ?? 0) -
      ((await field(page).boundingBox())?.height ?? 0)
    const was = await height()
    await pressFor(() => chat.click(), 'What should it be called? flab chat', page)
    const from = strip(page).getByText('From the tool “Conversation”')
    await expect(from).toBeVisible()
    await expect(strip(page)).toContainText('Press Enter to use the keys here')
    // One line, with the room that there is between lines there.
    const line = await from.evaluate((element) => ({
      height: element.getBoundingClientRect().height,
      one: Number.parseFloat(getComputedStyle(element).lineHeight),
      gap: Number.parseFloat(getComputedStyle(element.parentElement as Element).rowGap),
    }))
    expect(line.height).toBeLessThan(2 * line.one)
    expect((await height()) - was).toBeLessThanOrEqual(line.height + line.gap)
    await expect(chat).toBeInViewport({ ratio: 1 })
  })
}

test('what you read is what gets into the field, and counts as your answer', async ({
  page,
  create,
}) => {
  // A narrow space that doesn't break, and a sign with its invisible choice of look.
  const odd = { show: 'choice', label: 'Wie viele?', options: [{ title: '5\u202f% ⚠\ufe0f' }] }
  await ask(page, create, fence(odd), 'Good.')
  const button = drawn(page, odd.label).getByRole('button')
  // It is there before anything is said in it, so that a screen reader is told.
  const status = drawn(page, odd.label).locator('[role=status]')
  await expect(status).toHaveCSS('display', 'block')
  await pressFor(() => button.click(), 'Wie viele? 5 % ⚠', page)
  await click(page, 'Send')
  await expect(drawn(page, odd.label).getByRole('listitem')).toContainText('Your answer')
})

test('after a reload a second press still takes the place of the first', async ({
  page,
  create,
}) => {
  await ask(page, create, fence(choice))
  // A reload in the same moment as the press could be before Flab has noted it.
  const noted = page.waitForResponse(
    (response) => response.request().postData()?.includes('"put ') === true,
  )
  await pressFor(() => option(page, /flab say/).click(), 'What should it be called? flab say', page)
  await noted
  await page.reload()
  await expect(field(page)).toHaveValue('What should it be called? flab say')
  await pressFor(
    () => option(page, /flab chat/).click(),
    'What should it be called? flab chat',
    page,
  )
})

test('a number is what was typed, and a press right after typing elsewhere counts', async ({
  page,
  create,
}) => {
  const count = {
    show: 'form',
    label: 'Copies',
    fields: [{ name: 'n', label: 'How many', type: 'number' }],
  }
  await ask(page, create, fence(count))
  const form = drawn(page, count.label)
  const number = form.getByRole('textbox', { name: 'How many' })
  const put = form.getByRole('button', { name: 'Put into the field' })
  await expect(number).toHaveAttribute('inputmode', 'decimal')
  // For 5 seconds after somebody sent something, Flab takes the keyboard back from any tool. `fill`
  // is no click, so what it writes would go into Flab's field.
  await page.waitForTimeout(5_500)
  await number.fill('0x10')
  await expect(async () => {
    await put.click()
    await expect(form).toContainText('Write a number, such as 2.5.', { timeout: 700 })
  }).toPass({ intervals: [700], timeout: 20_000 })
  await expect(field(page)).toHaveValue('')
  // More digits than a number of the program can hold.
  await number.fill('9007199254740993')
  // Right after keys in Flab's own field, what the tool does without a press is refused, and says why.
  // As above, what just appeared can't be pressed for a moment.
  await expect(async () => {
    await field(page).pressSequentially('a')
    await field(page).press('Backspace')
    await put.evaluate((button) => (button as HTMLElement).click())
    await expect(form.locator('[role=status]').last()).toContainText(
      'Right after you typed or sent something, that takes a few seconds.',
      { timeout: 700 },
    )
  }).toPass({ intervals: [700], timeout: 20_000 })
  await expect(field(page)).toHaveValue('')
  // A person's press counts at once.
  await field(page).pressSequentially('a')
  await field(page).press('Backspace')
  await put.click()
  await expect(field(page)).toHaveValue('Copies\n- How many: 9007199254740993')
})

test.describe('with a finger', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

  test('only what was pressed is marked, and what moved under the finger waits', async ({
    page,
    create,
  }) => {
    await ask(page, create, fence(choice), 'Good.')
    const say = option(page, /flab say/)
    const chat = option(page, /flab chat/)
    await expect(say).toBeVisible()
    const look = (button: typeof say) =>
      button.evaluate((element) => {
        const { borderColor, backgroundColor, boxShadow } = getComputedStyle(element)
        return `${borderColor} ${backgroundColor} ${boxShadow}`
      })
    const plain = await look(say)
    // A press on the other one in the same moment in which the first is marked.
    await talk(page)
      .locator('body')
      .evaluate((body) => {
        new MutationObserver((_, observer) => {
          const [first, second] = body.querySelectorAll<HTMLButtonElement>('button.flab-option')
          if (first?.getAttribute('aria-pressed') !== 'true') return
          observer.disconnect()
          second?.click()
        }).observe(body, { attributes: true, subtree: true })
      })
    await pressFor(() => chat.tap(), 'What should it be called? flab chat', page)
    await expect(chat).toHaveAttribute('aria-pressed', 'true')
    await expect(chat).toContainText('Put into the field')
    await expect(say).toHaveAttribute('aria-pressed', 'false')
    await expect(called(page).locator('[role=status]')).toHaveText(
      'It is in the field below. Nothing is sent yet.',
    )
    // The pointer stays over the other one, which doesn't make it look chosen.
    await say.hover()
    expect(await look(say)).toBe(plain)
    expect(await look(chat)).not.toBe(plain)
    await pressFor(() => say.tap(), 'What should it be called? flab say', page)
    await expect(say).toHaveAttribute('aria-pressed', 'true')
    await expect(chat).toHaveAttribute('aria-pressed', 'false')
    await expect(chat).not.toContainText('Put into the field')
    await click(page, 'Send')
    await expect(called(page).getByRole('button')).toHaveCount(0)
    await expect(called(page)).not.toContainText('Put into the field')
  })
})

test('another option pressed before “Send” is confirmed takes nothing and loses nothing', async ({
  page,
  create,
}) => {
  const go = {
    show: 'choice',
    label: 'Go on?',
    options: [{ title: 'Yes' }, { title: 'Yes, but wait' }],
  }
  await ask(page, create, fence(go), 'Good.')
  const yes = drawn(page, go.label).getByRole('button', { name: 'Yes', exact: true })
  const waits = drawn(page, go.label).getByRole('button', { name: 'Yes, but wait' })
  await pressFor(() => yes.click(), 'Go on? Yes', page)
  // The message is on its way, and Flab hasn't heard that it arrived.
  let arrive = () => {}
  const held = new Promise<void>((resolve) => {
    arrive = resolve
  })
  await page.route('**/api/conversations/*/messages', async (route) => {
    await held
    await route.continue()
  })
  await click(page, 'Send')
  await pressFor(() => waits.click(), 'Go on? Yes, but wait', page)
  arrive()
  await expect(answers(page)).toHaveCount(2)
  await expect(field(page)).toHaveValue('Go on? Yes, but wait')
})
