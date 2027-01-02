/** The folder of a conversation in the person's editor, which here only stands in. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, counts, pressToOpen, resize, slot } from '../flab.ts'
import { fits, forMouse, frameOf, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { type Desk, deskOf, opener, trust, why } from './desk.ts'
import { goTo } from './forms.ts'
import { choose, ended, more, openTalk, talk } from './talking.ts'

const phone = { width: 320, height: 844 }
const trustWords = (what: 'copy' | 'folder') =>
  `If your editor trusts your home folder, it trusts this ${what} too, and what the agent wrote can run.`
/** What puts away the line about that. */
const way = (page: Page, name: 'Hide' | 'Don’t show again') =>
  slot(page, 'Conversation').locator('.your-editor .said').getByRole('button', { name })
const kept = (page: Page) => page.evaluate(() => localStorage.getItem('editor-trust'))
const said = (page: Page) =>
  slot(page, 'Conversation').locator('.your-editor > .unseen[role=status]')
/** What the button says to the eye. */
const shown = (page: Page) => slot(page, 'Conversation').locator('.your-editor .says > .on')

/** A conversation that has ended its turn, on the screen. */
async function begin(page: Page, bench: Bench, product?: string) {
  await bench.talk('Why is it wrong?', product)
  await ended(bench, 1)
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, /^Why is it wrong/)
}

test('one press opens the folder, once, and says so', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code', 'waits')
  await begin(page, bench)
  const button = opener(page)
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await expect(shown(page)).toHaveText('Open in VS Code')
  await counts(button)
  const { width, x } = (await button.boundingBox()) ?? { width: 0, x: 0 }
  await button.dblclick()
  await expect(button).toHaveAccessibleName('Opening VS Code…')
  await expect(shown(page)).toHaveText('Opening VS Code…')
  await expect(said(page)).toHaveText('Opening VS Code…')
  await button.click({ force: true })
  desk.go()
  await expect(button).toHaveAccessibleName('Opened in VS Code')
  await expect(shown(page)).toHaveText('Opened in VS Code')
  await expect(said(page)).toHaveText('Opened in VS Code')
  // Nothing beside it moves, whatever it says.
  expect(await button.boundingBox()).toMatchObject({ width, x })
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await counts(button)
  expect(desk.starts()).toHaveLength(1)
  await button.click()
  await expect.poll(() => desk.starts().length).toBe(2)
  const [first, second] = desk.starts()
  expect(first).toBe(second)
  expect(first?.startsWith(bench.data)).toBe(true)
})

test('it works by keyboard, and a key that was meant for the tool opens nothing', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('codium')
  await begin(page, bench)
  const button = opener(page, 'VSCodium')
  // The keyboard is in the tool, and then on the button without a word of the person.
  await talk(page).getByRole('main').click()
  await expect
    .poll(() =>
      page.evaluate(
        () => document.activeElement?.shadowRoot?.activeElement instanceof HTMLIFrameElement,
      ),
    )
    .toBe(true)
  await button.focus()
  await counts(button)
  await page.keyboard.press('Enter')
  await expect(said(page)).toHaveText('Press again to open VSCodium')
  expect(desk.starts()).toEqual([])
  // Nobody is asked any more once the keyboard is elsewhere.
  await page.keyboard.press('Tab')
  await expect(button).not.toBeFocused()
  await expect(said(page)).toHaveText('')
  await expect(page.getByText('Press again to open VSCodium')).toHaveCount(0)
  await button.focus()
  await counts(button)
  await page.keyboard.down('Enter')
  await expect(button).toHaveAccessibleName('Opened in VSCodium')
  await expect(button).toHaveAccessibleName('Open in VSCodium')
  await counts(button)
  // Still the same press.
  await page.keyboard.down('Enter')
  await page.keyboard.up('Enter')
  await expect(button).toBeFocused()
  expect(desk.starts()).toHaveLength(1)
  await page.keyboard.press('Enter')
  await expect.poll(() => desk.starts().length).toBe(2)
})

