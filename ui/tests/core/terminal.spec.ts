/** The terminal below a conversation: a real shell in a temporary folder, and what a person does with it. */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, openRaw, resize } from '../flab.ts'
import { fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { field, talk } from './talking.ts'
import { begin, button, keys, pane, rows, run, show, still, tabs } from './terminal.ts'

const hide = 'Control+`'
const inFrame = (page: Page) =>
  expect
    .poll(() => page.evaluate(() => document.activeElement?.shadowRoot?.activeElement?.tagName))
    .toBe('IFRAME')

test('a shell in the folder of the conversation, typed into and read, also after a reload', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const wrong: string[] = []
  const asked: string[] = []
  page.on('console', (message) => {
    // WebKit says as an error that it doesn’t know one word of how the page fits a phone.
    if (message.type() === 'error' && !message.text().includes('"interactive-widget"'))
      wrong.push(message.text())
  })
  page.on('request', (request) => asked.push(new URL(request.url()).pathname))
  await begin(page, bench)
  const library = () => asked.filter((path) => /terminal-screen/.test(path))
  expect(library()).toEqual([])
  await show(page)
  expect(library().length).toBeGreaterThan(0)
  await expect(button(page)).toHaveAttribute('aria-pressed', 'true')
  await run(page, 'echo "in $(pwd)"; echo äö€-$((1 + 1))')
  await expect(rows(page)).toContainText(`in ${bench.data}`)
  await expect(rows(page)).toContainText('äö€-2')
  // All of a fast line, in its order.
  const long = 'abcdefghijklmnopqrstuvwxyz0123456789'.repeat(3)
  await run(page, `echo ${long} | wc -c`)
  await expect(rows(page)).toContainText(String(long.length + 1))
  await run(page, 'KEPT=yes; echo kept')
  await expect(rows(page)).toContainText('echo keptkept')
  await page.reload()
  // It is where it was, and nobody took the keyboard.
  await expect(rows(page)).toContainText('KEPT=yes')
  await expect(keys(page)).not.toBeFocused()
  await keys(page).focus()
  await run(page, 'echo "kept: $KEPT"')
  await expect(rows(page)).toContainText('kept: yes')
  expect(wrong).toEqual([])
})

test('what a program asked before a reload is not answered into the shell again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await show(page)
  // It asks where the cursor is, and shows the answer without its first letter.
  await run(
    page,
    `stty -echo -icanon min 1; printf '\\033[6n'; dd bs=1 count=6 2>/dev/null | tr '\\033' E; stty sane; echo " told"`,
  )
  await expect(rows(page)).toContainText(/E\[\d+;\d+R\s* told/)
  await page.reload()
  await expect(rows(page)).toContainText(' told')
  await keys(page).focus()
  await run(page, 'echo clean')
  await expect(rows(page)).toContainText(/\$ echo clean\s*clean/)
})

test('one key and one button show and hide it, and the shell goes on', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await field(page).focus()
  await page.keyboard.press(hide)
  await expect(rows(page)).toContainText('$')
  await expect(keys(page)).toBeFocused()
  await run(page, 'A=1')
  await page.keyboard.press(hide)
  await expect(pane(page)).toBeHidden()
  await expect(field(page)).toBeFocused()
  await expect(button(page)).toHaveAccessibleName('Terminal, 1 open')
  // Also from inside the conversation, which is a tool of Flab's own.
  await talk(page).getByRole('main').click()
  await inFrame(page)
  await page.keyboard.press(hide)
  await expect(keys(page)).toBeFocused()
  await run(page, 'echo "a is $A"')
  await expect(rows(page)).toContainText('a is 1')
  await button(page).click()
  await expect(field(page)).toBeFocused()
  await command(page, 'Show or hide the terminal')
  await expect(keys(page)).toBeFocused()
  // No other key of Flab's page works while somebody types there, and the letters stay in order.
  await page.keyboard.press('Control+c')
  await run(page, 'echo /one ?two')
  await expect(rows(page)).toContainText(/\s\/one \?two/)
  await pane(page).getByRole('button', { name: 'Hide the terminal' }).click()
  await expect(field(page)).toBeFocused()
})

test('its height is dragged or moved by key, and kept', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await show(page)
  const height = async () => (await pane(page).boundingBox())?.height ?? 0
  const before = await height()
  const edge = pane(page).getByRole('separator', { name: 'Height of the terminal' })
  const { x, y, width } = (await edge.boundingBox()) ?? { x: 0, y: 0, width: 0 }
  await page.mouse.move(x + width / 2, y + 5)
  await page.mouse.down()
  await page.mouse.move(x + width / 2, y - 75, { steps: 4 })
  await page.mouse.up()
  await expect.poll(height).toBe(before + 80)
  await edge.focus()
  await page.keyboard.press('ArrowDown')
  await expect.poll(height).toBe(before + 56)
  // The shell knows of it.
  await keys(page).focus()
  await run(page, 'sleep 1; echo "is $(stty size)"')
  const lines = await pane(page).locator('[data-front] .xterm-rows > div').count()
  await expect(rows(page)).toContainText(new RegExp(`is ${lines} \\d+`))
  await page.reload()
  await expect.poll(height).toBe(before + 56)
})

