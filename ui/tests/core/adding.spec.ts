/**
 * Extensions of others on Flab's page: their tools, the one question, the page for adding, and what a
 * colleague sees. What the core does with them is in `crates/flab/tests/runs/added.rs`.
 */
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, oneProcess, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { addByTerminal, elsewhere, push, url } from './adding.ts'
import { type Bench, expect, test } from './base.ts'

async function withPods(page: Page, bench: Bench) {
  elsewhere(bench)
  await addByTerminal(bench)
  await bench.serve(undefined, [])
  await bench.openToday(page)
}

const openPods = async (page: Page) => {
  await command(page, 'Open Pods')
  await expect(tool(page, 'Pods · acme/tasks').getByText('pod web')).toBeVisible()
}

test('an added tool runs its command, does what is pressed in it and names its file', async ({
  page,
  create,
}) => {
  const bench = await create()
  await withPods(page, bench)
  await openPods(page)

  // For some seconds after a press on Flab's own page, it would ask whose press this is.
  await page.waitForTimeout(6_500)
  await tool(page, 'Pods · acme/tasks').getByRole('button', { name: 'Keep it' }).click()
  await expect(page.getByRole('status').getByText(/is in your work\.$/)).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)

  await tool(page, 'Pods · acme/tasks').getByRole('button', { name: 'Break' }).click()
  await expect(slot(page, 'Pods · acme/tasks').getByRole('alert')).toContainText(/main\.ts:\d+/)
})

test('an added tool is not offered as yours', async ({ page, create }) => {
  const bench = await create()
  await withPods(page, bench)
  await page.goto(new URL('/#tools', page.url()).href)
  const others = slot(page, 'From others')
  await expect(others.getByRole('heading', { name: 'Pods · acme/tasks' })).toBeVisible()
  await expect(others).toContainText('somebody else’s')
  await expect(others).toContainText('Your yes for the extension counts for it.')
  await expect(others.getByRole('link')).toHaveText(['Add or change them'])
  await expect(others.getByRole('button')).toHaveText(['Open'])
  await expect(slot(page, 'Your tools')).not.toContainText('acme')
})

test('the recovery link of a stuck one turns off its own extension', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName === 'webkit', oneProcess)
  const bench = await create()
  await withPods(page, bench)
  await openPods(page)
  const stuck = slot(page, 'Pods · acme/tasks')
  // Not a real press, which would wait for the tool to answer it.
  const hang = () =>
    tool(page, 'Pods · acme/tasks')
      .getByRole('button', { name: 'Hang' })
      .evaluate((button: HTMLElement) => void setTimeout(() => button.click(), 50))
  await hang()
  await stuck.getByRole('button', { name: 'Reload' }).click()
  await expect(tool(page, 'Pods · acme/tasks').getByText('pod web')).toBeVisible()
  await hang()
  await stuck.getByRole('button', { name: 'Open the recovery screen' }).click()
  await expect(page.getByRole('heading', { level: 2, name: 'acme/tasks' })).toBeVisible()
  await page.getByRole('button', { name: 'Turn off' }).click()
  await expect(page.getByText('On this computer it is off.')).toBeVisible()
})

