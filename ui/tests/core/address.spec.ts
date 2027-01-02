/** Each conversation has an address: it is there again after a reload, and back and forward lead through them. */
import type { Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { expectReadable, fits, frameOf, sticksOut } from '../look.ts'
import { counter } from './asking.ts'
import { expect, saved, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { endedTurns, idOfMaking, madeTool, openMaking, send, shows, wish } from './making.ts'
import { asks, choose, field, more, press, rowOf, strip, talk, write } from './talking.ts'

const done = (times: number): Turns => Array.from({ length: times }, () => [{ say: 'Done' }])
const hash = (page: Page) => new URL(page.url()).hash
const heading = (page: Page, name: string) =>
  slot(page, 'Conversation').getByRole('heading', { name, exact: true })
const to = (page: Page, place: string) => page.goto(new URL(`/#${place}`, page.url()).href)
const gone = (page: Page) =>
  expect(strip(page)).toContainText('This conversation isn’t there any more.')

/** Each has its title before the next one is begun. */
async function begin(bench: Bench, ...messages: string[]) {
  const ids: string[] = []
  for (const message of messages) ids.push(await bench.talk(message))
  const titles = async () =>
    (await bench.flab('conversations')).conversations.map(({ title }: { title: string }) => title)
  await expect.poll(titles).toEqual(expect.arrayContaining(messages))
  return ids as [string, string]
}

for (const [width, height] of [
  [390, 844],
  [1440, 900],
] as const)
  test.describe(`${width} wide`, () => {
    test.use({ viewport: { width, height } })

    test('a reload, back, forward and another window show the conversation, and no text is lost', async ({
      page,
      create,
    }) => {
      const bench = await create({ talk: done(4) })
      await bench.serve()
      const [walrus, lions] = await begin(bench, 'Count the walruses', 'Feed the lions')
      await bench.open(page)
      await command(page, 'Go to Work')
      await choose(page, /^Feed the lions/)
      // Only its id is in it, and nothing of what was said.
      await expect.poll(() => hash(page)).toBe(`#work/conversation/${lions}`)
      await field(page).fill('And the tigers')
      await choose(page, /^Count the walruses/)
      await expect.poll(() => hash(page)).toBe(`#work/conversation/${walrus}`)
      await more(page, 'New conversation')
      await expect.poll(() => hash(page)).toBe('#work')
      await field(page).fill('Something quite new')

      await page.goBack()
      await expect(heading(page, 'Count the walruses')).toBeVisible()
      await expect.poll(() => hash(page)).toBe(`#work/conversation/${walrus}`)
      await page.goBack()
      await expect(heading(page, 'Feed the lions')).toBeVisible()
      await expect(field(page)).toHaveValue('And the tigers')
      await page.goForward()
      await expect(heading(page, 'Count the walruses')).toBeVisible()
      await page.goForward()
      await expect.poll(() => hash(page)).toBe('#work')
      // On a phone, the list is in front where no conversation is open.
      if (width < 760 && !(await field(page).isVisible()))
        await page.getByRole('button', { name: 'New', exact: true }).click()
      await expect(field(page)).toHaveValue('Something quite new')
      await page.goBack()
      await expect(heading(page, 'Count the walruses')).toBeVisible()

      await saved(page)
      await page.reload()
      await expect(heading(page, 'Count the walruses')).toBeVisible()
      await expect(talk(page).getByText('Done')).toBeVisible()
      expect(hash(page)).toBe(`#work/conversation/${walrus}`)
      // The browser still knows the way after that.
      await page.goBack()
      await expect(heading(page, 'Feed the lions')).toBeVisible()

      const other = await page.context().newPage()
      await other.setViewportSize({ width, height })
      await other.goto(new URL(`/#work/conversation/${walrus}`, page.url()).href)
      await expect(heading(other, 'Count the walruses')).toBeVisible()
      await expect(heading(page, 'Feed the lions')).toBeVisible()
      expect(await sticksOut(other)).toEqual(fits)
    })

    test('an address that leads nowhere says so, and one gets on from there', async ({
      page,
      create,
    }) => {
      const bench = await create({ talk: done(1) })
      const { url } = await bench.serve()
      const [lions] = await begin(bench, 'Feed the lions')
      await bench.open(page)
      const asked: string[] = []
      page.on('request', (request) => asked.push(request.url()))
      const markup = '<img src=x onerror="document.title=1">'
      for (const id of ['zzzzzzzz', markup, '../../settings', '..', 'new']) {
        await to(page, `work/conversation/${encodeURIComponent(id)}`)
        await gone(page)
        await expect(strip(page)).toContainText('it may be mistyped or from another Flab')
        await expect(page.locator('img[src="x"]')).toHaveCount(0)
        await expectReadable(page)
        expect(await sticksOut(page)).toEqual(fits)
        await to(page, 'today')
        await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
      }
      expect(asked.filter((one) => one.startsWith(`${url}/api/settings`))).toEqual([])
      await to(page, 'work/conversation/zzzzzzzz')
      await press(page, 'See all of them').click()
      await expect(strip(page)).not.toContainText('This conversation isn’t there any more.')
      await expect.poll(() => hash(page)).toBe('#work')
      await choose(page, /^Feed the lions/)

      // What isn't the address of a conversation at all.
      for (const rest of ['conversation', 'conversation/', 'nonsense/x', 'there/fl', '%E0%A4%A']) {
        await to(page, 'today')
        await to(page, `work/${rest}`)
        await expect(page.getByText('This address leads to nothing in “Work”.')).toBeVisible()
        await expect(heading(page, 'Feed the lions')).toBeVisible()
        await expect.poll(() => hash(page)).toBe(`#work/conversation/${lions}`)
      }
      // The workspace was removed, and the conversation is still there.
      await to(page, 'today')
      await to(page, `no-more/conversation/${lions}`)
      await expect(page.getByText('There is no workspace “no-more”.')).toBeVisible()
      await expect(heading(page, 'Feed the lions')).toBeVisible()
      // A part that Flab doesn't know yet takes nothing away.
      await to(page, 'today')
      await to(page, `work/conversation/${lions}/turn/3`)
      await expect(heading(page, 'Feed the lions')).toBeVisible()
    })

    test('a conversation that makes a tool is in Tools, also by its address', async ({
      page,
      create,
    }) => {
      const bench = await create({ maker: [[shows('counter', counter), { say: 'It counts.' }]] })
      await bench.serve(undefined, [])
      await bench.open(page)
      await openMaking(page)
      await send(page, 'Count something for me')
      const id = await idOfMaking(page)
      await endedTurns(bench, id, 1)
      await to(page, 'today')
      await to(page, `work/conversation/${id}`)
      await expect.poll(() => hash(page)).toBe(`#tools/make/${id}`)
      await expect(wish(page)).toBeVisible()
      // The address before it was no step, so back doesn't lead here again.
      await page.goBack()
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
      if (width > 760) {
        await page.goForward()
        await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
      }
    })
  })

/**
 * What the page sends wherever somebody looks: questions that only need a body, when they last had a
 * conversation or the finished runs on the screen, and which conversation they look at now.
 */
const looking = [
  'here',
  'query',
  'agents/look',
  'connections/look',
  'automations/look',
  'stored/flab/opened',
  'stored/flab/finished',
  'looking',
].map((path) => `/api/${path}`)

test('opening an address only shows, and changes nothing', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('rm -r /copy'), 'answered']] })
  await bench.serve()
  const id = await bench.talk('Clean up')
  const state = () => bench.flab('show', id)
  await expect.poll(async () => (await state()).state).toBe('asking')
  await bench.open(page)
  await to(page, `work/conversation/${id}`)
  await field(page).fill('Not sent yet')
  await saved(page)
  await to(page, 'today')
  const before = await state()
  const sent: string[] = []
  page.on('request', (request) => {
    const { pathname } = new URL(request.url())
    if (request.method() !== 'GET' && !looking.includes(pathname)) sent.push(pathname)
  })
  for (const more of ['', '/allow/once', '/send', '?answer=once']) {
    await to(page, `work/conversation/${id}${more}`)
    if (!more.startsWith('?')) await expect(press(page, 'Allow once')).toBeVisible()
    await to(page, 'today')
  }
  await to(page, `work/conversation/${id}`)
  await page.reload()
  await expect(press(page, 'Allow once')).toBeVisible()
  await expect(field(page)).toHaveValue('Not sent yet')
  expect(await state()).toEqual(before)
  expect(sent).toEqual([])
})