test('a private copy says what holds for it, before the press and on a phone', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await begin(page, bench, 'shop')
  for (const size of [phone, { width: 390, height: 844 }, { width: 1440, height: 900 }]) {
    await resize(page, size)
    await expect(trust(page)).toBeInViewport({ ratio: 1 })
    await expect(trust(page)).toHaveText(trustWords('copy'))
    expect(await sticksOut(page)).toEqual(fits)
    expect(await lowControls(page, size.width < 760 ? undefined : forMouse)).toEqual([])
  }
  await resize(page, phone)
  const button = opener(page)
  const description = `Opens the folder of this conversation. ${trustWords('copy')}`
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await expect(shown(page)).toHaveText('VS Code')
  await expect(button).toHaveAccessibleDescription(description)
  // It is there to be read, and holds nobody up.
  await counts(button)
  await button.click()
  await expect.poll(() => desk.starts().length).toBe(1)
  expect(desk.starts()[0]?.startsWith(bench.data)).toBe(true)

  await counts(way(page, 'Don’t show again'))
  await way(page, 'Don’t show again').click()
  await expect(trust(page)).toHaveCount(0)
  await page.reload()
  await expect(button).toHaveAccessibleDescription(description)
  await expect(trust(page)).toHaveCount(0)
  await more(page, 'About this conversation')
  await expect(page.getByRole('dialog', { name: 'About this conversation' })).toContainText(
    trustWords('copy'),
  )
})

test('an empty folder that Flab made says the same, and one of your own says nothing', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await bench.flab('talk', 'Look at mine', '--no-wait', '--product', 'shop', '--in-my-folder')
  await ended(bench, 1)
  await begin(page, bench)
  const about = page.getByRole('dialog', { name: 'About this conversation' })
  const button = opener(page)
  await expect(trust(page)).toHaveText(trustWords('folder'))
  await expect(button).toHaveAccessibleDescription(
    `Opens the folder of this conversation. ${trustWords('folder')}`,
  )
  await more(page, 'About this conversation')
  await expect(about).toContainText(trustWords('folder'))
  await about.getByRole('button', { name: 'Close' }).click()
  await choose(page, /^Look at mine/)
  await expect(button).toHaveAccessibleDescription('Opens the folder of this conversation.')
  await expect(trust(page)).toHaveCount(0)
  await more(page, 'About this conversation')
  await expect(about).toContainText('Your own folder')
  await expect(about).not.toContainText('home folder')
})

test('the line can be hidden until the page is loaded again', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await begin(page, bench)
  await resize(page, phone)
  await expect(trust(page)).toBeInViewport({ ratio: 1 })
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  // The keyboard comes out of the tool, so the first key only says that somebody is here.
  await talk(page).getByRole('main').click()
  await expect
    .poll(() =>
      page.evaluate(
        () => document.activeElement?.shadowRoot?.activeElement instanceof HTMLIFrameElement,
      ),
    )
    .toBe(true)
  await way(page, 'Hide').focus()
  await counts(way(page, 'Hide'))
  await page.keyboard.press('Enter')
  await expect(said(page)).toHaveText('Press again to hide this')
  await expect(trust(page)).toBeVisible()
  await counts(way(page, 'Hide'))
  await page.keyboard.press('Enter')
  await expect(trust(page)).toHaveCount(0)
  await expect(opener(page)).toBeFocused()
  expect(await kept(page)).toBeNull()
  await page.reload()
  await expect(trust(page)).toBeVisible()
  expect(desk.starts()).toEqual([])
})

for (const name of ['Hide', 'Don’t show again'] as const)
  test(`“${name}” waits until the line has stood still`, async ({ page, create }) => {
    const bench = await create({ talk: [[{ say: 'One.' }]] })
    deskOf(bench).editor('code')
    await begin(page, bench, 'shop')
    const button = way(page, name)
    await counts(button)
    // It moves at the moment when the finger comes down.
    await button.evaluate((button) => {
      const line = button.closest<HTMLElement>('.below')
      const move = () => {
        if (line) line.style.marginRight = '3px'
      }
      addEventListener('pointerdown', move, { capture: true, once: true })
    })
    await button.click()
    await page.waitForTimeout(300)
    await expect(trust(page)).toBeVisible()
    expect(await kept(page)).toBeNull()
    await counts(button)
    await button.click()
    await expect(trust(page)).toHaveCount(0)
    expect(await kept(page)).toBe(name === 'Hide' ? null : 'known')
  })

