/** The word at the caret, what fits it, and the card of a file. */
import { expect, test } from '@playwright/test'
import { canBeWritten, commandsFor, wordAt, writtenPath } from '../shell/src/talk/at-caret.ts'
import { cardOfFile, isPicture } from '../shell/src/talk/file-card.ts'

test('a word begins after a space, and a path is no command', () => {
  const at = (text: string) => wordAt(text.replace('|', ''), text.indexOf('|'))
  expect(at('/re|view it')).toEqual({ sign: '/', letters: 're', start: 0, end: 7, isFirst: true })
  expect(at('see\n@a/b|')).toEqual({ sign: '@', letters: 'a/b', start: 4, end: 8, isFirst: false })
  expect(at('\n /|')).toMatchObject({ letters: '', isFirst: true })
  for (const no of ['|/review', 'me@home|', '/home/me|', '/home|/me', 'a/b|', '/review |', '', '|'])
    expect(at(no), no).toBeUndefined()
})

test('a name that begins with the letters comes first, then one with a word that does', () => {
  const names = ['unreviewed', 'code-review', 'Review', 'commit', 'Review']
  expect(commandsFor(names, 'rev')).toEqual(['Review', 'code-review', 'unreviewed'])
  expect(commandsFor(names, '')).toEqual(['unreviewed', 'code-review', 'Review', 'commit'])
})

test('a path is written so that it is one word, or not at all', () => {
  expect([writtenPath('a.ts'), writtenPath('a b.ts')]).toEqual(['@a.ts', '@"a b.ts"'])
  expect(['a"b', 'a b', 'a "b', 'a\u202eb'].map(canBeWritten)).toEqual([true, true, false, false])
})

const size = (text: string | undefined) => new TextEncoder().encode(text).length

test('the card of a file keeps to what a card can have, in whole characters', async () => {
  const file = (text: BlobPart, name = 'a\nb.txt') => new File([text], name)
  expect(await cardOfFile(file('\ufeffx'))).toEqual({ title: 'File: a b.txt', text: '\ufeffx' })
  for (const shift of ['', 'a', 'ab', 'abc']) {
    const long = shift + '𝄞'.repeat(6000)
    const card = await cardOfFile(file(long))
    if (typeof card === 'string') throw new Error(card)
    expect(card.whole).toBe(long)
    expect(card).not.toHaveProperty('lost')
    expect(size(card.text)).toBeLessThanOrEqual(20 * 1024)
    const left = Number(/left out (\d+) bytes/.exec(card.text)?.[1])
    const [begin = '', end = ''] = card.text.split(/\n\[… .* …\]\n/)
    expect(size(begin) + size(end) + left).toBe(size(long))
    expect(long.startsWith(begin) && long.endsWith(end)).toBe(true)

    const huge = await cardOfFile(file(shift + '𝄞'.repeat(60_000)))
    if (typeof huge === 'string') throw new Error(huge)
    expect(size(huge.whole)).toBeLessThanOrEqual(200_000)
    expect(size(huge.text)).toBeLessThanOrEqual(20 * 1024)
    expect(huge.lost).toBeGreaterThan(40_000)
  }
  expect(await cardOfFile(file(''))).toContain('is empty')
  for (const binary of [new Uint8Array([0]), new Uint8Array([255, 254])])
    expect(await cardOfFile(file(binary))).toContain('neither a picture nor text')
})

test('a file without a type is a picture if its name says so', () => {
  const is = (name: string, type = '') => isPicture(new File([], name, { type }))
  expect([is('a.PNG'), is(''), is('a', 'image/png')]).toEqual([true, true, true])
  expect([is('a.md'), is('png'), is('a.png', 'text/plain')]).toEqual([false, false, false])
})
