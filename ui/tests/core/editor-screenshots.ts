/** Pictures of the button for the person's editor, which only stands in, and of its setting. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { counts, pressToOpen, resize, slot } from '../flab.ts'
import { Bench } from './bench.ts'
import { deskOf, opener, trust, why } from './desk.ts'
import { goTo } from './forms.ts'
import { choose, ended, more, openTalk, talk } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'editor',
)
mkdirSync(folder, { recursive: true })
const themes = process.env.THEMES?.split(',') ?? ['paper', 'night']
const widths = process.env.WIDTHS?.split(',').map(Number) ?? [320, 390, 1024, 1440]

/** Only these, such as `copy,failed`. */
const only = process.env.ONLY?.split(',')

const browser = await chromium.launch({ channel: 'chromium' })

type Shot = (name: string) => Promise<void>
type Does = (page: Page, shot: Shot, bench: Bench, desk: ReturnType<typeof deskOf>) => Promise<void>

/** One conversation about `product`, in every width and look. */
async function pictures(display: string | null, product: string | undefined, does: Does) {
  const bench = await Bench.create({ talk: [[{ say: 'Each line is rounded, and then the sum.' }]] })
  try {
    bench.standIn()
    const desk = deskOf(bench, display)
    desk.editor('code')
    await bench.talk('Why is a cent missing on some receipts?', product)
    await ended(bench, 1)
    await bench.serve()
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
    await openTalk(page, bench)
    await choose(page, /^Why is a cent/)
    for (const theme of themes) {
      for (const width of widths) {
        await resize(page, { width, height: width < 500 ? 844 : 900 })
        await page.evaluate((theme) => {
          localStorage.setItem('theme', theme)
          localStorage.removeItem('editor-trust')
        }, theme)
        await page.reload()
        const shot: Shot = async (name) => {
          if (only && !only.includes(name)) return
          await page.mouse.move(0, 0)
          await page.waitForTimeout(300)
          await page.screenshot({ path: join(folder, `${name}-${theme}-${width}.png`) })
        }
        await does(page, shot, bench, desk)
      }
    }
    await page.close()
  } finally {
    await bench.close()
  }
}

try {
  await pictures(':none', 'shop', async (page, shot) => {
    await expect(trust(page)).toBeVisible()
    await counts(opener(page))
    await shot('copy')
    const known = slot(page, 'Conversation').getByRole('button', { name: 'Don’t show again' })
    await counts(known)
    await known.click()
    await counts(opener(page))
    await shot('copy-known')
  })
  await pictures(':none', undefined, async (page, shot, _, desk) => {
    const button = opener(page)
    const press = async () => {
      await counts(button)
      await button.click()
    }
    desk.editor('code', 'waits')
    await counts(button)
    await shot('folder')
    await more(page, 'About this conversation')
    const about = page.getByRole('dialog', { name: 'About this conversation' })
    await expect(about).toContainText('home folder')
    await shot('folder-about')
    await about.getByRole('button', { name: 'Close' }).click()
    // The keyboard comes out of the tool, so a key has to come twice.
    const hide = slot(page, 'Conversation').getByRole('button', { name: 'Hide' })
    await talk(page).getByRole('main').click()
    await expect
      .poll(() =>
        page.evaluate(
          () => document.activeElement?.shadowRoot?.activeElement instanceof HTMLIFrameElement,
        ),
      )
      .toBe(true)
    await hide.focus()
    await counts(hide)
    await page.keyboard.press('Enter')
    await counts(hide)
    await shot('folder-again')
    await page.keyboard.press('Enter')
    await counts(button)
    await shot('folder-hidden')
    await press()
    await expect(button).toHaveAccessibleName(/^Opening/)
    await shot('opening')
    await expect(button).toHaveAccessibleName(/^Opened/)
    await shot('opened')
    await expect(button).toHaveAccessibleName(/^Open in/)
    desk.editor('code', 'fails')
    await press()
    const failure = slot(page, 'Conversation').locator('.your-editor .attention')
    await expect(failure).toBeVisible()
    await shot('failed')
    desk.without('code')
    await page.reload()
    const menu = page.getByRole('dialog', { name: 'More about this conversation' })
    await pressToOpen(page.getByRole('button', { name: 'More about this conversation' }), menu)
    await expect(menu).toContainText('Flab finds no editor')
    await shot('no-editor')
    desk.editor('code')
  })
  await pictures(null, undefined, async (page, shot) => {
    await expect(why(page)).toBeVisible()
    await shot('no-desktop')
    await pressToOpen(
      why(page),
      page.getByRole('dialog', { name: 'Why the folder can’t open in your editor' }),
    )
    await shot('no-desktop-why')
  })
  await pictures(':none', undefined, async (page, shot, bench, desk) => {
    const address = new URL(page.url()).hash
    const choice = page.getByRole('combobox', { name: 'Your editor' })
    desk.editor('codium')
    await goTo(page, 'settings/look/editor')
    await choice.selectOption('vscodium')
    await expect(page.getByRole('button', { name: /^Undo/ })).toBeVisible()
    await shot('setting')
    desk.without('codium')
    await page.reload()
    await expect(choice.getByRole('option', { name: 'VSCodium, not available' })).toHaveCount(1)
    await shot('setting-gone')
    bench.changeSettings({ editor: undefined })
    await goTo(page, address)
  })
} finally {
  await browser.close()
}