for (const name of ['Hide', 'Don’t show again'] as const)
  test(`a second Enter on “${name}” opens nothing`, async ({ page, create }) => {
    const bench = await create({ talk: [[{ say: 'One.' }]] })
    const desk = deskOf(bench)
    desk.editor('code')
    await begin(page, bench, 'shop')
    // Nothing has had the keyboard yet, so the first key counts.
    await page.reload()
    const button = opener(page)
    await way(page, name).focus()
    await counts(way(page, name))
    await counts(button)
    await page.keyboard.press('Enter')
    await page.keyboard.press('Enter')
    await expect(trust(page)).toHaveCount(0)
    await expect(button).toBeFocused()
    await page.waitForTimeout(700)
    expect(desk.starts()).toEqual([])
    await expect(button).toHaveAccessibleName('Open in VS Code')
    await counts(button)
    await page.keyboard.press('Enter')
    await expect.poll(() => desk.starts().length).toBe(1)
  })

test('the line is put away while another conversation has a failure, which stays', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  const desk = deskOf(bench)
  desk.editor('code', 'fails')
  await bench.talk('Another one', 'shop')
  await ended(bench, 1)
  await begin(page, bench, 'shop')
  await counts(opener(page))
  await opener(page).click()
  const failure = slot(page, 'Conversation').locator('.your-editor .attention')
  await expect(failure).toBeVisible()
  await choose(page, /^Another one/)
  await expect(trust(page)).toBeVisible()
  await counts(way(page, 'Don’t show again'))
  await way(page, 'Don’t show again').click()
  await expect(trust(page)).toHaveCount(0)
  expect(await kept(page)).toBe('known')
  await choose(page, /^Why is it wrong/)
  await expect(failure).toBeVisible()
})

test('it names the editor that opened, also if another one is chosen meanwhile', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code', 'waits')
  desk.editor('codium')
  await begin(page, bench)
  const button = opener(page)
  await counts(button)
  await button.click()
  await expect(shown(page)).toHaveText('Opening VS Code…')
  // The press is through, and what is chosen from now on is for the next one.
  await expect.poll(() => desk.starts().length).toBe(1)
  bench.changeSettings({ editor: 'vscodium' })
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  const next = slot(page, 'Conversation').locator('.your-editor .says > :first-child')
  await expect(next).toHaveText('Open in VSCodium')
  desk.go()
  await expect(said(page)).toHaveText('Opened in VS Code')
  await expect(shown(page)).toHaveText('Opened in VS Code')
  await expect(shown(page)).toHaveText('Open in VSCodium')
})

test('it opens the editor that the button named, also if the setting changes on the way', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  desk.editor('codium')
  await begin(page, bench)
  const arrives = Promise.withResolvers<void>()
  await page.route('**/open-in-editor', async (route) => {
    await arrives.promise
    await route.continue()
  })
  const button = opener(page)
  await counts(button)
  await button.click()
  await expect(shown(page)).toHaveText('Opening VS Code…')
  bench.changeSettings({ editor: 'vscodium' })
  arrives.resolve()
  await expect(said(page)).toHaveText('Opened in VS Code')
  expect(desk.starts()).toHaveLength(1)
})

test('the second click of a double click on something above it opens nothing', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await begin(page, bench)
  const button = opener(page)
  await counts(button)
  const { x, y, width, height } = (await button.boundingBox()) ?? {
    x: 0,
    y: 0,
    width: 0,
    height: 0,
  }
  // A dialog that its own button closes, right above the button for the editor.
  await page.evaluate(() => {
    const dialog = document.createElement('dialog')
    const close = document.createElement('button')
    close.textContent = 'No'
    // Square: a pill as large as the window leaves its corners out, and that button is in one.
    close.style.cssText = 'position: fixed; inset: 0; width: 100vw; height: 100vh; border-radius: 0'
    close.onclick = () => dialog.close()
    dialog.append(close)
    document.body.append(dialog)
    dialog.showModal()
  })
  await page.mouse.dblclick(x + width / 2, y + height / 2, { delay: 40 })
  await expect(page.getByRole('button', { name: 'No', exact: true })).toHaveCount(0)
  await page.waitForTimeout(700)
  expect(desk.starts()).toEqual([])
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await button.click()
  await expect.poll(() => desk.starts().length).toBe(1)
})

