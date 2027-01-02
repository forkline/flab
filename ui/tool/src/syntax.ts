/**
 * What the parts of a line of code are, for its colours. It knows comments, texts, numbers and the
 * words of a language, and not its grammar: wrong for a rare line, and fast enough for a long change.
 */

export type Part = 'comment' | 'string' | 'number' | 'word' | 'call' | 'type'

/** From one character of the line to before another. What is between them is plain. */
export interface Piece {
  from: number
  to: number
  part: Part
}

/** What began in an earlier line and goes on in the next one, such as a long comment. */
export interface Open {
  part: 'comment' | 'string'
  end: string
}

export interface Syntax {
  /** The pieces of a line, and what is still open at its end. */
  read(line: string, open?: Open): { pieces: Piece[]; open: Open | undefined }
}

interface Language {
  words?: string
  /** What the rest of a line after it is a comment for. */
  line?: string[]
  /** Comments and texts that can go over several lines, with their ends. */
  long?: [begin: string, end: string, part: Open['part']][]
  quotes?: string
  /** What else belongs to a word, such as `-` in CSS. */
  letters?: string
  /** SQL has its words in any case. */
  anyCase?: boolean
  /** A name with a capital letter is a type. */
  types?: boolean
}

const cComments = { line: ['//'], long: [['/*', '*/', 'comment']] } satisfies Language
const tags = { long: [['<!--', '-->', 'comment']], quotes: '"\'', letters: '-' } satisfies Language

const script =
  'abstract any as async await boolean break case catch class const continue debugger declare default delete do else enum export extends false finally for from function get if implements import in infer instanceof interface is keyof let namespace new null number object of override private protected public readonly return satisfies set static string super switch symbol this throw true try type typeof undefined unknown var void while with yield'

const languages: Record<string, Language> = {
  script: {
    ...cComments,
    long: [...cComments.long, ['`', '`', 'string']],
    words: script,
    quotes: '"\'',
    letters: '$',
    types: true,
  },
  rust: {
    ...cComments,
    words:
      'as async await bool break char const continue crate dyn else enum extern f32 f64 false fn for i16 i32 i64 i8 if impl in isize let loop match mod move mut pub ref return self Self static str struct super trait true type u16 u32 u64 u8 unsafe use usize where while',
    quotes: '"',
    types: true,
  },
  go: {
    ...cComments,
    long: [...cComments.long, ['`', '`', 'string']],
    words:
      'any bool break byte case chan const continue default defer else error fallthrough false float64 for func go goto if import int int64 interface map nil package range return rune select string struct switch true type uint uint64 var',
    quotes: '"\'',
    types: true,
  },
  c: {
    ...cComments,
    words:
      'abstract assert async auto await base bool boolean break byte case catch char class const constexpr continue data decimal default delegate delete do double else enum explicit extends extern false final finally float fn for foreach friend fun func goto guard if implements import in init inline int interface internal is let long mutable namespace native new nil null nullptr object open operator out override package params private protected protocol public readonly record ref return sealed short signed sizeof static string struct super switch synchronized template this throw throws true try typedef typename union unsigned using val var virtual void volatile when where while yield',
    quotes: '"\'',
    types: true,
  },
  php: {
    ...cComments,
    line: ['//', '#'],
    words:
      'abstract and array as bool break case catch class const continue declare default do echo else elseif enum extends false final finally fn for foreach function global if implements include instanceof int interface match namespace new null or print private protected public readonly require return static string switch throw trait true try use var void while yield',
    quotes: '"\'',
    letters: '$',
    types: true,
  },
  python: {
    line: ['#'],
    long: [
      ['"""', '"""', 'string'],
      ["'''", "'''", 'string'],
    ],
    words:
      'and as assert async await bool break case class continue def del dict elif else except False finally float for from global if import in int is lambda list match None nonlocal not or pass raise return self set str True try tuple type while with yield',
    quotes: '"\'',
    types: true,
  },
  ruby: {
    line: ['#'],
    words:
      'alias and begin break case class def defined do else elsif end ensure false for if in module next nil not or redo require rescue retry return self super then true undef unless until when while yield',
    quotes: '"\'`',
    types: true,
  },
  shell: {
    line: ['#'],
    words:
      'alias break case continue do done elif else esac eval exec exit export false fi for function if in local readonly return set shift source then trap true unset until while',
    quotes: '"\'`',
    letters: '-$',
  },
  // Also for TOML, INI files and the like, whose comments are the same.
  settings: {
    line: ['#'],
    words: 'false no null off on true yes',
    quotes: '"\'',
    letters: '-.',
  },
  docker: {
    line: ['#'],
    words:
      'ADD ARG AS CMD COPY ENTRYPOINT ENV EXPOSE FROM HEALTHCHECK LABEL ONBUILD RUN SHELL STOPSIGNAL USER VOLUME WORKDIR',
    quotes: '"\'',
    letters: '-',
  },
  json: { ...cComments, words: 'false null true', quotes: '"' },
  css: {
    long: [['/*', '*/', 'comment']],
    line: [],
    words:
      '@container @font-face @import @keyframes @layer @media @property @supports @use !important and auto from inherit initial none not or to unset',
    quotes: '"\'',
    letters: '-@!',
  },
  sql: {
    line: ['--'],
    long: [['/*', '*/', 'comment']],
    words:
      'add all alter and as asc begin between by cascade case check column commit constraint create default delete desc distinct drop else end exists false foreign from full group having if in index inner insert into is join key left like limit not null offset on or order outer primary references returning right rollback select set table then transaction true union unique update using values view when where with',
    quotes: '\'"',
    anyCase: true,
  },
  lua: {
    line: ['--'],
    long: [
      ['--[[', ']]', 'comment'],
      ['[[', ']]', 'string'],
    ],
    words:
      'and break do else elseif end false for function goto if in local nil not or repeat return then true until while',
    quotes: '"\'',
  },
  // With the code in it, which most of such a file is.
  page: {
    ...tags,
    ...cComments,
    long: [...tags.long, ...cComments.long, ['`', '`', 'string']],
    words: script,
    quotes: '"\'',
    letters: '$',
    types: true,
  },
  tags,
}

