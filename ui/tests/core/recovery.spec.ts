/**
 * The recovery screen in a browser: how Flab's page leads there when something is broken, that it
 * can be used by keyboard and on a phone, and that a tool can't get to it. What the core refuses is
 * in `crates/flab/tests/runs/recovery.rs`.
 */
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'

const phone = { width: 390, height: 844 }
const desk = { width: 1360, height: 820 }

/** Pictures are only taken when somebody asks for them, into this folder. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const [size, viewport, scheme] of [
    ['desktop', desk, 'light'],
    ['phone', phone, 'light'],
    ['phone-dark', phone, 'dark'],
  ] as const) {
    await page.setViewportSize(viewport)
    await page.emulateMedia({ colorScheme: scheme })
    await page.screenshot({ path: join(folder, `${name}-${size}.png`), fullPage: true })
  }
  await page.setViewportSize(desk)
  await page.emulateMedia({ colorScheme: 'light' })
}

const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const onRecovery = async (page: Page) => {
  await expect(heading(page)).toHaveText('Flab recovery screen')
  await expect(page).toHaveURL(/\/recovery$/)
}

/** Every address that the browser went to. None may hold a secret. */
function addresses(page: Page) {
  const seen: string[] = []
  page.on('request', (request) => seen.push(request.url()))
  return seen
}

/** Presses Tab until this has the keyboard, and then Enter. */
async function byKeyboard(page: Page, name: string) {
  const wanted = page.getByRole('button', { name, exact: true }).first()
  await expect(wanted).toBeVisible()
  for (let at = 0; at < 60; at++) {
    if (await wanted.evaluate((element) => element === document.activeElement)) {
      await page.keyboard.press('Enter')
      return
    }
    await page.keyboard.press('Tab')
  }
  throw new Error(`Tab doesn't reach ${name}`)
}

test('a page that can’t start leads there, signed in, and answers a question by keyboard', async ({
  page,
  create,
  browserName,
}) => {
  const bench = await create()
  const server = await bench.serve()
  const run = await bench.start('Answer right')
  await bench.waitFor(run, 'waiting')
  await bench.openToday(page)
  const key = await page.evaluate(() => localStorage.getItem('key'))
  // The bundle doesn't arrive any more.
  await page.route('**/assets/*.js', (route) => route.abort())
  const seen = addresses(page)
  await page.reload()
  const link = page.getByRole('link', { name: 'Open the recovery screen' })
  await expect(link).toBeVisible({ timeout: 15_000 })
  await link.click()
  await onRecovery(page)
  await expect(page.getByText('Accept this change?')).toBeVisible()
  expect(seen.filter((url) => url.includes(key ?? 'no key'))).toEqual([])
  expect(await page.content()).not.toContain(key)

  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme })
    await resize(page, phone)
    // The dark buttons of this plain page are WebKit's own, and it says another colour behind their
    // words than it paints.
    if (browserName !== 'webkit' || colorScheme === 'light') await expectReadable(page)
    expect(await sticksOut(page)).toEqual(fits)
    expect(await lowControls(page.mainFrame())).toEqual([])
  }
  await page.emulateMedia({ colorScheme: 'light' })
  await picture(page, 'home')

  await byKeyboard(page, 'accept')
  await expect(page.getByRole('status')).toHaveText('You answered “accept”.')
  await bench.waitFor(run, 'succeeded')
  expect(new URL(page.url()).search).toBe('')
  expect(server.port).toBe(new URL(page.url()).port)
})

test('a link of `flab open` gets there although the page never started', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await page.route('**/assets/*.js', (route) => route.abort())
  const seen = addresses(page)
  const link = await bench.link()
  const code = link.split('sign-in=')[1] ?? ''
  await page.goto(link)
  await page.getByRole('link', { name: 'Open the recovery screen' }).click({ timeout: 15_000 })
  await onRecovery(page)
  await expect(page.getByRole('button', { name: 'Look again' })).toBeVisible()
  // The browser doesn't send what follows `#`, and the form sends the code in its body.
  expect(
    seen.filter((url) => new URL(url).pathname.concat(new URL(url).search).includes(code)),
  ).toEqual([])
})