test('an address with the name of another draft takes none away', async ({ page, create }) => {
  const bench = await create({ talk: done(1), maker: done(1) })
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'New conversation')
  await field(page).fill('My long first message')
  await saved(page)
  for (const place of ['work/conversation/new', 'tools/make/new', 'work/conversation/there']) {
    await to(page, place)
    // Work stays in the page behind Tools, and says the same.
    const said = page.getByText('This conversation isn’t there any more.')
    await expect(said.filter({ visible: true })).toHaveCount(1)
  }
  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('My long first message')
  await page.reload()
  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('My long first message')
})

test('an address with the name of a new tool takes its draft away neither', async ({
  page,
  create,
}) => {
  const bench = await create({ maker: done(1) })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await wish(page).fill('My long wish for a tool')
  await saved(page)
  // Each draft has a name in the browser, and one of a new tool has a space in it.
  for (const place of ['tools/make/new', 'tools/make/new%20tool', 'work/conversation/new%20tool']) {
    await to(page, place)
    const said = page.getByText('This conversation isn’t there any more.')
    await expect(said.filter({ visible: true })).toHaveCount(1)
  }
  await openMaking(page)
  await expect(wish(page)).toHaveValue('My long wish for a tool')
  await page.reload()
  await openMaking(page)
  await expect(wish(page)).toHaveValue('My long wish for a tool')
})

