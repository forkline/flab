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

/** The button is below the frame, and moves up over its place when the frame gets lower. */
const below = `<style>
  body { margin: 0 }
  iframe { display: block; border: 0; width: 100%; height: 500px }
</style>
<iframe sandbox="allow-scripts" src="http://tool.example/"></iframe>
<button type="button" style="height: 44px" onclick="this.dataset.pressed = 'yes'">Look</button>`

/** Takes the browser long to paint, and nothing else, as in experiment 72. */
const slowToPaint = `<svg width="1300" height="600" style="display: block">
  <filter id="noise"><feTurbulence baseFrequency="0.9" numOctaves="9" /></filter>
  ${'<rect width="1300" height="600" filter="url(#noise)" opacity="0.1" />'.repeat(12)}
</svg>`

test('a press on the page waits until no tool is drawn where it goes any more', async ({
  page,
}) => {
  for (const [host, body] of [
    ['page', below],
    ['tool', '<p>A tool</p>'],
  ]) {
    await page.route(`http://${host}.example/`, (route) =>
      route.fulfill({ contentType: 'text/html', body }),
    )
  }
  await page.goto('http://page.example/')
  await expect(page.frameLocator('iframe').locator('p')).toBeVisible()
  // What is on the screen is drawn.
  await page.waitForTimeout(500)
  await page.evaluate((slow) => {
    ;(document.querySelector('iframe') as HTMLElement).style.height = '100px'
    document.body.insertAdjacentHTML('beforeend', slow)
  }, slowToPaint)
  const button = page.getByRole('button', { name: 'Look' })
  await button.click()
  await expect(button).toHaveAttribute('data-pressed', 'yes')
})