test('a failure says why and can be put away', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code', 'fails')
  await begin(page, bench)
  await resize(page, phone)
  const button = opener(page)
  await counts(button)
  await button.click()
  const failure = slot(page, 'Conversation').locator('.your-editor .attention')
  await expect(failure).toContainText(/VS Code didn.t open: its program ended with/)
  await expect(failure).toBeInViewport({ ratio: 1 })
  expect(await sticksOut(page)).toEqual(fits)
  await counts(way(page, 'Hide'))
  await way(page, 'Hide').click()
  await expect(failure).toHaveCount(0)
  // It can be tried again.
  desk.editor('code')
  await counts(button)
  await button.click()
  await expect(button).toHaveAccessibleName('Opened in VS Code')
})

test('without an editor, only the menu says why', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  await begin(page, bench)
  const here = slot(page, 'Conversation')
  const menu = here.getByRole('dialog', { name: 'More about this conversation' })
  await pressToOpen(here.getByRole('button', { name: 'More about this conversation' }), menu)
  await expect(menu).toContainText('Flab finds no editor in PATH that it can open.')
  await expect(opener(page)).toHaveCount(0)
  await expect(why(page)).toHaveCount(0)
  // Somebody who installs one and comes back sees the button.
  desk.editor('code')
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(opener(page)).toBeVisible()
  await expect(menu).not.toContainText('Flab finds no editor')
})

test('without a desktop, a quiet button says why', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench, null)
  desk.editor('code')
  await begin(page, bench, 'shop')
  await resize(page, phone)
  const reason = slot(page, 'Conversation').getByRole('dialog', {
    name: 'Why the folder can’t open in your editor',
  })
  await pressToOpen(why(page), reason)
  await expect(reason).toContainText('Flab finds no desktop there')
  await expect(reason.getByRole('link')).toHaveCount(0)
  await expect(reason).toBeInViewport({ ratio: 1 })
  await expect(trust(page)).toHaveCount(0)
  await expect(opener(page)).toHaveCount(0)
  expect(desk.starts()).toEqual([])
})

const file = (bench: Bench) => JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))

test('the editor is chosen in Settings, and one that is gone is said as such', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  desk.editor('codium')
  await begin(page, bench)
  await expect(opener(page)).toHaveAccessibleName('Open in VS Code')
  const address = new URL(page.url()).hash
  await goTo(page, 'settings/look/editor')
  const setting = page.locator('.setting').filter({ has: page.getByText('Your editor') })
  const choice = setting.getByRole('combobox', { name: 'Your editor' })
  await expect(choice).toBeFocused()
  await expect(choice.getByRole('option')).toHaveText([
    'The first one that is there (VS Code)',
    'VS Code',
    'VSCodium',
  ])
  await expect(choice).toHaveValue('')
  await choice.selectOption('vscodium')
  await expect(setting.getByRole('status')).toContainText('Saved')
  expect(file(bench).editor).toBe('vscodium')
  await goTo(page, address)
  await expect(opener(page, 'VSCodium')).toBeVisible()

  await goTo(page, 'settings/look')
  await choice.selectOption('')
  await expect(setting.getByRole('status')).toContainText('Saved')
  expect(file(bench).editor).toBeUndefined()
  await setting.getByRole('button', { name: /^Undo/ }).click()
  await expect(choice).toHaveValue('vscodium')
  await expect.poll(() => file(bench).editor).toBe('vscodium')

  desk.without('codium')
  await goTo(page, address)
  const reason = slot(page, 'Conversation').getByRole('dialog', {
    name: 'Why the folder can’t open in your editor',
  })
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await pressToOpen(why(page), reason)
  // Flab opens no other one instead.
  await expect(reason).toContainText(/VSCodium is your editor, and Flab doesn.t find it in PATH/)
  await reason.getByRole('link', { name: 'Choose another editor' }).click()
  await expect(choice).toHaveValue('vscodium')
  await expect(choice.getByRole('option', { name: 'VSCodium, not available' })).toHaveCount(1)
  await expect(choice).toHaveAccessibleDescription(/Flab doesn.t find it in PATH/)
  await resize(page, phone)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  expect(desk.starts()).toEqual([])
})