test('a first message makes no step of its own, and a closed panel opens for an address', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(1) })
  await bench.serve()
  await bench.open(page)
  await command(page, 'New conversation')
  await write(page, 'Count the walruses')
  await expect(heading(page, 'Count the walruses')).toBeVisible()
  await expect.poll(() => hash(page)).toMatch(/^#work\/conversation\/\w+$/)
  const address = hash(page).slice(1)
  await page.goBack()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')

  // Runs has no place for a conversation, so Work shows it.
  await to(page, address.replace('work', 'runs'))
  await expect(heading(page, 'Count the walruses')).toBeVisible()
  await expect.poll(() => hash(page)).toBe(`#${address}`)
  // The link to where one is adds no step.
  const steps = await page.evaluate(() => history.length)
  await page
    .getByRole('link', { name: /^\s*Work/ })
    .first()
    .click()
  expect(await page.evaluate(() => history.length)).toBe(steps)
  expect(hash(page)).toBe(`#${address}`)
})

const chooser = {
  'extension.yaml':
    'kind: tool\ntitle: Chooser\nselects: { conversation: flab/conversation }\nreads: [flab/conversation]\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
Object.assign(window, { flab: await connect() })
document.body.append('ready')
`,
}
const mine = `title: Mine
layout:
  columns:
    - width: 6
      panels:
        - { id: choose, tool: local/chooser }
    - width: 8
      panels:
        - { id: talk, tool: flab/conversation, inputs: { conversation: { follow: choose.conversation } } }
`

test('a tool can’t put text into the address, read it, or fill the way back', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(2) })
  for (const [file, text] of Object.entries(chooser))
    bench.write(`flab/tools/chooser/${file}`, text)
  bench.write('flab/workspaces/mine.yaml', mine)
  await bench.serve(undefined, [])
  const ids = await begin(bench, 'Count the walruses', 'Feed the lions')
  await bench.open(page)
  await to(page, 'mine')
  const frame = await frameOf(page, 'Chooser')
  await expect(frame.locator('body')).toHaveText('ready')
  const steps = await page.evaluate(() => history.length)
  const select = (id: string) =>
    frame.evaluate(
      (id) =>
        (
          window as unknown as { flab: { select(name: string, ref: object): Promise<void> } }
        ).flab.select('conversation', { connection: 'local', kind: 'flab/conversation', id }),
      id,
    )
  const seen: string[] = []
  page.on('framenavigated', (one) => one === page.mainFrame() && seen.push(one.url()))
  await select(ids[0])
  await expect.poll(() => hash(page)).toBe(`#mine/conversation/${ids[0]}`)
  await select('the password is walrus')
  await expect.poll(() => hash(page)).toBe('#mine')
  for (let at = 0; at < 12; at++) await select(ids[at % 2] as string)
  await expect.poll(() => hash(page)).toBe(`#mine/conversation/${ids[1]}`)
  expect(await page.evaluate(() => history.length)).toBe(steps)
  expect(seen.filter((url) => url.includes('password'))).toEqual([])

  const tried = await frame.evaluate(() => {
    const attempt = (what: () => unknown) => {
      try {
        return String(what())
      } catch (error) {
        return (error as Error).name
      }
    }
    return [
      attempt(() => (top as Window).location.hash),
      attempt(() => ((top as Window).location.hash = '#today')),
      document.referrer + location.href,
    ]
  })
  expect(tried.slice(0, 2)).toEqual(['SecurityError', 'SecurityError'])
  for (const id of ids) expect(tried[2]).not.toContain(id)
  expect(hash(page)).toBe(`#mine/conversation/${ids[1]}`)
})

