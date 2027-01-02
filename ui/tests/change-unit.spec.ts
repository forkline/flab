/** What the lines of a change are, before they are on the page. */
import { type Syntax, syntaxOf } from '@forkline/flab-tool/syntax'
import { expect, test } from '@playwright/test'
import { filesOf, isLine, pairsOf } from '../tools/change/src/files.ts'
import { keyOf, spotAt, spotOf, textOf, titleOf } from '../tools/change/src/spots.ts'

const patch = (...lines: string[]) =>
  [
    'diff --git a/a.js b/a.js',
    'index 1111111..2222222 100644',
    '--- a/a.js',
    '+++ b/a.js',
    ...lines,
    '',
  ].join('\n')
const listed = [{ path: 'a.js', change: 'changed' as const, added: 1, removed: 1 }]
const read = (text: string, ignoresSpace = false) => {
  const [file] = filesOf(listed, text, ignoresSpace)
  if (!file) throw new Error('There is no file')
  return file
}

test('lines have their numbers, and what is left out between them is counted', () => {
  const { items, added, removed } = read(
    patch('@@ -11,2 +11,3 @@', ' a', '+b', ' c', '@@ -30,2 +31,1 @@ function x()', '-d', ' e'),
  )
  expect(items.map((item) => (item.kind === 'gap' ? item.lines : item.kind))).toEqual([
    10,
    'same',
    'added',
    'same',
    17,
    'removed',
    'same',
  ])
  expect(items.filter(isLine).map(({ before, after }) => [before, after])).toEqual([
    [11, 11],
    [undefined, 12],
    [12, 13],
    [30, undefined],
    [31, 31],
  ])
  expect({ added, removed }).toEqual({ added: 1, removed: 1 })
})

test('a line stands beside the one that replaced it, with the words that differ', () => {
  const { items } = read(
    patch(
      '@@ -1,2 +1,3 @@',
      '-const sum = add(round(price), count)',
      '-return money(sum)',
      '+// Something new comes first.',
      '+const sum = add(price, count)',
      '+return money(round(sum))',
    ),
  )
  const pairs = pairsOf(items).map((pair) =>
    pair.kind === 'pair' ? [pair.left?.before, pair.right?.after] : pair.kind,
  )
  expect(pairs).toEqual([
    [undefined, 1],
    [1, 2],
    [2, 3],
  ])
  const marked = items.filter(isLine).map(({ text, differs }) => differs && text.slice(...differs))
  expect(marked).toEqual(['round(price)', 'sum', undefined, 'price', 'round(sum)'])
})

test('lines that differ only in white space are left out when one wants that', () => {
  const text = patch('@@ -1,3 +1,3 @@', '-  a', '-b', '+    a', '+c', ' d')
  expect(read(text).removed).toBe(2)
  const { items, added, removed } = read(text, true)
  expect({ added, removed }).toEqual({ added: 1, removed: 1 })
  expect(items[0]).toMatchObject({ kind: 'same', text: '    a' })
  const only = read(patch('@@ -1,1 +1,1 @@', '-  a', '+a'), true)
  expect(only.items).toEqual([{ kind: 'note', text: 'Only white space changed.' }])
})

test('a file without lines says why', () => {
  const [picture, secret, cut] = filesOf(
    [
      { path: 'a.png', change: 'added', binary: true },
      { path: 'large.csv', change: 'changed', not_shown: true },
      { path: 'z.js', change: 'changed', added: 4, removed: 0 },
    ],
    '',
    false,
  )
  expect(picture?.items[0]).toMatchObject({ text: 'This file has no text to show.' })
  expect(secret?.items[0]).toMatchObject({ text: expect.stringContaining('keeps no content') })
  expect(cut).toMatchObject({ added: 4, removed: 0 })
})

/** The parts of a text with several lines, as `part:words`. */
function partsOf(path: string, ...lines: string[]) {
  const syntax = syntaxOf(path) as Syntax
  let open: ReturnType<Syntax['read']>['open']
  return lines.map((line) => {
    const read = syntax.read(line, open)
    open = read.open
    return read.pieces.map(({ from, to, part }) => `${part}:${line.slice(from, to)}`).join(' ')
  })
}

test('code has its parts, also over several lines', () => {
  expect(
    partsOf('a.ts', "const a = f('x // y') // 1", '/* one', 'const', 'two */ 3', "don't"),
  ).toEqual([
    "word:const call:f string:'x // y' comment:// 1",
    'comment:/* one',
    'comment:const',
    'comment:two */ number:3',
    '',
  ])
  expect(partsOf('b.py', 'def f(): # no', '"""long', 'text"""')).toEqual([
    'word:def call:f comment:# no',
    'string:"""long',
    'string:text"""',
  ])
  expect(partsOf('README.md', '# Shop', 'Run `npm test`.', '```', '# no', '```', 'x')).toEqual([
    'word:# Shop',
    'string:`npm test`',
    'string:```',
    'string:# no',
    'string:```',
    '',
  ])
  expect(syntaxOf('notes.txt')).toBeUndefined()
})

test('a comment is on lines of one side, and found again only while they are the same', () => {
  const text = patch('@@ -1,3 +1,3 @@', ' one', '-two', '+2', ' three', '@@ -9 +9 @@', '-x', '+y')
  const file = read(text)
  const all = file.items.filter(isLine)
  const [one, two, three] = [all[0], all[2], all[3]]
  if (!one || !two || !three) throw new Error('There are no lines')
  const both = spotOf(file, three, one, 'both')
  expect(textOf(both)).toBe(' one\n-two\n+2\n three')
  expect(titleOf(both)).toBe('a.js, lines 1–3')
  expect(textOf(spotOf(file, one, three, 'after'))).toBe(' one\n+2\n three')
  const gone = spotOf(file, all[1] ?? one, all[1] ?? one, 'before')
  expect(titleOf(gone)).toBe('a.js, removed line 2')
  // Not over the lines that are left out.
  expect(spotOf(file, one, all[5] ?? one, 'both').lines).toHaveLength(4)
  const key = keyOf(spotOf(file, two, two, 'both'))
  expect(spotAt([read(text)], key)?.lines).toHaveLength(1)
  expect(spotAt([read(text.replace('+2', '+22'))], key)).toBeUndefined()
  expect(spotAt([file], 'nonsense')).toBeUndefined()
})
