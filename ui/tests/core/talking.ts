/** Conversations for the tests and the pictures: what an engine does, and what a person sees. */
import { expect, type Locator, type Page } from '@playwright/test'
import { command, pressToOpen, slot, tool } from '../flab.ts'
import type { Bench, Step } from './bench.ts'

/** The tool that shows what was said. */
export const talk = (page: Page, title = 'Conversation') => tool(page, title)
/** The words of a message, without its row of time and buttons. */
export const wordsOf = (message: Locator) => message.locator('.flab-words')
/** Flab's own part below it. */
export const strip = (page: Page, title = 'Conversation') =>
  slot(page, title).getByRole('region', { name: 'Write to the engine' })
export const field = (page: Page) =>
  strip(page).getByRole('textbox', { name: /^(First m|M)essage$/ })
export const press = (page: Page, name: string | RegExp) =>
  strip(page).getByRole('button', { name, exact: typeof name === 'string' })
export const status = (page: Page) => strip(page).locator('.status')

/** The engine and the model, in the field, and the list that opens there. */
export const choice = (page: Page) => press(page, /^Engine and model: /)
/** What the field says of a mode if the engine doesn't say how much it asks in it. */
export const silent = (name: string) => `Unknown how much it asks (its mode “${name}”)`
/** The button at the message that waits, which names the mode in which it goes. */
export const sendsIn = /^Send (it|both|all \d+) in “/
export const menu = (page: Page) => strip(page).getByRole('dialog', { name: 'Engine and model' })

export async function openChoice(page: Page) {
  await expect(choice(page)).not.toHaveAttribute('aria-disabled', 'true')
  await pressToOpen(choice(page), menu(page))
}

/** How much the engine asks, beside them, and the modes that open there. */
export const modeButton = (page: Page) => press(page, /^Mode: /)
export const modes = (page: Page) => strip(page).getByRole('dialog', { name: 'Mode', exact: true })
/** One of them, by the name that the engine gives it. */
export const modeRow = (page: Page, name: string) =>
  modes(page)
    .getByRole('menuitemradio')
    .filter({ has: page.locator('.name').getByText(name, { exact: true }) })
/** The one that counts. */
export const chosenMode = (page: Page) =>
  modes(page).getByRole('menuitemradio', { checked: true }).locator('.name')

export const openModes = (page: Page) => pressToOpen(modeButton(page), modes(page))

export async function chooseMode(page: Page, name: string) {
  await openModes(page)
  await modeRow(page, name).click()
  await expect(modes(page)).toHaveCount(0)
}

/**
 * Lets the scripted engine ask the person, as its own settings have it. A new conversation begins with
 * full access, in which Flab would say yes before anybody sees the question. Before the engine was
 * heard, the list has no name for that mode.
 */
export async function letItAsk(page: Page, inside = strip(page)) {
  const list = inside.getByRole('dialog', { name: 'Mode', exact: true })
  await pressToOpen(inside.getByRole('button', { name: /^Mode: / }), list)
  const names = page.locator('.name').getByText(/^(As in its settings|build)$/)
  await list.getByRole('menuitemradio').filter({ has: names }).click()
  await expect(list).toHaveCount(0)
}

/** Before the first message. */
export async function chooseEngine(page: Page, name: string) {
  await openChoice(page)
  await menu(page).getByRole('radio', { name }).check()
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
}

export async function openTalk(page: Page, bench: Bench) {
  await bench.open(page)
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
}

/** The list of them, beside the conversation in Work. On a phone, it is behind the arrow. */
export async function openList(page: Page) {
  const list = slot(page, 'Conversations')
  const arrow = slot(page, 'Conversation').getByRole('button', { name: 'All conversations' })
  // The first conversation brings it, a moment later.
  await expect(list.or(arrow).filter({ visible: true }).first()).toBeVisible()
  if (!(await list.isVisible())) await arrow.click()
  await expect(list).toBeVisible()
  return list
}