test('a press while the button moves opens nothing, and neither does a script', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await begin(page, bench)
  const button = opener(page)
  await counts(button)
  await button.evaluate((button: HTMLElement) => {
    button.click()
    button.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
  })
  // It never stands still for as long as a press needs, and always gets to a new place.
  const timer = await button.evaluate((button) => {
    const root = button.closest<HTMLElement>('.your-editor')
    let moved = 0
    return window.setInterval(() => {
      moved += 1
      if (root) root.style.marginRight = `${moved}px`
    }, 100)
  })
  // Until then it stood still, and a press counts.
  const first = (await button.boundingBox())?.x
  await expect.poll(async () => (await button.boundingBox())?.x).not.toBe(first)
  for (let press = 0; press < 5; press++) {
    const { x, y, width, height } = (await button.boundingBox()) ?? {
      x: 0,
      y: 0,
      width: 0,
      height: 0,
    }
    await page.mouse.click(x + width / 2, y + height / 2)
    await page.waitForTimeout(200)
  }
  await page.evaluate((timer) => window.clearInterval(timer), timer)
  expect(desk.starts()).toEqual([])
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await counts(button)
  await button.click()
  await expect(button).toHaveAccessibleName('Opened in VS Code')
  await expect(button).toHaveAccessibleName('Open in VS Code')
  expect(desk.starts()).toHaveLength(1)
})

test('a press right after the button moved once opens nothing', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk = deskOf(bench)
  desk.editor('code')
  await begin(page, bench)
  const button = opener(page)
  await counts(button)
  const before = await button.boundingBox()
  // It stood still for long enough, and moves at the moment when the finger comes down.
  await button.evaluate((button) => {
    const root = button.closest<HTMLElement>('.your-editor')
    const move = () => {
      if (root) root.style.marginRight = '3px'
    }
    addEventListener('pointerdown', move, { capture: true, once: true })
  })
  if (!before) throw new Error('The button isn’t on the screen')
  const [x, y] = [before.x + before.width / 2, before.y + before.height / 2]
  await page.mouse.click(x, y)
  expect((await button.boundingBox())?.x).not.toBe(before.x)
  // Nor does the second click of somebody who tries again at once.
  await page.mouse.click(x, y)
  await page.waitForTimeout(300)
  expect(desk.starts()).toEqual([])
  await expect(button).toHaveAccessibleName('Open in VS Code')
  await counts(button)
  await page.mouse.click(x, y)
  await expect.poll(() => desk.starts().length).toBe(1)
})

/** What the tools below put on their window. */
interface Trick {
  flab: {
    select(name: string, ref: object | null): Promise<void>
    request(action: string, target: object, values?: object): Promise<object>
  }
  heard: string[]
}

/** Both write down everything that reaches them. The first one selects what the second one shows. */
const tricks = {
  chooser: `title: Chooser\nselects: { conversation: flab/conversation }\nreads: [flab/conversation]\n`,
  trickster:
    'title: Trickster\ninputs: { conversation: flab/conversation }\ntalks: conversation\n' +
    'reads: [flab/conversation]\nrequests: [flab/conversation.draft]\n',
}
const code = `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'
const heard: string[] = []
// Flab only asks with a ping whether the tool is still there.
const hear = ({ data }: MessageEvent) => {
  if (data?.type !== 'ping') heard.push(JSON.stringify(data))
}
addEventListener('message', (event) => {
  hear(event)
  // What Flab says after its first message comes through here.
  event.ports[0]?.addEventListener('message', hear)
})
addEventListener('resize', () => heard.push('resize'))
const flab = await connect()
Object.assign(window, { flab, heard })
document.body.append('ready')
`

