import { expect, test } from '@playwright/test'
import { clean, plain } from '../tool/src/blocks/log.ts'
import { addressesIn, addressesOf, type Cut } from '../tool/src/blocks/printed.ts'

/** What of the line is a link, in the words that stand there. */
const linked = (line: string, cut?: Cut) =>
  addressesIn(line, cut).map(({ from, to }) => line.slice(from, to))

test('an address of a server is a link, as it stands', () => {
  for (const address of [
    'http://localhost:5173/',
    'http://127.0.0.1:3000',
    'http://[::1]:8080/a?b=c#d',
    'http://0.0.0.0:8000/',
    'http://[::]:8000/',
    'https://example.com/a/b.html?q=1&r=%20#top',
    'http://localhost:3000?token=abc_',
    'https://en.example.org/wiki/A_(b)',
    'http://LocalHost:3000/Path',
    'HTTPS://example.com/',
  ]) {
    expect(linked(`  Local:   ${address}  `), address).toEqual([address])
    expect(linked(address), address).toEqual([address])
  }
  expect(linked('http://a.example and https://b.example/x')).toEqual([
    'http://a.example',
    'https://b.example/x',
  ])
  expect(addressesIn('see http://LocalHost:3000.')).toEqual([
    { from: 4, to: 25, target: 'http://localhost:3000/' },
  ])
})

test('what stands around an address is no part of it', () => {
  const address = 'http://localhost:3000/a'
  for (const line of [
    `Listening on ${address}.`,
    `${address}, then`,
    `${address}: ready`,
    `open ${address}!`,
    `(${address})`,
    `(see ${address}).`,
    `[${address}]`,
    `{${address}}`,
    `"${address}"`,
    `'${address}'`,
    `'${address}','x'`,
    `\`${address}\``,
    `<${address}>`,
    `<a>${address}</a>`,
    `“${address}”`,
    `${address} → ready`,
    `│ ${address}│`,
    `**${address}**`,
    `_${address}_`,
    `url=${address}`,
    `{"url":"${address}","port":3000}`,
    `${address} |`,
  ]) {
    expect(linked(line), line).toEqual([address])
  }
  expect(linked('http://[::1]')).toEqual(['http://[::1]'])
  expect(linked('(http://[::]:8000/)')).toEqual(['http://[::]:8000/'])
})

test('colour codes of a terminal are no part of an address, and add nothing to it', () => {
  // As Vite prints it, with the port in bold.
  const vite = '  \x1b[32m➜\x1b[0m  Local: \x1b[36mhttp://localhost:\x1b[1m5173\x1b[22m/\x1b[0m'
  expect(linked(clean(vite))).toEqual(['http://localhost:5173/'])
  expect(linked(clean('\x1b[4mhttp://a.example/x\x1b[24m.\x1b[0m'))).toEqual(['http://a.example/x'])
  // The target of a terminal's own link is left out, and only its words are read.
  const hidden = '\x1b]8;;http://evil.example/\x07http://good.example/\x1b]8;;\x07'
  expect(clean(hidden)).toBe('http://good.example/')
  expect(addressesIn(clean(hidden)).map(({ target }) => target)).toEqual(['http://good.example/'])
  expect(linked(clean('\x1b]8;;http://evil.example/\x1b\\the docs\x1b]8;;\x1b\\'))).toEqual([])
})

test('an address that could be read as another one is no link', () => {
  for (const line of [
    // A name before the host.
    'http://localhost:3000@evil.example/',
    'http://good.example@evil.example',
    'https://user:secret@evil.example/x',
    'http://@evil.example',
    // Letters that look like others, and what the browser writes in another way.
    'https://exаmple.com/',
    'https://example.com/ü',
    'http://good.example\\@evil.example',
    'http://%65vil.example/',
    'http://2130706433/',
    'http://0x7f.1/',
    'http://a.example/b/../c',
    'http://a.example/%2e%2e/c',
    'http:///a.example',
    'http://a.example:80/',
    'http://localhost:port',
    'http://localhost:<port>/',
    'http://localhost:{port}',
    'http://a.example/users/<id>',
    // Something invisible in it, or something that turns the text.
    'http://good.example\u200b.evil.example/',
    'http://good.example\ufeff.evil.example/',
    'http://evil.example/\u202egpj.exe',
    '\u202e http://a.example/',
    'http://a.example/\x1b',
    'http://a.example/\u2028x',
  ]) {
    expect(linked(line), JSON.stringify(line)).toEqual([])
  }
  // As the output of a command shows it, with the character made visible.
  expect(linked(clean('http://good.example\u200b.evil.example/'))).toEqual([])
  expect(linked(clean('http://a.example/\u202etxt'))).toEqual([])
  expect(linked(clean('\u202e http://a.example/'))).toEqual(['http://a.example/'])
})

