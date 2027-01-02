/** The colours of code, in an answer and in a change. */
import { readdirSync, readFileSync } from 'node:fs'
import { codeStyle } from '@forkline/flab-tool/code'
import { colours, languageOf, languageOfFile, pieces } from '@forkline/flab-tool/syntax'
import { expect, test } from '@playwright/test'
import { parse } from 'yaml'
import { readTheme } from '../shell/src/theme-file.ts'
import { expectReadable } from './look.ts'

/** What has a colour, each as `kind:text`. */
function coloursOf(name: string, source: string, from = 0) {
  const language = languageOf(name)
  if (!language) return
  return [...pieces(source, language, from)].map(
    ({ kind, from, to }) => `${kind}:${source.slice(from, to)}`,
  )
}

test('the languages that agents write have their colours', () => {
  expect(
    coloursOf('ts', "const a = round('x', 1.5) // no `end`\n/* to\n here */ new Map()"),
  ).toEqual([
    'k:const',
    'f:round',
    "s:'x'",
    'n:1.5',
    'c:// no `end`',
    'c:/* to\n here */',
    'k:new',
    'f:Map',
  ])
  expect(coloursOf('TSX', '`a\n$b` /x/')).toEqual(['s:`a\n$b`'])
  expect(coloursOf('rust', `fn f<'a>(x: &'a str) { r#"a"b"#; '"'; '\\n'; "two\nlines" }`)).toEqual([
    'k:fn',
    'k:str',
    's:r#"a"b"#',
    `s:'"'`,
    "s:'\\n'",
    's:"two\nlines"',
  ])
  expect(coloursOf('python', 'def f(x): # a "b"\n  """long\n"text" """\n  return None')).toEqual([
    'k:def',
    'f:f',
    'c:# a "b"',
    's:"""long\n"text" """',
    'k:return',
    'n:None',
  ])
  expect(coloursOf('bash', 'if [ $# -gt 1 ]; then echo "$a" $b # it\'s\nfi')).toEqual([
    'k:if',
    'n:$#',
    'n:1',
    'k:then',
    'k:echo',
    's:"$a"',
    'n:$b',
    "c:# it's",
    'k:fi',
  ])
  expect(coloursOf('sql', "SELECT count(*) FROM t -- all\nWHERE a = 'b'")).toEqual([
    'k:SELECT',
    'f:count',
    'k:FROM',
    'c:-- all',
    'k:WHERE',
    "s:'b'",
  ])
  expect(coloursOf('yaml', '# one\n- name: "a: b"\n  port: 80')).toEqual([
    'c:# one',
    'f:- name',
    's:"a: b"',
    'f:  port',
    'n:80',
  ])
  expect(coloursOf('toml', '[a]\nb = "c" # d')).toEqual(['k:[a]', 'f:b', 's:"c"', 'c:# d'])
  expect(coloursOf('json', '{"a": "b", "c": [-1, true]}')).toEqual([
    'f:"a"',
    's:"b"',
    'f:"c"',
    'n:-1',
  ])
  expect(coloursOf('css', 'a { color: #fff; } /* x */ @media')).toEqual([
    'f:color',
    'n:#fff',
    'c:/* x */',
    'k:@media',
  ])
  expect(coloursOf('html', '<!-- a --><p class="b">if</p>')).toEqual([
    'c:<!-- a -->',
    'k:<p',
    'f:class',
    's:"b"',
    'k:>',
    'k:</p',
    'k:>',
  ])
  expect(coloursOf('diff', '--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same')).toEqual([
    'c:--- a',
    'c:+++ b',
    'c:@@ -1 +1 @@',
    'del:-old',
    'add:+new',
  ])
})

test('a page has the colours of its tags and of the code in it', () => {
  const source =
    '<!-- a --><script lang="ts">\nlet a = `b` // c\n</script>\n<p>don\'t, see http://x</p>'
  expect(coloursOf('svelte', source)).toEqual([
    'c:<!-- a -->',
    'k:<script',
    's:"ts"',
    'k:let',
    's:`b`',
    'c:// c',
    'k:</script',
    'k:<p',
    'k:</p',
  ])
})

