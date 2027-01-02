import type { Frame } from '@playwright/test'
import { expect } from '@playwright/test'
import { test } from './pressing.ts'
import { openTry } from './try.ts'

const said = (frame: Frame) => frame.evaluate(() => window.said)

/** A log in which a press on an address is said. */
const makeLog = (frame: Frame, options: { keep?: number } = {}) =>
  frame.evaluate((options) => {
    const onLink = (target: string) => window.said.push(target)
    window.block = window.blocks.log(document.body, { label: 'Output', onLink, ...options })
  }, options)

test('an address in a log opens with a press, and copies as before', async ({ page }) => {
  const requests: string[] = []
  const frame = await openTry(page)
  page.on('request', (request) => requests.push(request.url()))
  await makeLog(frame)
  const text =
    '  Local:   \x1b[36mhttp://localhost:\x1b[1m5173\x1b[22m/\x1b[0m\nsee (http://a.example).\n'
  await frame.evaluate((text) => window.block.add(text), text)
  const log = frame.getByRole('log', { name: 'Output' })
  const links = log.getByRole('link')
  await expect(links).toHaveText(['http://localhost:5173/', 'http://a.example'])
  await expect(links.first()).toHaveAttribute('href', 'http://localhost:5173/')
  await expect(links.first()).toHaveCSS('text-decoration-line', 'underline')

  const rows = log.locator('.flab-line')
  await expect(rows).toHaveText(['  Local:   http://localhost:5173/', 'see (http://a.example).'])
  const selected = await rows.first().evaluate((row) => {
    const selection = row.ownerDocument.getSelection()
    selection?.selectAllChildren(row)
    return selection?.toString()
  })
  expect(selected).toBe('  Local:   http://localhost:5173/')

  // More text leaves a row that stays the same alone, with what is selected in it.
  await frame.evaluate(() => window.block.add('more\n'))
  await expect(rows).toHaveCount(3)
  expect(await frame.evaluate(() => document.getSelection()?.toString())).toBe(selected)
  expect(await said(frame)).toEqual([])
  expect(requests).toEqual([])

  await links.first().click()
  await log.focus()
  await page.keyboard.press('Tab')
  await expect(links.first()).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(links.nth(1)).toBeFocused()
  await page.keyboard.press('Enter')
  // Neither the middle button nor a press with a key opens it by itself.
  await links.nth(1).click({ button: 'middle' })
  await links.nth(1).click({ modifiers: ['ControlOrMeta'] })
  expect(await said(frame)).toEqual([
    'http://localhost:5173/',
    'http://a.example/',
    'http://a.example/',
  ])
  expect(page.context().pages()).toHaveLength(1)
})

test('an address that may go on is no link yet', async ({ page }) => {
  const frame = await openTry(page)
  await makeLog(frame)
  const links = frame.getByRole('link')
  const rows = frame.locator('.flab-line')
  await frame.evaluate(() => window.block.add('on http://localhost:51'))
  await expect(rows).toHaveText(['on http://localhost:51'])
  await expect(links).toHaveCount(0)
  await frame.evaluate(() => window.block.add('73'))
  await expect(rows).toHaveText(['on http://localhost:5173'])
  await expect(links).toHaveCount(0)
  await frame.evaluate(() => window.block.add('\n'))
  await expect(links).toHaveText(['http://localhost:5173'])

  // Where nothing more comes, its end is the end.
  await frame.evaluate(() => window.block.show('on http://a.example'))
  await expect(rows).toHaveText(['on http://a.example'])
  await expect(links).toHaveCount(0)
  await frame.evaluate(() => window.block.change({ ended: true }))
  await expect(links).toHaveText(['http://a.example'])

  // Where the first line begins in the middle.
  await frame.evaluate(() => {
    window.block.change({ startsInside: true })
    window.block.show('http://b.example/\nhttp://c.example/\n')
  })
  await expect(links).toHaveText(['http://c.example/'])

  // Around what Flab left out.
  await frame.evaluate(() => {
    window.block.change({ startsInside: false })
    window.block.show('at http://d.exam\n[Flab left out 9 bytes]\nple/x\nhttp://e.example/\n')
  })
  await expect(links).toHaveText(['http://e.example/'])
})

