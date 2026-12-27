import { expect } from '@playwright/test'
import { test } from './pressing.ts'

/** A list with two groups, as that of the runs: the row is covered, and then goes to the other one. */
const tool = `<section id="working"><button type="button">Answer right</button></section>
<section id="waiting" hidden>
  <button type="button" onclick="this.dataset.pressed = 'yes'">Answer right</button>
</section>
<div id="cover" style="position: fixed; inset: 0"></div>`

test('a press finds a row that went to another group while the pointer was on its way', async ({
  page,
}) => {
  await page.setContent('<iframe></iframe>')
  await page.locator('iframe').evaluate((frame: HTMLIFrameElement, html) => {
    frame.srcdoc = html
  }, tool)
  const inside = page.frameLocator('iframe')
  await expect(inside.locator('#cover')).toBeAttached()
  const row = inside.getByRole('button', { name: 'Answer right' })
  const pressed = row.click()
  // The pointer is on its way to the row as it was found first.
  await page.waitForTimeout(1_000)
  await inside.locator('body').evaluate((body) => {
    const by = (id: string) => body.querySelector(`#${id}`) as HTMLElement
    by('working').hidden = true
    by('waiting').hidden = false
    by('cover').remove()
  })
  await pressed
  await expect(row).toHaveAttribute('data-pressed', 'yes')
})

test('a press finds a row that went to another group after the pointer had arrived on it', async ({
  page,
}) => {
  await page.setContent('<iframe></iframe>')
  await page.locator('iframe').evaluate(
    (frame: HTMLIFrameElement, html) => {
      frame.srcdoc = html
    },
    tool.replace(/<div id="cover".*<\/div>/, ''),
  )
  const inside = page.frameLocator('iframe')
  // It is covered when the press has seen that the pointer is on it, so the press itself waits.
  await inside.locator('body').evaluate(() => {
    let pointed: EventTarget | null | undefined
    let covered = false
    Object.defineProperty(window, 'pointed', {
      set: (target) => {
        pointed = target
      },
      get: () => {
        if (pointed && !covered) {
          covered = true
          const cover = document.createElement('div')
          cover.id = 'cover'
          cover.style.cssText = 'position: fixed; inset: 0'
          document.body.append(cover)
        }
        return pointed
      },
    })
  })
  const row = inside.getByRole('button', { name: 'Answer right' })
  const pressed = row.click()
  await expect(inside.locator('#cover')).toBeAttached()
  await page.waitForTimeout(500)
  await inside.locator('body').evaluate((body) => {
    const by = (id: string) => body.querySelector(`#${id}`) as HTMLElement
    by('working').hidden = true
    by('waiting').hidden = false
    by('cover').remove()
  })
  await pressed
  await expect(row).toHaveAttribute('data-pressed', 'yes')
})

test('a press that was held back from what came over the row looks anew for it', async ({
  page,
}) => {
  await page.setContent('<iframe></iframe>')
  await page.locator('iframe').evaluate(
    (frame: HTMLIFrameElement, html) => {
      frame.srcdoc = html
    },
    tool.replace(/<div id="cover".*<\/div>/, ''),
  )
  const inside = page.frameLocator('iframe')
  // It is covered by the last move of the press itself, after Playwright has looked what is there.
  await inside.locator('body').evaluate(() => {
    let pointed: EventTarget | null | undefined
    let isAhead = false
    Object.defineProperty(window, 'pointed', {
      set: (target) => {
        pointed = target
      },
      get: () => {
        if (pointed && !isAhead) {
          isAhead = true
          const cover = () => {
            const over = document.createElement('div')
            over.id = 'cover'
            over.style.cssText = 'position: fixed; inset: 0'
            document.body.append(over)
          }
          addEventListener('pointermove', cover, { capture: true, once: true })
        }
        return pointed
      },
    })
  })
  const row = inside.getByRole('button', { name: 'Answer right' })
  const pressed = row.click()
  await expect(inside.locator('#cover')).toBeAttached()
  await page.waitForTimeout(500)
  await inside.locator('body').evaluate((body) => {
    const by = (id: string) => body.querySelector(`#${id}`) as HTMLElement
    by('working').hidden = true
    by('waiting').hidden = false
    by('cover').remove()
  })
  await pressed
  await expect(row).toHaveAttribute('data-pressed', 'yes')
})
