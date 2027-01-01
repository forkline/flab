import { expect, type Frame } from '@playwright/test'
import { partsOf } from '../shell/src/form/told.ts'
import { openedByItself } from '../tool/src/address.ts'
import { test } from './pressing.ts'
import { openTry } from './try.ts'

/** What a person reads of a piece of Markdown. */
const reads = (frame: Frame, source: string, canOpen = true) =>
  frame.evaluate(
    ([source, canOpen]) => {
      const options = canOpen ? { onLink() {} } : {}
      const block = window.blocks.text(document.body, options)
      block.show(source as string)
      const words = block.element.querySelector('.flab-words')?.textContent
      block.remove()
      return words
    },
    [source, canOpen] as const,
  )

/** How many links a piece of Markdown gives a person to press. */
const linksIn = (frame: Frame, source: string) =>
  frame.evaluate((source) => {
    const block = window.blocks.text(document.body, { onLink() {} })
    block.show(source)
    const count = block.element.querySelectorAll('a').length
    block.remove()
    return count
  }, source)

test('an address with a name before its host says where it goes', async ({ page }) => {
  const frame = await openTry(page)
  for (const canOpen of [true, false]) {
    expect(await reads(frame, 'http://localhost:3000@example.org/', canOpen)).toBe(
      'http://localhost:3000@example.org/ (goes to example.org)',
    )
    expect(await reads(frame, '<http://user:secret@example.org:8080/>', canOpen)).toBe(
      'http://user:secret@example.org:8080/ (goes to example.org:8080)',
    )
    expect(await reads(frame, '[the manual](http://a@example.org/)', canOpen)).toBe(
      'the manual (http://a@example.org/) (goes to example.org)',
    )
  }
  // The one of a mail has no host to say, and no name before it.
  expect(await reads(frame, 'a@example.org')).toBe('a@example.org')
})

test('words count as the address only as they are drawn', async ({ page }) => {
  const frame = await openTry(page)
  for (const [source, shown] of [
    ['[http://a.example/*x*](http://a.example/*x*)', 'http://a.example/x (http://a.example/*x*)'],
    // The browser writes `*` in a host as `%2A`.
    [
      '[http://goo**gle**.example/](http://goo**gle**.example/)',
      'http://google.example/ (http://goo%2A%2Agle%2A%2A.example/)',
    ],
    [
      '[http://a.example/~~no~~](http://a.example/~~no~~)',
      'http://a.example/no (http://a.example/~~no~~)',
    ],
    ['[**http://a.example/**](http://a.example/)', 'http://a.example/'],
    ['[`http://a.example/`](http://a.example)', 'http://a.example/'],
    ['[http://a.example/?a&amp;b](http://a.example/?a&b)', 'http://a.example/?a&b'],
    // A line break parts the words, with two spaces or with a backslash before it.
    [
      '[http://good.example.  \nevil.example/](http://good.example.evil.example/)',
      'http://good.example. evil.example/ (http://good.example.evil.example/)',
    ],
    [
      '[**http://good.example.\\\nevil.example/**](http://good.example.evil.example/)',
      'http://good.example. evil.example/ (http://good.example.evil.example/)',
    ],
  ] as const) {
    expect(await reads(frame, source), source).toBe(shown)
  }
})

test('an address that the browser reads in another way shows how', async ({ page }) => {
  const frame = await openTry(page)
  for (const [source, target] of [
    // A host with percent signs.
    ['[http://%65xample.org/](http://%65xample.org/)', 'http://example.org/'],
    // A backslash counts as a slash.
    ['http://good.example\\@evil.example/', 'http://good.example/@evil.example/'],
    // A space, and characters that draw nothing or turn the text.
    ['[http://a.example/a b](<http://a.example/a b>)', 'http://a.example/a%20b'],
    ['http://good\u200b.example/', 'http://good.example/'],
    ['http://good\u00ad.example/', 'http://good.example/'],
    ['[http://a.example/\u202etxt](http://a.example/\u202etxt)', 'http://a.example/%E2%80%AEtxt'],
  ] as const) {
    expect(await reads(frame, source), JSON.stringify(source)).toContain(` (${target})`)
  }
  // Alone, Markdown makes no link of a host with percent signs, so there is nothing to press.
  expect(await linksIn(frame, 'http://%65xample.org/')).toBe(0)
  expect(await reads(frame, 'http://%65xample.org/')).toBe('http://%65xample.org/')
  // A host in other letters.
  expect(await reads(frame, 'https://b\u0430nk.example/')).toMatch(
    / \(https:\/\/xn--[\w-]+\.example\/\)$/,
  )
  // What turns the text is shown as what it is.
  const turned = '[http://a.example/\u202etxt](http://a.example/\u202etxt)'
  expect(await reads(frame, turned)).toContain('⟨202E⟩')
})

test('what a connector says to do has the same rule', () => {
  const links = (text: string) =>
    partsOf(text).flatMap((part) => (part.is === 'link' ? [[part.text, part.to]] : []))
  expect(links('Make a token at https://example.com/settings, then https://example.org.')).toEqual([
    ['https://example.com/settings', undefined],
    ['https://example.org', undefined],
  ])
  // A name before the host is never one to press, and the text stays.
  for (const address of [
    'https://example.com@evil.example/settings',
    'https://example.com:443@evil.example',
    'https://user:secret@evil.example',
  ]) {
    const text = `Go to ${address}, or to ${address}.`
    expect(partsOf(text), address).toEqual([{ is: 'words', text }])
  }
  // Where the words don't say where it leads, the target stands beside them.
  for (const [address, to] of [
    ['https://good.example\\@evil.example/', 'https://good.example/@evil.example/'],
    ['https://%65xample.org/', 'https://example.org/'],
    ['https://good\u200b.example/', 'https://good.example/'],
    ['https://a.example/\u202etxt', 'https://a.example/%E2%80%AEtxt'],
  ]) {
    expect(links(`See ${address} now`), JSON.stringify(address)).toEqual([[address, to]])
  }
  expect(links('See https://b\u0430nk.example/ now')[0]?.[1]).toMatch(/^https:\/\/xn--/)
})

test('the browser opens by itself only a web address without a name before its host', () => {
  expect(openedByItself('https://example.com/pull/1')?.href).toBe('https://example.com/pull/1')
  expect(openedByItself('http://example.com')?.href).toBe('http://example.com/')
  for (const address of [
    'https://github.com@evil.example/pull/1',
    'https://user:secret@evil.example/',
    'javascript:alert(1)',
    'not an address',
    undefined,
  ]) {
    expect(openedByItself(address), String(address)).toBeUndefined()
  }
})