/** The colours of a file with these lines, each as `kind:words`. */
function linesOf(path: string, ...lines: string[]) {
  const language = languageOfFile(path)
  if (!language) throw new Error(path)
  const read = colours(
    lines.map((line) => ({
      kind: line[0] === '+' ? 'added' : line[0] === '-' ? 'removed' : 'same',
      text: line.slice(1),
    })),
    language,
  )
  // From the last to the first, because a person can go to any of them.
  return lines
    .map((line, index) => {
      const words = ({ kind, from, to }: ReturnType<typeof read>[number]) =>
        `${kind}:${line.slice(1).slice(from, to)}`
      return () => read(index).map(words).join(' ')
    })
    .toReversed()
    .map((line) => line())
    .toReversed()
}

test('a line of a file has its colours, also of what began in an earlier one', () => {
  expect(
    linesOf('src/a.ts', " const a = f('x // y') // 1", ' /* one', ' const', ' two */ 3', " don't"),
  ).toEqual(["k:const f:f s:'x // y' c:// 1", 'c:/* one', 'c:const', 'c:two */ n:3', "s:'t"])
  expect(linesOf('b.py', ' def f(): # no', ' """long', ' text"""')).toEqual([
    'k:def f:f c:# no',
    's:"""long',
    's:text"""',
  ])
  expect(
    linesOf('README.md', ' # Shop', ' Run `npm test`.', ' ```', ' # no', ' ```', ' x'),
  ).toEqual(['k:# Shop', 's:`npm test`', 's:```', 's:# no', 's:```', ''])
  expect(linesOf('deep/Dockerfile', ' FROM a # b')).toEqual(['k:FROM c:# b'])
  for (const path of ['notes.txt', 'LICENSE', 'a/b.constructor'])
    expect(languageOfFile(path), path).toBeUndefined()
})

test('what a change removes has no part in the colours of what it adds', () => {
  expect(linesOf('a.ts', '-/* before', '+let a', ' let b', '-*/ 1', '+2')).toEqual([
    'c:/* before',
    'k:let',
    'k:let',
    'c:*/ n:1',
    'n:2',
  ])
  // Nobody reads such a line, and it can be a whole file.
  expect(linesOf('a.ts', ` ${'1 '.repeat(1_001)}`, ' 1')).toEqual(['', 'n:1'])
})

for (const file of readdirSync(`${import.meta.dirname}/../themes`))
  test(`${file}: each colour of code can be read on all that is behind it`, async ({ page }) => {
    const text = readFileSync(`${import.meta.dirname}/../themes/${file}`, 'utf8')
    const colors = Object.entries(readTheme(parse(text)).variables)
      .map(([name, value]) => `${name}: ${value};`)
      .join('\n')
    const words = ['c', 'k', 's', 'n', 'f'].map((kind) => `<span class="is-${kind}">${kind}</span>`)
    const line = words.join('')
    const fills = ['', 'added', 'removed'].map(
      (side) =>
        `<div style="background: var(--flab-${side || 'quiet'}-fill)" class="${side}"><p>${line}</p><p class="differs">${line}</p></div>`,
    )
    const lines = ['panel', 'code'].map(
      (surface) => `<div style="background: var(--flab-${surface})">${fills.join('')}</div>`,
    )
    await page.setContent(
      `<style>:root { ${colors} } body { background: var(--flab-background); color: var(--flab-text) } ${codeStyle}</style>${lines.join('')}`,
    )
    await expectReadable(page, 50)
  })

test('what nobody knows has no colours', () => {
  for (const name of ['', 'text', 'klingon', 'constructor', '__proto__'])
    expect(languageOf(name)).toBe(undefined)
})

test('no code takes longer than its length, whatever it repeats', () => {
  const names =
    'ts c java rust go php python ruby bash sql lua haskell yaml toml json css html svelte markdown diff'
  const parts = ['"', "'", '`', '/*', '"""', "'''", '<!--', 'r#"', '\\', '- ', ' ', '\t', 'a', '1']
  parts.push('a ', '"a" ', '-', '#', '<', '=', ' a', '\n ', '\n[', '."', "\\'", 'é', '$', '/')
  parts.push('```', '```\n', '[[', '--[[', '<a', "'\n", "\\'\n")
  for (const name of names.split(' ')) {
    const language = languageOf(name)
    if (!language) throw new Error(name)
    for (const part of parts) {
      const source = part.repeat(100_000 / part.length)
      const began = performance.now()
      let last = 0
      for (const { to } of pieces(source, language)) {
        last = to
      }
      expect(last).toBeLessThanOrEqual(source.length)
      // A normal one takes a few milliseconds. What grows with the square takes seconds.
      expect(performance.now() - began, `${name}: ${part}`).toBeLessThan(700)
    }
  }
})