const bad = `kind: tool
title: Bad
`
const throws = `import { connect } from '@forkline/flab-tool'
await connect()
document.body.textContent = 'Ready'
throw new Error('this tool is broken')
`

test('a tool that keeps failing, one that is off and a workspace that is off each lead there', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/tools/bad/extension.yaml', bad)
  bench.write('flab/tools/bad/main.ts', throws)
  bench.write(
    'flab/workspaces/mine.yaml',
    'title: Mine\nlayout:\n  columns:\n    - panels:\n        - { id: a, tool: local/bad }\n',
  )
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Bad')
  const panel = slot(page, 'Bad')
  await expect(panel.getByText('Error in this tool')).toBeVisible()
  await expect(panel.getByRole('button', { name: 'Open the recovery screen' })).toHaveCount(0)
  await panel.getByRole('button', { name: 'Close Bad' }).click()
  await command(page, 'Open Bad')
  await expect(panel.getByText('This tool keeps failing.')).toBeVisible()
  await panel.getByRole('button', { name: 'Open the recovery screen' }).click()
  await onRecovery(page)

  // Off, by keyboard, and the page says so in its place.
  await page
    .locator('section', { hasText: 'bad' })
    .filter({ hasText: 'tool' })
    .getByRole('button', { name: 'Turn off' })
    .click()
  await expect(page.getByRole('status')).toContainText('Nothing in Git changed.')
  await picture(page, 'off')
  await page.getByRole('link', { name: 'Open Flab’s page' }).click()
  await expect(heading(page)).toBeVisible()
  await command(page, 'Open Bad')
  await expect(panel.getByText('This tool is off on this computer.')).toBeVisible()
  await panel.getByRole('button', { name: 'Turn it on' }).click()
  await onRecovery(page)
  await byKeyboard(page, 'Turn on')
  await expect(page.getByRole('status')).toContainText('bad is on')
  await page.getByRole('button', { name: 'Back to all' }).click()

  await page
    .locator('section', { hasText: 'mine' })
    .getByRole('button', { name: 'Turn off' })
    .click()
  await page.getByRole('link', { name: 'Open Flab’s page' }).click()
  await page.getByRole('link', { name: 'Mine' }).click()
  await expect(page.getByText('This workspace is off on this computer.')).toBeVisible()
  await expect(page.locator('iframe[title="Bad"]:visible')).toHaveCount(0)
  await page.getByRole('button', { name: 'Turn it on' }).click()
  await onRecovery(page)
})

test('a tool can’t send, open or show the recovery screen', async ({ page, create, context }) => {
  const bench = await create()
  bench.write('flab/tools/bad/extension.yaml', bad)
  bench.write(
    'flab/tools/bad/main.ts',
    `import { connect } from '@forkline/flab-tool'\nawait connect()\ndocument.body.textContent = 'Ready'\n`,
  )
  const server = await bench.serve()
  const run = await bench.start('Answer right')
  await bench.waitFor(run, 'waiting')
  await bench.open(page)
  await command(page, 'Open Bad')
  const frame = await frameOf(page, 'Bad')
  const reached: string[] = []
  context.on('request', (request) => {
    if (new URL(request.url()).pathname === '/recovery') reached.push(request.method())
  })
  const target = `${server.url}/recovery`
  await frame.evaluate((target) => {
    const form = document.createElement('form')
    form.method = 'post'
    form.action = target
    form.target = '_top'
    for (const [name, value] of [
      ['key', '0'.repeat(64)],
      ['do', 'cancel'],
    ]) {
      const field = document.createElement('input')
      field.name = name ?? ''
      field.value = value ?? ''
      form.append(field)
    }
    document.body.append(form)
    form.submit()
    form.target = '_self'
    form.submit()
    window.open(target)
    try {
      ;(window.top as Window).location.href = target
    } catch {
      // The sandbox refuses it.
    }
  }, target)
  await frame.evaluate((target) => {
    location.href = target
  }, target)
  await page.waitForTimeout(1000)
  expect(reached).toEqual([])
  expect(context.pages()).toHaveLength(1)
  await expect(heading(page)).toHaveText('Runs')
  expect((await bench.flab('show', run)).state).toBe('waiting')
})