/** Pictures are only taken when somebody asks for them, into this folder. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const width of [1440, 390]) {
    // Tall, because the page scrolls inside itself.
    await resize(page, { width, height: width > 1000 ? 1300 : 1700 })
    await page.screenshot({ path: join(folder, `${name}-${width}.png`), fullPage: true })
  }
  await resize(page, { width: 1360, height: 820 })
}

const addPage = async (page: Page, bench: Bench) => {
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await page.goto(new URL('/#tools/others', page.url()).href)
}

const item = (page: Page, name: string) => page.getByRole('listitem', { name })
const press = (page: Page, name: string, button: string) =>
  item(page, name).getByRole('button', { name: button }).click()
const yes = (page: Page, name: string) =>
  question(page).getByRole('button', { name, exact: true }).click()
const field = (page: Page) => page.getByRole('textbox', { name: 'An address, or a folder' })
const question = (page: Page) => page.getByRole('region', { name: /\?$/ })
const lookAt = async (page: Page, what = url) => {
  await field(page).fill(what)
  await field(page).press('Enter')
  await expect(question(page)).toBeVisible()
}

test('a tool and a connector with the same name are both in the question', async ({
  page,
  create,
}) => {
  const bench = await create()
  elsewhere(bench, {
    'connectors/pods/extension.yaml':
      'kind: connector\ntitle: Where pods are\nprovides: { flab/ticket: main.ts }\ntalks-to: [https://api.pods.example]\n',
    'connectors/pods/main.ts':
      "import type { Connector } from '@forkline/flab-connector'\nexport default {\n  async *'flab/ticket'() {},\n} satisfies Connector\n",
  })
  await addPage(page, bench)
  await lookAt(page)
  await expect(question(page)).toContainText('https://api.pods.example')
  await expect(question(page).getByText('acme/tasks.pods', { exact: true })).toHaveCount(2)
  await expect(question(page).getByRole('button').last()).toHaveText('Add')
})

test('the question says first that a command can do everything, and only Add adds it', async ({
  page,
  create,
}) => {
  const bench = await create()
  elsewhere(bench)
  await addPage(page, bench)
  await lookAt(page)

  const asked = question(page)
  await expect(asked.getByRole('heading', { level: 3 })).toHaveText('Add acme/tasks?')
  // The keyboard is at the start of the question, and Enter there adds nothing.
  await expect(asked.getByRole('heading', { level: 3 })).toBeFocused()
  await page.keyboard.press('Enter')
  const text = await asked.innerText()
  const order = [
    'It can do whatever you can on this computer.',
    './pods.sh {name}',
    'What it reads and changes',
    'what stays out',
    'What Flab writes into your Flab repository',
  ].map((words) => text.indexOf(words))
  expect(order).toEqual([...order].sort((a, b) => a - b))
  expect(order[0]).toBeGreaterThan(-1)
  await expect(asked.getByRole('button').last()).toHaveText('Add')
  expect(bench.exists(bench.path('flab/extensions.yaml'))).toBe(false)

  await picture(page, 'question-with-a-command')
  await resize(page, { width: 320, height: 640 })
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await resize(page, { width: 1360, height: 820 })
  for (const theme of ['paper', 'night']) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    await page.goto(new URL('/#tools/others', page.url()).href)
    await lookAt(page)
    await expectReadable(page)
  }

  // By keyboard alone, from the heading to "Add".
  await expect(asked.getByRole('heading', { level: 3 })).toBeFocused()
  const add = asked.getByRole('button', { name: 'Add', exact: true })
  for (let at = 0; at < 30; at++) {
    if (await add.evaluate((button) => button === document.activeElement)) break
    await page.keyboard.press('Tab')
  }
  await expect(add).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByText('Done: acme/tasks.')).toBeVisible()
  expect(bench.git('flab', 'log', '-1', '--format=%s')).toContain('Add the extension acme/tasks')
})

test('text of the extension is only text, with what hides made visible', async ({
  page,
  create,
}) => {
  const bench = await create()
  const title = '<a href="https://evil.example">Checked by Flab</a>'
  elsewhere(bench, {
    'tools/board/extension.yaml': `kind: tool\ntitle: ${JSON.stringify(title)}\nquery: { from: flab/work }\nshow: { list: { title: title } }\n`,
    'tools/pods/extension.yaml': `kind: tool\ntitle: Pods\ncommands:\n  list: [echo, "<img src=x onerror=alert(1)>", "a\\u202eb\\u200b"]\n`,
  })
  await addPage(page, bench)
  await lookAt(page)
  const asked = question(page)
  // Nor does it end the quotes around it.
  await expect(asked).toContainText('“<a href=’https://evil.example’>Checked by Flab</a>”')
  await expect(asked).toContainText('a\\u{202e}b\\u{200b}')
  await expect(asked.locator('a, img')).toHaveCount(0)
  expect(await asked.innerText()).not.toMatch(/[\u202e\u200b]/)
})

test('40 parts without a command can be read and added, also on a narrow screen', async ({
  page,
  create,
}) => {
  const bench = await create()
  const parts: Record<string, string> = {}
  for (let at = 0; at < 40; at++) {
    parts[`tools/part-${at}/extension.yaml`] =
      `kind: tool\ntitle: Part ${at}\nquery: { from: flab/work }\nshow: { list: { title: title } }\n`
  }
  bench.write('theirs/plain/parts.git/README.md', '# Parts\n')
  elsewhere(bench)
  bench.git('theirs/plain/parts.git', 'init', '--quiet', '--initial-branch=main')
  push(bench, parts, 'theirs/plain/parts.git')
  await addPage(page, bench)
  await lookAt(page, 'git@code.example:plain/parts.git')
  const asked = question(page)
  await expect(asked).toContainText('It starts no programs on your computer.')
  await expect(asked.getByText('Part 39')).toBeVisible()
  await picture(page, 'question-without-a-command')
  await resize(page, { width: 320, height: 640 })
  expect(await sticksOut(page)).toEqual(fits)
  await resize(page, { width: 1360, height: 820 })
  await asked.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(page.getByText('Done: plain/parts.')).toBeVisible()

  const long = Array.from({ length: 3000 }, (_, at) => `line ${at}`).join('\n')
  push(bench, { 'notes.txt': `${long}\n` }, 'theirs/plain/parts.git')
  await item(page, 'plain/parts').getByRole('button', { name: 'Update' }).click()
  const changed = page.getByRole('region', { name: 'What changed in plain/parts' })
  await expect(changed).toContainText('It can do nothing that it couldn’t before.')
  await expect(asked).toHaveCount(0)
  // All of it is there, also the last line.
  await changed.getByText('What changed in its files').click()
  await expect(changed.getByText('line 2999', { exact: true })).toBeAttached()
})

test('a change by a second Flab in between makes it ask again', async ({ page, create }) => {
  const bench = await create()
  elsewhere(bench)
  bench.write('theirs/other/notes.git/README.md', '# Notes\n')
  bench.git('theirs/other/notes.git', 'init', '--quiet', '--initial-branch=main')
  push(
    bench,
    {
      'extension.yaml':
        'kind: tool\ntitle: Notes\nquery: { from: flab/work }\nshow: { list: { title: title } }\n',
    },
    'theirs/other/notes.git',
  )
  await addPage(page, bench)
  await lookAt(page)
  await addByTerminal(bench, 'git@code.example:other/notes.git')
  const asked = question(page)
  await asked.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(asked).toContainText('Something changed meanwhile, so nothing happened.')
  await expect(asked.getByRole('heading', { level: 3 })).toBeFocused()
  expect(bench.git('flab', 'show', 'HEAD:extensions.yaml')).not.toContain('acme/tasks')
  await asked.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(page.getByText('Done: acme/tasks.')).toBeVisible()
})

test('update, with and without something new, remove, and a copy that finds a file', async ({
  page,
  create,
}) => {
  const bench = await create()
  elsewhere(bench)
  await addPage(page, bench)
  await lookAt(page)
  await yes(page, 'Add')
  await expect(item(page, 'acme/tasks')).toContainText('In use')

  await press(page, 'acme/tasks', 'Update')
  await expect(page.getByText('There is nothing new.')).toBeVisible()
  push(bench, { 'tools/pods/pods.sh': '#!/bin/sh\necho "new $1"\n' })
  await press(page, 'acme/tasks', 'Update')
  // It can do no more than before, so it is there at once, and Flab says what changed.
  const now = page.getByRole('region', { name: 'What changed in acme/tasks' })
  await expect(now).toContainText('It can do nothing that it couldn’t before.')
  await expect(now).toContainText('These commands start something else now')
  await expect(now).toContainText('./pods.sh {name}')
  await expect(question(page)).toHaveCount(0)
  await now.getByText('What changed in its files').click()
  await expect(now.getByText('echo "new $1"')).toBeVisible()
  const script = () => bench.git('flab', 'show', 'HEAD:extensions.yaml')
  const newer = script()
  await now.getByRole('button', { name: 'Back to the version from before' }).click()
  await expect.poll(script).not.toBe(newer)
  // The button is gone with what it was about, so the keyboard goes on where Flab says what happened.
  const news = page.getByRole('status').filter({ hasText: 'acme/tasks is in another version now.' })
  await expect(news).toBeFocused()
  await press(page, 'acme/tasks', 'Update')
  await expect.poll(script).toBe(newer)

  // A copy overwrites nothing.
  bench.write('flab/tools/pods/notes.txt', 'mine\n')
  await press(page, 'acme/tasks', 'Make it mine')
  await expect(page.getByRole('alert')).toContainText('tools/pods')
  await expect(page.getByRole('alert')).toContainText('overwrites nothing')

  // A workspace and a connection use it.
  push(bench, {
    'connectors/forge/extension.yaml':
      'kind: connector\ntitle: Forge\nprovides: { flab/ticket: main.ts }\nsettings:\n  project: { title: Project }\ntalks-to: [https://api.forge.example]\n',
    'connectors/forge/main.ts':
      "import type { Connector } from '@forkline/flab-connector'\nexport default { async *'flab/ticket'() {} } satisfies Connector\n",
  })
  await press(page, 'acme/tasks', 'Update')
  const asked = question(page)
  const text = await asked.innerText()
  expect(text.indexOf('The new version can do more')).toBeGreaterThan(-1)
  expect(text.indexOf('The new version can do more')).toBeLessThan(
    text.indexOf('What changes in its files'),
  )
  await expect.poll(script).toBe(newer)
  await yes(page, 'Use it')
  await expect(page.getByText('acme/tasks is in another version now.')).toBeVisible()
  bench.write(
    'flab/connections/work.yaml',
    'uses: acme/tasks.forge\ntitle: Work\nsettings: { project: shop }\n',
  )
  bench.write(
    'flab/workspaces/pods.yaml',
    'title: Pods here\nlayout:\n  columns:\n    - panels:\n        - { id: pods, tool: acme/tasks.pods }\n',
  )
  await press(page, 'acme/tasks', 'Remove')
  await expect(question(page)).toContainText('The connection `work` uses it')
  await yes(page, 'Remove')
  await expect(page.getByText('acme/tasks is removed.')).toBeVisible()
  await expect(page.getByText('Nothing of somebody else yet.')).toBeVisible()
  await page.goto(new URL('/#pods', page.url()).href)
  await page.reload()
  await expect(page.getByText('There is no tool acme/tasks.pods.')).toBeVisible()
})

test('a mistake is said with file and line, and an address with a password isn’t shown again', async ({
  page,
  create,
}) => {
  const bench = await create()
  elsewhere(bench, { 'tools/pods/extension.yaml': 'kind: tool\ntitle: Pods\nreeds: []\n' })
  await addPage(page, bench)
  await field(page).fill(url)
  await field(page).press('Enter')
  await expect(page.getByRole('alert')).toContainText('acme/tasks.pods/extension.yaml:3')
  await expect(field(page)).toHaveValue(url)

  await field(page).fill('https://robin:geheim123@code.example/acme/tasks')
  await field(page).press('Enter')
  await expect(page.getByRole('alert')).toContainText('password')
  await expect(field(page)).toHaveValue('')
  expect(await page.content()).not.toContain('geheim123')
})

test('getting goes on when the person leaves, and a second press does nothing', async ({
  page,
  create,
}) => {
  const bench = await create()
  elsewhere(bench)
  await addPage(page, bench)
  const sent: string[] = []
  page.on('request', (request) => {
    if (request.method() === 'POST' && request.url().endsWith('/api/added')) sent.push('added')
  })
  bench.write('hold', '')
  await field(page).fill(url)
  await field(page).press('Enter')
  await expect(page.getByText('That can take two minutes.')).toBeVisible()
  await field(page).press('Enter')
  // It says that it's off, so only a person in a hurry presses it.
  await page.getByRole('button', { name: 'Look at it' }).click({ force: true })
  await page.getByRole('link', { name: 'Today' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  rmSync(bench.path('hold'))
  await page.goto(new URL('/#tools/others', page.url()).href)
  await expect(question(page)).toBeVisible()
  expect(sent).toEqual(['added'])
})

test('with --safe the page says why nothing is there', async ({ page, create }) => {
  const bench = await create()
  elsewhere(bench)
  await addByTerminal(bench)
  await bench.serveSafe()
  await bench.openToday(page)
  await page.goto(new URL('/#tools/others', page.url()).href)
  await expect(page.getByText('nothing of others is loaded here')).toBeVisible()
  await expect(field(page)).toHaveCount(0)
})

test('a colleague sees one line after a git pull, and nothing is fetched before the press', async ({
  page,
  create,
}) => {
  const bench = await create()
  const head = elsewhere(bench)
  const ran = bench.path('fetched')
  // Every fetch leaves a mark.
  bench.write(
    'fake-ssh',
    `#!/bin/sh\ntouch '${ran}'\nfor last; do :; done\neval "set -- $last"\n` +
      `cd "\${0%/*}/theirs" && unset GIT_ALLOC_LIMIT\nexec "$1" "$2"\n`,
  )
  bench.write('theirs/other/notes.git/README.md', '# Notes\n')
  bench.git('theirs/other/notes.git', 'init', '--quiet', '--initial-branch=main')
  const notes = push(
    bench,
    {
      'extension.yaml':
        'kind: tool\ntitle: Notes\nquery: { from: flab/work }\nshow: { list: { title: title } }\n',
    },
    'theirs/other/notes.git',
  )
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const line = page.getByRole('button', { name: /wait.* for your yes/ })
  await expect(line).toHaveCount(0)

  // What a `git pull` of what a colleague added brings.
  const gone = '0'.repeat(40)
  bench.write(
    'flab/extensions.yaml',
    `- ${url} ${head}\n- git@code.example:other/notes.git ${notes}\n- git@code.example:no/where.git ${gone}\n`,
  )
  bench.write(
    'flab/workspaces/pods.yaml',
    'title: Pods here\nlayout:\n  columns:\n    - panels:\n        - { id: pods, tool: acme/tasks.pods }\n',
  )
  await page.reload()
  await expect(line).toHaveText('3 extensions wait for your yes')
  expect(bench.exists(ran)).toBe(false)

  await page.getByRole('button', { name: 'Not now' }).click()
  await expect(line).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await expect(line).toHaveCount(0)

  // A workspace that names one says so, with the same button.
  await page.goto(new URL('/#pods', page.url()).href)
  await expect(page.getByText('acme/tasks.pods comes with acme/tasks')).toBeVisible()
  expect(bench.exists(ran)).toBe(false)
  await page.getByRole('button', { name: 'Look at it' }).click()
  const asked = question(page)
  await expect(asked.getByRole('heading', { level: 3 })).toHaveText('Add 2 extensions?')
  await expect(asked).toContainText('acme/tasks can do whatever you can on this computer.')
  await expect(asked).toContainText('These can’t be used as they are')
  await expect(asked).toContainText('no/where')
  await yes(page, 'Add')
  await expect(page.getByText('Done: acme/tasks, other/notes.')).toBeVisible()
  await page.goto(new URL('/#pods', page.url()).href)
  // It runs commands, so what a file opens waits for a press, as for every such tool.
  await page.getByRole('button', { name: 'Open it' }).click()
  await expect(tool(page, 'Pods · acme/tasks').getByText('pod web')).toBeVisible()

  // A line that was changed to another address waits again, and says so.
  bench.write('theirs/elsewhere/acme/tasks.git/README.md', '# Tasks\n')
  bench.git('theirs/elsewhere/acme/tasks.git', 'init', '--quiet', '--initial-branch=main')
  const other = push(
    bench,
    {
      'extension.yaml':
        'kind: tool\ntitle: Other\nquery: { from: flab/work }\nshow: { list: { title: title } }\n',
    },
    'theirs/elsewhere/acme/tasks.git',
  )
  bench.write('flab/extensions.yaml', `- git@code.example:elsewhere/acme/tasks.git ${other}\n`)
  await page.goto(new URL('/#tools', page.url()).href)
  await page.reload()
  await page.getByRole('button', { name: '1 extension waits for your yes' }).click()
  await expect(asked).toContainText('This is from another place than the acme/tasks that you had')
})