test('a log stops following its end while the keyboard is on a link', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    document.body.style.cssText = 'display: flex; flex-direction: column; height: 200px'
  })
  await makeLog(frame)
  await frame.evaluate(() => {
    window.block.add(Array.from({ length: 200 }, (_, n) => `line ${n}\n`).join(''))
    window.block.add('at http://a.example/\n')
  })
  const link = frame.getByRole('link')
  await expect(link).toBeInViewport()
  await frame.getByRole('log').focus()
  await page.keyboard.press('Tab')
  await expect(link).toBeFocused()
  await frame.evaluate(() => {
    window.block.add(Array.from({ length: 200 }, (_, n) => `later ${n}\n`).join(''))
  })
  await expect(frame.getByRole('button', { name: '200 new, go to the end' })).toBeVisible()
  await expect(link).toBeFocused()
  await page.keyboard.press('Enter')
  expect(await said(frame)).toEqual(['http://a.example/'])

  // And from under a press that has begun.
  await frame.getByRole('button', { name: '200 new, go to the end' }).click()
  await frame.evaluate(() => window.block.add('at http://b.example/\n'))
  const next = frame.getByRole('link', { name: 'http://b.example/' })
  await expect(next).toBeInViewport()
  await next.hover()
  await page.mouse.down()
  await frame.evaluate(() => {
    window.block.add(Array.from({ length: 200 }, (_, n) => `last ${n}\n`).join(''))
  })
  await expect(frame.getByRole('button', { name: '200 new, go to the end' })).toBeVisible()
  await page.mouse.up()
  expect(await said(frame)).toEqual(['http://a.example/', 'http://b.example/'])
})

test('a press that has begun and the keyboard stay while more is printed', async ({ page }) => {
  const frame = await openTry(page)
  const printed = (from: number, to: number) =>
    Array.from({ length: to - from }, (_, n) => `GET /page/${from + n}\n`).join('')
  const show = (text: string) =>
    frame.evaluate((text) => {
      window.blocks.setPrinted(window.block, text, (target) => window.said.push(target))
    }, text)
  await frame.evaluate(() => {
    window.block = document.body.appendChild(document.createElement('pre'))
  })
  const first = `${printed(0, 3)}on http://a.example/ and\n${printed(3, 8)}`
  await show(first)
  const link = frame.getByRole('link', { name: 'http://a.example/' })
  await link.focus()
  const element = await link.elementHandle()

  // More at the end, with another address.
  await show(`${first}on http://b.example/ too\n`)
  await expect(frame.getByRole('link')).toHaveCount(2)
  await expect(link).toBeFocused()

  // Of a long output only the end is there, and its first line is a part of one.
  const later = `ge/1\n${printed(2, 3)}on http://a.example/ and\n${printed(3, 8)}on http://b.example/ too\n`
  await show(later)
  await expect(link).toBeFocused()
  expect(await link.evaluate((now, before) => now === before, element)).toBe(true)
  expect(await frame.locator('pre').textContent()).toBe(later)

  // Printed again between the press and the letting go.
  await link.hover()
  await page.mouse.down()
  await show(`${later}${printed(9, 12)}`)
  await page.mouse.up()
  expect(await said(frame)).toEqual(['http://a.example/'])
})

test('without somewhere for a press to go, a log has only text', async ({ page }) => {
  const frame = await openTry(page)
  await frame.evaluate(() => {
    window.block = window.blocks.log(document.body, { label: 'Output' })
    window.block.add('on http://a.example/\n')
  })
  await expect(frame.locator('.flab-line')).toHaveText(['on http://a.example/'])
  await expect(frame.getByRole('link')).toHaveCount(0)
})