test('`--safe` says so on the page and on the recovery screen', async ({ page, create }) => {
  const bench = await create()
  bench.write('flab/tools/bad/extension.yaml', bad)
  const server = await bench.serveSafe()
  await bench.openToday(page)
  await expect(page.getByText('Flab runs with --safe')).toBeVisible()
  await picture(page, 'safe')
  await page.goto(`${server.url}/recovery`)
  await expect(page.getByLabel('Link from flab open')).toBeVisible()
  await picture(page, 'sign-in')
  await page.getByLabel('Link from flab open').fill(await bench.link())
  await page.keyboard.press('Enter')
  await expect(page.getByText('Flab runs with --safe')).toBeVisible()
})

test('with `--safe`, the page offers nothing that Flab would refuse for a workspace', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serveSafe()
  await bench.openToday(page)
  await expect(
    page.getByText('The workspaces can’t be arranged, changed or added to'),
  ).toBeVisible()
  const nav = page.getByRole('navigation', { name: 'Workspaces' })
  await expect(nav.getByRole('link', { name: 'Settings' })).toBeVisible()
  await expect(nav.getByRole('button', { name: 'Workspaces' })).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Arrange', exact: true })).toHaveCount(0)

  await page.getByRole('button', { name: 'Commands' }).click()
  const find = page.getByRole('combobox', { name: 'Find a command' })
  for (const words of ['Arrange this', 'New workspace', 'to the file']) {
    await find.fill(words)
    await expect(page.getByRole('option', { name: words })).toHaveCount(0)
  }
  await page.keyboard.press('Escape')

  // What you close for now can be put back, and Flab wouldn't keep it.
  await slot(page, 'Needs you').getByRole('button', { name: 'Close Needs you' }).click()
  const forNow = page.getByRole('group', { name: 'Changed for now' })
  await expect(forNow.getByRole('button', { name: 'Put back' })).toBeVisible()
  await expect(forNow.getByRole('button', { name: 'Keep' })).toHaveCount(0)
})

test('the second press of a double click doesn’t allow what comes next', async ({
  page,
  create,
}) => {
  const ask = (command: string) => ({
    request: { toolCallId: command, name: 'shell', kind: 'execute', rawInput: { command } },
  })
  const bench = await create({
    talk: [[ask('make first'), ask('make other'), 'until_cancelled']],
  })
  const server = await bench.serve()
  const id = await bench.talk('Do it')
  await expect
    .poll(async () => (await bench.flab('show', id)).open?.length, { timeout: 15_000 })
    .toBe(2)
  await page.goto(`${server.url}/recovery`)
  await page.getByLabel('Link from flab open').fill(await bench.link())
  await page.keyboard.press('Enter')
  const allow = page.getByRole('button', { name: 'Allow once' })
  await expect(allow.first()).toBeVisible()
  await allow.first().click()
  await page.getByText('You allowed it once.').waitFor()
  // The next one stands where this one was. A press right after the screen came doesn't reach it.
  const reaches = (after: number) =>
    page.locator('form', { has: page.locator('input[value="allow"]') }).evaluate((form, after) => {
      for (const animation of form.getAnimations({ subtree: true })) {
        animation.pause()
        animation.currentTime = after
      }
      const button = form.querySelector('button') as HTMLElement
      button.scrollIntoView()
      const { x, y, width, height } = button.getBoundingClientRect()
      return document.elementFromPoint(x + width / 2, y + height / 2) === button
    }, after)
  expect(await reaches(500)).toBe(false)
  expect(await reaches(1000)).toBe(true)
  await allow.click()
  await expect(page.getByRole('status')).toHaveText('You allowed it once.')
})