/** The button that opens one, and not one of those that do something with it. */
export const rowOf = (page: Page, title: string | RegExp) =>
  slot(page, 'Conversations').getByRole('button', { name: title }).and(page.locator('[data-id]'))

/** Opens one that is there already, from the list. */
export async function choose(page: Page, title: string | RegExp) {
  await openList(page)
  const row = rowOf(page, title)
  await expect(row).toBeVisible()
  // On a phone, the conversation is in front of the list then.
  const isChosen = async () =>
    !(await row.isVisible()) || (await row.getAttribute('aria-current')) === 'true'
  // A press on a row that just moved counts for nothing, so a person presses again.
  await expect(async () => {
    if (await row.isVisible()) await row.click()
    await expect.poll(isChosen, { timeout: 700 }).toBe(true)
  }).toPass()
  await expect(talk(page).getByRole('main')).toBeVisible()
}

/** Opens where a new one works, or what it is about, and gives what is in it. */
export async function openWhere(page: Page, name: 'Where it works' | 'About' = 'Where it works') {
  const button = press(page, new RegExp(`^${name}: `))
  const choices = strip(page).getByRole('dialog', {
    name: name === 'About' ? 'What it is about' : name,
  })
  await pressToOpen(button, choices)
  return choices
}

/** A press on one of them has chosen, and closes them. */
export async function chooseAbout(page: Page, title: string | RegExp) {
  const choices = await openWhere(page, 'About')
  await choices.getByRole('radio', { name: title }).click()
  await expect(choices).toHaveCount(0)
}

/** This one stays open, because there is more to choose in it. */
export async function choosePlace(page: Page, title: string | RegExp) {
  const choices = await openWhere(page)
  await choices.getByRole('radio', { name: title }).check()
  await page.keyboard.press('Escape')
  await expect(choices).toHaveCount(0)
}

/** Presses something in the menu of the conversation. */
export async function more(page: Page, name: string | RegExp, title = 'Conversation') {
  const here = slot(page, title)
  const menu = here.getByRole('dialog', { name: 'More about this conversation' })
  await pressToOpen(here.getByRole('button', { name: 'More about this conversation' }), menu)
  await menu.getByRole('button', { name }).click()
}