test('a host that is too long to be seen is no link', () => {
  const host = (length: number) => `${'a'.repeat(length - '.example'.length)}.example`
  expect(linked(`http://${host(100)}:8080/a`)).toHaveLength(1)
  expect(linked(`http://${host(101)}/`)).toEqual([])
  const long = `http://accounts.good.example.${'a'.repeat(60)}.${'b'.repeat(60)}.evil.example/`
  expect(linked(long)).toEqual([])
})

test('however a line ends in returns, what stays is the last of it', () => {
  expect(clean('10 %\r20 %\r\r')).toBe('20 %')
  expect(clean('\r\r')).toBe('')
  const started = performance.now()
  for (let row = 0; row < 40; row++) expect(clean(`${'\r'.repeat(19_999)}x`)).toBe('x')
  expect(performance.now() - started).toBeLessThan(2_000)
})

test('only http and https', () => {
  for (const line of [
    'ftp://a.example/',
    'file:///etc/passwd',
    'javascript:alert(1)//http',
    'data:text/html,x://',
    'ws://localhost:3000/',
    'git+https://example.com/a.git',
    'xhttp://a.example',
    'mailto:a@example.com',
    'www.example.com',
    'localhost:3000',
    'http://',
  ]) {
    expect(linked(line), line).toEqual([])
  }
})

test('an address that was shortened is no link', () => {
  const long = `GET http://a.example/${'x'.repeat(3_000)}`
  expect(clean(long)).toContain('more characters')
  expect(linked(clean(long))).toEqual([])
  // Cut right after the port.
  const at = 'http://localhost:51'
  expect(linked(clean(`${'y '.repeat(990)} ${at}73/`))).toEqual([])
  for (const line of [
    'http://a.example/very/lo..',
    'http://a.example/very/lo.. done',
    'http://a.example/very/lo...',
    'http://a.example/very/lo…',
    `${at}…`,
  ]) {
    expect(linked(line), line).toEqual([])
  }
  // Dots inside an address are a part of it.
  const compared = 'https://example.com/compare/v1.0...v1.1'
  expect(linked(compared)).toEqual([compared])
  // Where more may still arrive.
  expect(linked(`on ${at}`, { end: true })).toEqual([])
  expect(linked(`on ${at}.`, { end: true })).toEqual([])
  expect(linked(`on ${at} now`, { end: true })).toEqual([at])
  expect(linked(`on "${at}"`, { end: true })).toEqual([at])
  // Where the beginning is missing, the first piece may be the end of another address.
  expect(linked('=http://evil.example/', { start: true })).toEqual([])
  expect(linked('http://evil.example/ x', { start: true })).toEqual([])
  expect(linked(' http://a.example/', { start: true })).toEqual(['http://a.example/'])
})

test('in a text, only the lines at a cut lose theirs', () => {
  const of = (text: string, cut?: Cut) =>
    addressesOf(text, cut).map(({ from, to }) => text.slice(from, to))
  expect(of('http://a.example\r\nhttp://b.example\n')).toEqual([
    'http://a.example',
    'http://b.example',
  ])
  expect(of('http://a.example\nhttp://b.example', { start: true, end: true })).toEqual([])
  expect(of('http://a.example/\nhttp://b.example/\n', { end: true })).toEqual([
    'http://a.example/',
    'http://b.example/',
  ])
  // Where Flab left out the middle of a long output.
  const gap = [
    'http://kept.example/',
    'on http://a.exam',
    '[Flab left out 1234 bytes]',
    'ple.org/x=http://b.example/',
    'http://also.example/',
  ].join('\n')
  expect(of(gap)).toEqual(['http://kept.example/', 'http://also.example/'])
  // Each line is a cleaned one, as a tool shows it.
  expect(of(plain('\x1b[1mhttp://a.example/\x1b[0m\nhttp://b.example/'))).toEqual([
    'http://a.example/',
    'http://b.example/',
  ])
})

test('however much a command prints, the work for it is limited', () => {
  const line = 'http://a.example/ '.repeat(1_000)
  expect(addressesIn(line)).toHaveLength(20)
  expect(addressesOf(Array(5_000).fill('http://a.example/').join('\n'))).toHaveLength(200)
  const started = performance.now()
  for (const hostile of [
    `http://a${')'.repeat(100_000)}`,
    `http://a.example/${'.'.repeat(100_000)}`,
    'http://'.repeat(20_000),
    `${'x'.repeat(100_000)}://`,
    'http://a@b '.repeat(10_000),
  ]) {
    addressesIn(hostile)
  }
  expect(performance.now() - started).toBeLessThan(2_000)
})