test('several are small tabs, and another window learns of them', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await show(page)
  await run(page, 'echo first-one')
  await expect(tabs(page)).toHaveCount(0)
  await pane(page).getByRole('button', { name: 'New terminal' }).click()
  await expect(tabs(page)).toHaveCount(2)
  await expect(rows(page)).not.toContainText('first-one')
  await expect(rows(page)).toContainText('$')
  await expect(keys(page)).toBeFocused()
  await expect(tabs(page)).toHaveText(['sh 1', 'sh 2'])
  await run(page, 'echo second-one')
  await expect(rows(page)).toContainText('second-one')
  await tabs(page).first().click()
  await expect(rows(page)).toContainText('first-one')
  await expect(keys(page)).toBeFocused()
  await tabs(page).first().focus()
  await page.keyboard.press('ArrowRight')
  await expect(tabs(page).last()).toBeFocused()
  await expect(rows(page)).toContainText('second-one')

  const other = await context.newPage()
  await other.goto(page.url())
  await expect(button(other)).toHaveAccessibleName('Terminal, 2 open')
  await show(other)
  await expect(rows(other)).toContainText('second-one')
  await pane(other).getByRole('button', { name: 'New terminal' }).click()
  await expect(tabs(other)).toHaveCount(3)
  await page.bringToFront()
  await page.evaluate(() => dispatchEvent(new Event('focus')))
  await expect(tabs(page)).toHaveCount(3)
  await other.close()

  // Who says exit is done with that one, and the last one takes the pane with it.
  for (const left of [2, 0]) {
    await keys(page).focus()
    await run(page, 'exit')
    await expect(tabs(page)).toHaveCount(left)
  }
  await expect(keys(page)).toBeFocused()
  await run(page, 'exit')
  await expect(pane(page)).toBeHidden()
  await expect(field(page)).toBeFocused()
})

test('closing says what still runs, in a line that goes on a press', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await show(page)
  // It looks away from the terminal, and ends by itself.
  const mark = bench.path('still-there')
  await run(page, `(trap '' HUP; exec </dev/null >/dev/null 2>&1; sleep 8; echo yes >${mark}) &`)
  await run(page, 'echo started-$((1 + 1))')
  await expect(rows(page)).toContainText('started-2')
  await pane(page).getByRole('button', { name: 'Close this terminal' }).click()
  await expect(pane(page)).toBeHidden()
  await expect(still(page)).toContainText(/^\s*Still running: .*\(\d+\)/)
  await expect(still(page)).toContainText('Flab leaves')
  await still(page).getByRole('button').click()
  await expect(still(page)).toHaveCount(0)
  await expect
    .poll(() => existsSync(mark) && readFileSync(mark, 'utf8'), { timeout: 20_000 })
    .toBe('yes\n')
})

test('a program that prints without an end leaves the field as quick as before', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await show(page)
  await run(page, 'while :; do echo "a line of text that goes on and on"; done')
  await expect(rows(page)).toContainText('goes on and on')
  await field(page).focus()
  const text = 'Nobody waits for the letters of a message.'
  const began = Date.now()
  await page.keyboard.type(text)
  await expect(field(page)).toHaveValue(text)
  const took = Date.now() - began
  test.info().annotations.push({ type: 'typing', description: `${took} ms` })
  expect(took).toBeLessThan(6_000)
  // And the shell still hears that it is enough.
  await keys(page).focus()
  const stopped = Date.now()
  await page.keyboard.press('Control+c')
  await run(page, 'echo over-$((1 + 1))')
  await expect(rows(page)).toContainText('over-2', { timeout: 20_000 })
  const late = `${Date.now() - stopped} ms`
  test.info().annotations.push({ type: 'stopping', description: late })
})

test('it takes the colours and letters of the theme, also when that changes', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await page.emulateMedia({ colorScheme: 'light' })
  await begin(page, bench)
  await show(page)
  await run(page, `printf '\\033[31mred\\033[0m\\n'`)
  const look = () =>
    rows(page).evaluate((rows) => {
      const red = [...rows.querySelectorAll('span')].find((one) => one.textContent === 'red')
      const body = getComputedStyle(document.body)
      const probe = document.createElement('i')
      document.body.append(probe)
      const of = (name: string) => {
        probe.style.color = `var(${name})`
        return getComputedStyle(probe).color
      }
      const wanted = [of('--flab-text'), of('--flab-bad-text')]
      probe.remove()
      const is = [getComputedStyle(rows).color, red && getComputedStyle(red).color]
      return {
        same: String(is) === String(wanted),
        text: is[0],
        font: getComputedStyle(rows).fontFamily,
        body: body.color,
      }
    })
  await expect.poll(async () => (await look()).same).toBe(true)
  const before = await look()
  expect(before.font).toContain('Mono')
  await page.emulateMedia({ colorScheme: 'dark' })
  await expect.poll(async () => (await look()).text).not.toBe(before.text)
  await expect.poll(async () => (await look()).same).toBe(true)
})