/** The work item that it goes on, among what there is to know about the conversation. */
export async function worksOn(page: Page, title: string) {
  await more(page, 'About this conversation')
  const facts = page.getByRole('dialog', { name: 'About this conversation' })
  await expect(facts.getByRole('button', { name: `${title} Open the work item` })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(facts).toHaveCount(0)
}

/** Only for the first moment in which nothing can be pressed. A person needs longer than that. */
export async function click(page: Page, name: string | RegExp) {
  const button = press(page, name)
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await button.click()
}

export async function write(page: Page, text: string) {
  await field(page).fill(text)
  await click(page, 'Send')
}

export type Talks = [title: string, turn: Step[], state: string][]

/** One after the other, each with a first turn of its own, and then the turns of `after`. */
export async function talks(bench: Bench, all: Talks, product?: string, after: Step[][] = []) {
  const ids: string[] = []
  for (const [title, turn, state] of all) {
    bench.changeSettings({ engines: { opencode: bench.engine(title, [turn, ...after]) } })
    const id = await bench.talk(title, product)
    ids.push(id)
    const now = async () =>
      (await bench.flab('conversations')).conversations.find(
        (one: { ref: { id: string } }) => one.ref.id === id,
      )?.state
    await expect.poll(now).toBe(state)
  }
  return ids
}

/**
 * Waits until the engine of the only conversation asks something. Before that, Flab makes the copy
 * and starts the engine, which takes a while on a busy computer.
 */
export async function asked(bench: Bench) {
  const state = async () => {
    const [first] = (await bench.flab('conversations')).conversations
    return first && (await bench.flab('show', first.ref.id)).state
  }
  await expect.poll(state, { timeout: 30_000 }).toBe('asking')
}

/**
 * Waits until the only conversation has ended this many turns. After the first one, the page can't
 * say it: right after "Send" it still shows the state from before.
 */
export async function ended(bench: Bench, turns: number) {
  const state = async () => {
    const [first] = (await bench.flab('conversations')).conversations
    // The first one may not be made yet.
    if (!first) return
    const { state, turn, waiting = [] } = await bench.flab('show', first.ref.id)
    return { state, turn, waiting: waiting.length }
  }
  await expect.poll(state, { timeout: 30_000 }).toEqual({ state: 'ready', turn: turns, waiting: 0 })
}

/** An engine names its own folder whole, as `cwd`. A `workdir` can be from there on. */
export const asks = (command: string, folder = '/copy', name: 'cwd' | 'workdir' = 'cwd'): Step => ({
  request: {
    toolCallId: '1',
    name: 'shell',
    kind: 'execute',
    title: 'Run the tests',
    locations: [{ path: folder }],
    rawInput: { command, [name]: folder },
  },
})

/** A tool call that has ended. `run` prints into the engine's own answers, so it has no output. */
export const ran = (
  id: string,
  title: string,
  output: string,
  exit = 0,
  sessionId = 's1',
): Step => ({
  send: [
    'session/update',
    {
      sessionId,
      update: {
        sessionUpdate: 'tool_call',
        toolCallId: id,
        title,
        kind: 'execute',
        status: exit === 0 ? 'completed' : 'failed',
        rawOutput: { output, metadata: { exit } },
      },
    },
  ],
})

/** Scrolls through a card with the wheel, until all of it was in sight and every answer counts. */
export async function readAll(page: Page) {
  const card = strip(page).getByRole('article')
  await card.hover({ position: { x: 20, y: 5 } })
  await expect(async () => {
    await page.mouse.wheel(0, 40)
    await expect(card.locator('.answers [aria-disabled="true"]')).toHaveCount(0, { timeout: 100 })
  }).toPass({ intervals: [50], timeout: 30_000 })
}

/** An engine that starts while `go` is there, and ends by itself if a test fails before that. */
export function gated(bench: Bench, command: string[]) {
  const wait = `for i in $(seq 3000); do test -e '${bench.path('go')}' && break; sleep 0.02; done; exec "$0" "$@"`
  bench.changeSettings({
    engines: { opencode: ['sh', '-c', wait, ...command] },
  })
  bench.let('go')
}

/**
 * The word for a press in a tool comes this late over the port of Flab's script, as on a busy computer.
 * So the keyboard has to stay in the tool without it. Call it before the page opens.
 */
export const portIsLate = (page: Page) =>
  page.addInitScript(() => {
    if (window !== top) return
    const own = Object.getOwnPropertyDescriptor(MessagePort.prototype, 'onmessage')
    Object.defineProperty(MessagePort.prototype, 'onmessage', {
      ...own,
      set(hear: (event: MessageEvent) => void) {
        own?.set?.call(this, (event: MessageEvent) => {
          const isPress = Array.isArray(event.data) && event.data[2] === true
          if (isPress) setTimeout(() => hear.call(this, event), 60)
          else hear.call(this, event)
        })
      },
    })
  })

/**
 * What Flab's script tells the window about a press in a tool comes this late. In Chromium that is some
 * milliseconds after the keyboard went there, and more on a busy computer. Call it before the page opens.
 */
export const wordIsLate = (page: Page, by: number) =>
  page.addInitScript((by) => {
    if (window !== top) return
    const late = new WeakSet<Event>()
    addEventListener(
      'message',
      (event) => {
        const { data, source } = event
        // The secret, when the page told it, and when the press was.
        const isPress = Array.isArray(data) && data.length === 3 && typeof data[2] === 'number'
        if (!isPress || late.has(event)) return
        event.stopImmediatePropagation()
        const again = new MessageEvent('message', { data, source })
        late.add(again)
        setTimeout(() => dispatchEvent(again), by)
      },
      true,
    )
  }, by)
