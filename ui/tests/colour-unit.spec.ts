/** The colours of code in an answer. */
import { expect, test } from '@playwright/test'
import { languageOf, pieces } from '../tools/conversation/src/colour.ts'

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

test('what nobody knows has no colours', () => {
  for (const name of ['', 'text', 'klingon', 'constructor', '__proto__'])
    expect(languageOf(name)).toBe(undefined)
})

test('no code takes longer than its length, whatever it repeats', () => {
  const names = 'ts c java rust go php python ruby bash sql lua yaml toml json css html diff'
  const parts = ['"', "'", '`', '/*', '"""', "'''", '<!--', 'r#"', '\\', '- ', ' ', '\t', 'a', '1']
  parts.push('a ', '"a" ', '-', '#', '<', '=', ' a', '\n ', '\n[', '."', "\\'", 'é', '$', '/')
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