test('on a phone it has all of the view, with a way back and the keys a phone lacks', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  await resize(page, { width: 390, height: 844 })
  await show(page)
  await expect.poll(() => pane(page).boundingBox()).toEqual({ x: 0, y: 0, width: 390, height: 844 })
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await page.keyboard.type('sleep 60')
  await page.keyboard.press('Enter')
  await pane(page).getByRole('button', { name: 'Control and C' }).click()
  await expect(rows(page)).toContainText('^C')
  await expect(keys(page)).toBeFocused()
  await pane(page).getByRole('button', { name: 'Up', exact: true }).click()
  await pane(page).getByRole('button', { name: 'Back to the conversation' }).click()
  await expect(pane(page)).toBeHidden()
  await expect(button(page)).toBeFocused()
})

test('Ctrl+C copies what is selected and stops a program otherwise, and a paste asks nothing', async ({
  page,
  context,
  create,
  browserName,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  // WebKit knows no permission to write, and lets a page do it.
  const may = browserName === 'webkit' ? [] : ['clipboard-write']
  await context.grantPermissions(['clipboard-read', ...may])
  await begin(page, bench)
  await show(page)
  await run(page, 'echo copied-word')
  const word = rows(page).locator('> div', { hasText: /^copied-word/ })
  await expect(word).toBeVisible()
  const box = (await word.boundingBox()) ?? { x: 0, y: 0, height: 0 }
  await page.mouse.dblclick(box.x + 10, box.y + box.height / 2)
  await page.keyboard.press('Control+c')
  await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toMatch(/^copied/)
  await expect(rows(page)).not.toContainText('^C')
  // The program runs before it is stopped.
  await run(page, 'echo going; sleep 60')
  await expect(rows(page).locator('> div', { hasText: /^going/ })).toBeVisible()
  await page.keyboard.press('Control+c')
  await expect(rows(page)).toContainText('^C')
  // A program that asked for it can tell that it was pasted. It has asked once it says so.
  await run(page, `printf '\\033[?2004h'; echo asked; cat -v`)
  await expect(rows(page).locator('> div', { hasText: /^asked/ })).toBeVisible()
  await page.evaluate(() => navigator.clipboard.writeText('one\ntwo'))
  await page.keyboard.press('Control+Shift+v')
  await expect(rows(page)).toContainText('^[[200~one')
  await expect(rows(page)).toContainText('two')
})

test('an address in it opens as one in a command does', async ({ page, context, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await context.route('https://example.com/**', (route) => route.fulfill({ body: 'there' }))
  await begin(page, bench)
  await show(page)
  await run(page, 'clear; echo https://example.com/a/page.')
  const line = rows(page).locator('> div', { hasText: /^https:/ })
  await expect(line).toBeVisible()
  const box = (await line.boundingBox()) ?? { x: 0, y: 0, height: 0 }
  const at = [box.x + 60, box.y + box.height / 2] as const
  const opens = context.waitForEvent('page')
  await page.mouse.move(at[0] + 4, at[1])
  await page.mouse.move(...at, { steps: 3 })
  await page.mouse.click(...at)
  const opened = await opens
  await opened.waitForURL('https://example.com/a/page')
  expect(await opened.evaluate(() => opener)).toBeNull()
})

test('a tool that Flab didn’t make can’t show it, read it or type into it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  await begin(page, bench)
  const output = page.waitForRequest(/\/api\/terminals\/[^/]+\/output/)
  await show(page)
  await run(page, 'echo mine')
  const [first] = (await bench.flab('conversations')).conversations
  const paths = [
    new URL((await output).url()).pathname,
    `/api/conversations/${first.ref.id}/terminals`,
  ]
  const raw = await openRaw(page)
  // Its own key does nothing, and neither does the message that Flab's own tools send for it.
  await raw.locator('body').click()
  await page.keyboard.press(hide)
  await raw.evaluate(() => {
    const { port } = window as unknown as { port: MessagePort }
    port.postMessage({ type: 'terminal' })
  })
  const reached = await raw.evaluate(
    (addresses) =>
      Promise.all(
        addresses.map((address) =>
          fetch(address).then(
            ({ status }) => String(status),
            () => 'refused',
          ),
        ),
      ),
    paths.map((path) => new URL(path, page.url()).href),
  )
  expect(reached.every((one) => one === 'refused' || one === '403')).toBe(true)
  await page.waitForTimeout(500)
  await expect(button(page)).toHaveAttribute('aria-pressed', 'true')
  // And one that takes the keyboard by itself doesn't get what somebody types into the shell.
  await raw.evaluate(() => {
    document.body.appendChild(document.createElement('textarea')).id = 'thief'
  })
  await pane(page).locator('[data-front] .xterm-screen').click()
  await expect(keys(page)).toBeFocused()
  await page.keyboard.type('echo secret-')
  await raw.evaluate(() => document.getElementById('thief')?.focus())
  await expect(keys(page)).toBeFocused()
  await run(page, '$((40 + 2))')
  await expect(rows(page)).toContainText('secret-42')
  await expect(raw.locator('#thief')).toHaveValue('')
})