test('what a person presses in a tool of theirs is a step', async ({ page, create }) => {
  const bench = await create({ talk: done(2) })
  bench.write('flab/tools/chooser/extension.yaml', chooser['extension.yaml'])
  bench.write(
    'flab/tools/chooser/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.watch(async (_, view) => {
  const all = await view.list('flab/conversation')
  document.body.replaceChildren(
    ...all.map(({ ref, title }) => {
      const button = document.createElement('button')
      button.textContent = title
      button.onclick = () => flab.select('conversation', ref)
      return button
    }),
  )
})
`,
  )
  bench.write('flab/workspaces/mine.yaml', mine)
  await bench.serve(undefined, [])
  await begin(bench, 'Count the walruses', 'Feed the lions')
  await bench.open(page)
  await to(page, 'mine')
  const frame = await frameOf(page, 'Chooser')
  const shown = (name: string) =>
    expect(slot(page, 'Conversation').getByRole('heading', { name })).toBeVisible()
  await frame.getByRole('button', { name: 'Count the walruses' }).click()
  await shown('Count the walruses')
  await expect.poll(() => hash(page)).toMatch(/^#mine\/conversation\//)
  // Later than any limit for a tool that chooses again and again.
  await page.waitForTimeout(1_200)
  await frame.getByRole('button', { name: 'Feed the lions' }).click()
  await shown('Feed the lions')
  await page.goBack()
  await shown('Count the walruses')
})

/** The browser says a moment later that it has another address, and the page can have work to do before. */
test('what the page writes never takes the place of an address that somebody just went to', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: done(1) })
  await bench.serve()
  // After so long, the page looks whether the address still names what is shown.
  await page.addInitScript(() => {
    const later = window.setTimeout
    const looks: (() => void)[] = []
    Object.assign(window, { looks })
    window.setTimeout = ((run: () => void, after?: number, ...rest: unknown[]) => {
      if (after === 200) looks.push(run)
      return later(run, after, ...rest)
    }) as typeof window.setTimeout
  })
  await bench.open(page)
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
  await expect.poll(() => hash(page)).toBe('#work')
  const after = await page.evaluate(() => {
    const { looks } = window as unknown as { looks: (() => void)[] }
    location.hash = 'tools/ask'
    for (const look of looks) look()
    return [looks.length > 0, location.hash]
  })
  expect(after).toEqual([true, '#tools/ask'])
  await expect(wish(page)).toBeVisible()
})

test('a conversation that is deleted says so at its address', async ({ page, context, create }) => {
  const bench = await create({ talk: done(2) })
  await bench.serve()
  const [walrus] = await begin(bench, 'Count the walruses', 'Feed the lions')
  await bench.open(page)
  await to(page, `work/conversation/${walrus}`)
  await expect(heading(page, 'Count the walruses')).toBeVisible()
  const address = page.url()
  const other = await context.newPage()
  await other.goto(address)
  await expect(heading(other, 'Count the walruses')).toBeVisible()
  await expect(strip(other)).toContainText('It’s your turn.')
  await command(page, 'Find or delete conversations')
  await page.getByRole('button', { name: 'Delete “Count the walruses”' }).click()
  const sure = page.getByRole('button', { name: 'Delete for good' })
  await expect(sure).not.toHaveAttribute('aria-disabled', 'true')
  await sure.click()
  await expect(page.getByRole('dialog', { name: 'All conversations' })).toContainText(
    'The conversation is deleted.',
  )
  await page.keyboard.press('Escape')
  // Also where it was open all the time.
  await gone(other)
  await expect(rowOf(page, /Count the walruses/)).toHaveCount(0)
  await page.goto(new URL('/#today', address).href)
  await page.goto(address)
  await gone(page)
  await choose(page, /^Feed the lions/)
})