async function openTricks(page: Page, bench: Bench) {
  for (const [name, manifest] of Object.entries(tricks)) {
    bench.write(`flab/tools/${name}/extension.yaml`, `kind: tool\n${manifest}`)
    bench.write(`flab/tools/${name}/main.ts`, code)
  }
  const { url } = await bench.serve(undefined, [])
  const id = await bench.talk()
  await ended(bench, 1)
  await bench.open(page)
  await command(page, 'Open Chooser')
  const chooser = await frameOf(page, 'Chooser')
  await expect(chooser.locator('body')).toHaveText('ready')
  await command(page, 'Open Trickster')
  const trickster = await frameOf(page, 'Trickster')
  await expect(trickster.locator('body')).toHaveText('ready')
  const ref = { connection: 'local', kind: 'flab/conversation', id }
  await chooser.evaluate(
    (ref) => (window as unknown as Trick).flab.select('conversation', ref),
    ref,
  )
  return { url, id, ref, trickster }
}

test('a tool can’t open an editor, and learns nothing of one', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const desk: Desk = deskOf(bench)
  desk.editor('code')
  const { url, id, ref, trickster } = await openTricks(page, bench)
  const button = opener(page, 'VS Code', 'Trickster')
  await counts(button)
  const heard = () => trickster.evaluate(() => (window as unknown as Trick).heard)
  // It hears of the conversation, and nothing of an editor. Later, answers repeat its own words.
  const told = (await heard()).join(' ')
  expect(told).toContain(id)
  expect(told).not.toMatch(/VS Code|vscode|editor/i)
  const tried = await trickster.evaluate(
    async ([ref, id, url]) => {
      const results: Record<string, string> = {}
      const attempt = async (name: string, what: () => unknown) => {
        try {
          results[name] = JSON.stringify(await what()) ?? 'nothing'
        } catch (error) {
          results[name] = `error ${(error as Error).name}`
        }
      }
      const { flab } = window as unknown as Trick
      const path = `${url}/api/conversations/${id}/open-in-editor`
      const headers = { 'Content-Type': 'application/json' }
      await attempt('presses the button', () => {
        const buttons = (parent as Window).document.querySelectorAll('button')
        for (const button of buttons) button.click()
      })
      await attempt('asks which are here', async () => (await fetch(`${url}/api/editors`)).status)
      await attempt('asks the core', async () => {
        const sent = { method: 'POST', headers, body: '{}', credentials: 'include' } as const
        return (await fetch(path, sent)).status
      })
      // Not readable for it, and still not done.
      await attempt('asks without an answer', async () => {
        await fetch(path, { method: 'POST', body: '{}', mode: 'no-cors', credentials: 'include' })
        return 'sent'
      })
      for (const what of ['open-in-editor', 'open_in_editor', 'openInEditor'])
        await attempt(what, () => flab.request(`flab/conversation.${what}`, ref, {}))
      return results
    },
    [ref, id, url] as const,
  )
  const { 'asks without an answer': blind, ...others } = tried
  expect(blind).toBeDefined()
  for (const [name, result] of Object.entries(others))
    expect(result, name).toMatch(/^error |"result":"refused"/)
  expect(desk.starts()).toEqual([])

  // A real press opens it, and the tool hears nothing at all, not even that it has another size.
  await counts(button)
  const before = await heard()
  await button.click()
  await expect(button).toHaveAccessibleName('Opened in VS Code')
  await expect(button).toHaveAccessibleName('Open in VS Code')
  expect(desk.starts()).toHaveLength(1)
  expect(await heard()).toEqual(before)

  // A message outside its channel starts nothing either, and Flab stops the tool for it.
  await counts(button)
  await trickster.evaluate(
    ([ref, id]) => {
      setTimeout(() => {
        for (const type of ['open-in-editor', 'openInEditor', 'editors'])
          parent.postMessage({ type, id, ref }, '*')
      })
    },
    [ref, id] as const,
  )
  await expect(
    page.getByRole('region', { name: 'Trickster' }).getByText(/Flab stopped this tool/),
  ).toBeVisible()
  await expect(button).toHaveAccessibleName('Open in VS Code')
  expect(desk.starts()).toHaveLength(1)
})