const endings: Record<string, string> = {
  script: 'js jsx mjs cjs ts tsx mts cts',
  rust: 'rs',
  go: 'go',
  c: 'c h cc cpp cxx hpp cs java kt kts swift scala dart groovy gradle proto zig m mm',
  php: 'php',
  python: 'py pyi',
  ruby: 'rb rake gemspec ex exs',
  shell: 'sh bash zsh fish',
  settings: 'yaml yml toml ini cfg conf env properties editorconfig gitignore tf hcl nix mk',
  json: 'json jsonc json5 webmanifest',
  css: 'css scss sass less',
  sql: 'sql',
  lua: 'lua',
  page: 'svelte vue astro',
  markdown: 'md mdx markdown',
  tags: 'html htm xml svg xhtml plist',
}
const names: Record<string, string> = {
  dockerfile: 'docker',
  containerfile: 'docker',
  makefile: 'settings',
  justfile: 'shell',
  gemfile: 'ruby',
  rakefile: 'ruby',
}
const byEnding = new Map(
  Object.entries(endings).flatMap(([language, all]) =>
    all.split(' ').map((ending) => [ending, language] as const),
  ),
)
/** Its headings and the code in it. The rest of Markdown is words. */
const markdown: Syntax = {
  read(text, before) {
    const isFence = /^\s*(```|~~~)/.test(text)
    const pieces: Piece[] = []
    const all = (part: Part) => ({ from: 0, to: text.length, part })
    if (before || isFence) {
      const open = (before !== undefined) !== isFence
      const fence = before ?? { part: 'string', end: '```' }
      return { pieces: text ? [all('string')] : [], open: open ? fence : undefined }
    }
    if (/^#{1,6}\s/.test(text)) return { pieces: [all('word')], open: undefined }
    for (const { index, 0: code } of text.matchAll(/(`+)[^`]+\1/g))
      pieces.push({ from: index, to: index + code.length, part: 'string' })
    return { pieces, open: undefined }
  },
}
const made = new Map([['markdown', markdown]])

/** How to read the file with this path. Nothing for one that is no code, or that isn't known. */
export function syntaxOf(path: string): Syntax | undefined {
  const name = path.slice(path.lastIndexOf('/') + 1).toLowerCase()
  const known = names[name] ?? byEnding.get(name.slice(name.lastIndexOf('.') + 1))
  if (!known) return
  let syntax = made.get(known)
  if (!syntax) {
    const language = languages[known]
    if (!language) return
    syntax = reader(language)
    made.set(known, syntax)
  }
  return syntax
}

const escaped = (text: string) => text.replace(/[.*+?^${}()|[\]\\/-]/g, '\\$&')
/** Longer than that, nobody reads it as code. */
const longest = 2_000

function reader(language: Language): Syntax {
  const { words = '', line = [], long = [], quotes = '', letters = '', anyCase, types } = language
  const known = new Set(words.split(' '))
  const begins = new Map(long.map(([begin, end, part]) => [begin, { end, part }]))
  const or = (all: string[]) => (all.length > 0 ? all.map(escaped).join('|') : '(?!)')
  const extra = escaped(letters)
  // A long one first, because in Lua its begin also begins with that of a line.
  const next = new RegExp(
    [
      `(?<long>${or([...begins.keys()].sort((a, b) => b.length - a.length))})`,
      `(?<line>${or(line)})`,
      `(?<quote>[${escaped(quotes)}])`,
      '(?<number>\\b(?:0[xXbBoO][\\da-fA-F_]+|\\d[\\d_]*(?:\\.\\d+)?(?:[eE][+-]?\\d+)?)\\w*)',
      `(?<word>[\\p{L}_${extra}][\\p{L}\\d_${extra}]*)`,
    ].join('|'),
    'gu',
  )

  return {
    read(text, before) {
      const pieces: Piece[] = []
      const put = (from: number, to: number, part: Part) => {
        if (to > from) pieces.push({ from, to, part })
      }
      if (text.length > longest) return { pieces, open: undefined }
      let at = 0
      let open = before
      for (;;) {
        if (open) {
          const end = text.indexOf(open.end, at)
          if (end < 0) {
            put(at, text.length, open.part)
            return { pieces, open }
          }
          put(at, end + open.end.length, open.part)
          at = end + open.end.length
          open = undefined
        }
        next.lastIndex = at
        const found = next.exec(text)
        if (!found?.groups) return { pieces, open }
        const { index } = found
        const [all] = found
        const groups = found.groups
        at = index + all.length
        if (groups.long !== undefined) {
          const { end, part } = begins.get(all) as Open
          const to = text.indexOf(end, at)
          if (to < 0) {
            put(index, text.length, part)
            return { pieces, open: { end, part } }
          }
          at = to + end.length
          put(index, at, part)
        } else if (groups.line !== undefined) {
          // `#` in the middle of something is no comment, such as in a colour or an address.
          const isOne = all !== '#' || index === 0 || /\s/.test(text[index - 1] as string)
          if (isOne && text[index - 1] !== ':') {
            put(index, text.length, 'comment')
            return { pieces, open: undefined }
          }
        } else if (groups.quote !== undefined) {
          while (at < text.length && text[at] !== all) at += text[at] === '\\' ? 2 : 1
          // Without an end it is no text, such as an apostrophe in the words of a page.
          if (at >= text.length) at = index + 1
          else put(index, ++at, 'string')
        } else if (groups.number !== undefined) put(index, at, 'number')
        else if (known.has(anyCase ? all.toLowerCase() : all)) put(index, at, 'word')
        else if (text[at] === '(') put(index, at, 'call')
        else if (types && /^\p{Lu}.*\p{Ll}/u.test(all)) put(index, at, 'type')
      }
    },
  }
}
