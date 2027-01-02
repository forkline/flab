/**
 * What has a colour in code, in an answer and in a change. It knows comments, texts, numbers, the
 * words of a language and the names of what is called, and no grammar. So it is small, and never
 * wrong by more than a colour. `@forkline/flab-tool/code` draws it.
 *
 * What an agent writes can say anything. Each pattern takes what it looked at, also without an end,
 * so that the time grows with the length of the code and with nothing else.
 */

/** Comment, keyword, text, number or constant, name, and what a change adds and removes. */
export type Kind = 'c' | 'k' | 's' | 'n' | 'f' | 'add' | 'del'

export interface Language {
  /** One group for each of `kinds`. The next one is for a word, if it has any. */
  find: RegExp
  kinds: Kind[]
  words?: ReadonlySet<string>
  anyCase?: boolean
}

/** The end of everything. `$` is the end of a line here. */
const end = String.raw`(?![\s\S])`
const slashes = String.raw`\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|${end})`
const hash = String.raw`(?<!\S)#[^\n]*`
const double = String.raw`"(?:[^"\\\n]|\\.)*"?`
const single = String.raw`'(?:[^'\\\n]|\\.)*'?`
/** Where a quote without an end is an apostrophe. */
const closed = String.raw`"[^"\n]*"|'[^'\n]*'`
const backtick = '`(?:[^`\\\\]|\\\\[\\s\\S])*`?'
const fence = '^[ \\t]*(?:```|~~~)'
const triple = String.raw`"""[\s\S]*?(?:"""|${end})|'''[\s\S]*?(?:'''|${end})`
const number = String.raw`(?<![\w$])\d[\w.]*`
const word = String.raw`[\p{L}_$][\p{L}\p{N}_$]*`

const constants = 'true false null undefined NaN Infinity None True False nil'
const js =
  'abstract any as async await boolean break case catch class const continue debugger declare default delete do else enum export extends finally for from function get if implements import in infer instanceof interface keyof let namespace never new number of override private protected public readonly return satisfies set static string super switch this throw try type typeof unknown var void while yield'
const c =
  'auto bool break case catch char class const constexpr continue default delete do double else enum explicit extern float for friend goto if inline int long namespace new operator private protected public return short signed sizeof static struct switch template this throw try typedef typename union unsigned using virtual void volatile while'
const java =
  'abstract as async await boolean break byte case catch char class companion const continue data default do double else enum extends final finally float for foreach fun func get guard if implements import in init inline instanceof int interface internal is let long namespace new object open operator out override package private protected public readonly record return sealed set short static string struct super suspend switch this throw throws try typealias using val var virtual void when where while yield'

/** Languages that have much in common, by all of their names after a fence. */
const languages: [names: string, make: () => Language][] = [
  ['js jsx ts tsx javascript typescript mjs cjs mts cts', () => like(js, { texts: backtick })],
  ['c h cpp cc cxx hpp c++ objc m mm glsl zig proto', () => like(c)],
  [
    'java kotlin kt kts cs csharp c# swift scala dart groovy gradle',
    () => like(java, { texts: triple }),
  ],
  [
    'rust rs',
    () =>
      like(
        'as async await bool break char const continue crate dyn else enum extern f32 f64 fn for i8 i16 i32 i64 i128 if impl in isize let loop match mod move mut pub ref return self Self static str struct super trait type u8 u16 u32 u64 u128 unsafe use usize where while',
        {
          texts: [
            String.raw`\br##"[\s\S]*?(?:"##|${end})`,
            String.raw`\br#"[\s\S]*?(?:"#|${end})`,
            String.raw`\br"[^"]*"?`,
            String.raw`'(?:[^'\\\n]|\\[^\n'][^'\n]{0,10}|\\')'`,
          ].join('|'),
          // These go on over lines. A single quote can be a lifetime.
          quotes: String.raw`"(?:[^"\\]|\\[\s\S])*"?`,
        },
      ),
  ],
  [
    'go golang',
    () =>
      like(
        'any bool break byte case chan const continue default defer else error fallthrough float64 for func go goto if import int int64 interface iota map package range return rune select string struct switch type uint uint64 var',
        { texts: '`[^`]*`?' },
      ),
  ],
  [
    'php',
    () =>
      like(
        'abstract and array as break case catch class clone const continue declare default do echo else elseif enum extends final finally fn for foreach function global if implements include instanceof interface match namespace new or print private protected public readonly require return static switch throw trait try use var while yield',
        { comments: String.raw`${slashes}|(?<!\S)#(?!\[)[^\n]*` },
      ),
  ],
  [
    'python py python3 pyi',
    () =>
      like(
        'and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return self try while with yield',
        { comments: '#[^\\n]*', texts: triple },
      ),
  ],
  [
    'ruby rb rake gemspec gemfile rakefile elixir ex exs perl pl r julia jl',
    () =>
      like(
        'alias and begin break case class cond def defmodule defp do else elsif end ensure fn for function if in module my next not or redo require rescue retry return self sub super then unless until use when while yield',
        { comments: hash },
      ),
  ],
  [
    'sh bash zsh shell fish dockerfile containerfile docker makefile make mk just justfile',
    () =>
      like(
        'if then else elif fi case esac for while until do done in function return local export readonly set unset source exit trap cd echo FROM RUN COPY ADD ENV ARG WORKDIR ENTRYPOINT CMD EXPOSE USER VOLUME AS',
        { comments: hash, numbers: String.raw`\$(?:\w+|\{[^}\n]*\}?|[?#@*!$-])` },
      ),
  ],
  [
    'sql postgres postgresql mysql sqlite',
    () => ({
      ...like(
        'add all alter and any as asc begin between by case check column commit constraint create cross default delete desc distinct drop else end exists explain false foreign from full group having if in index inner insert into is join key left like limit not null offset on or order outer over partition primary references returning right rollback select set table then true union unique update using values view when where with',
        { comments: String.raw`--[^\n]*|\/\*[\s\S]*?(?:\*\/|${end})` },
      ),
      anyCase: true,
    }),
  ],
  [
    'lua',
    () =>
      like(
        'and break do else elseif end for function goto if in local not or repeat return then until while',
        {
          comments: String.raw`--\[\[[\s\S]*?(?:\]\]|${end})|--[^\n]*`,
          texts: String.raw`\[\[[\s\S]*?(?:\]\]|${end})`,
        },
      ),
  ],
  [
    'haskell hs',
    () =>
      like(
        'case class data deriving do else if import in instance let module newtype of then type where',
        { comments: String.raw`--[^\n]*` },
      ),
  ],
  [
    'yaml yml',
    () => ({
      find: pattern(hash, String.raw`^[ \t]*(?:- +)*[\w./@$-]+(?=:(?:\s|$))`, closed, number),
      kinds: ['c', 'f', 's', 'n'],
    }),
  ],
  [
    'toml ini conf cfg properties env editorconfig gitignore tf hcl nix',
    () => ({
      find: pattern(
        String.raw`(?<!\S)[#;][^\n]*`,
        String.raw`^[ \t]*\[[^\n]*`,
        String.raw`^[ \t]*[\w."-]+(?=[ \t]*=)`,
        `${triple}|${double}|${single}`,
        number,
      ),
      kinds: ['c', 'k', 'f', 's', 'n'],
    }),
  ],
  [
    'json jsonc json5 jsonl webmanifest',
    () => ({
      find: pattern(
        slashes,
        String.raw`"(?:[^"\\\n]|\\.)*"(?=[ \t]*:)`,
        double,
        String.raw`-?\d[\d.eE+-]*`,
      ),
      kinds: ['c', 'f', 's', 'n'],
    }),
  ],
  [
    'css scss sass less',
    () => ({
      find: pattern(
        slashes,
        String.raw`@[\w-]+|![\w-]+`,
        String.raw`(?<![\w-])[\w-]+(?=[ \t]*:[^:])`,
        `${double}|${single}`,
        String.raw`#[\da-fA-F]{3,8}\b|(?<![\w-])-?\d[\w.%]*`,
      ),
      kinds: ['c', 'k', 'f', 's', 'n'],
    }),
  ],
  [
    // With the code in it, which most of such a file is.
    'svelte vue astro',
    () => ({
      find: pattern(
        String.raw`<!--[\s\S]*?(?:-->|${end})|(?<!:)\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|${end})`,
        String.raw`<\/?[\w:.-]+(?=[\s\/>])`,
        `${closed}|${backtick}`,
        number,
        word,
      ),
      kinds: ['c', 'k', 's', 'n'],
      words: new Set(js.split(' ')),
    }),
  ],
  [
    // Its headings and the code in it. The rest of it is words.
    'markdown md mdx',
    () => ({
      find: pattern(
        String.raw`^#{1,6}[ \t][^\n]*`,
        `${fence}[\\s\\S]*?(?:${fence}|${end})|\`[^\`\\n]+\``,
      ),
      kinds: ['k', 's'],
    }),
  ],
  [
    'html htm xhtml xml svg plist',
    () => ({
      find: pattern(
        String.raw`<!--[\s\S]*?(?:-->|${end})`,
        String.raw`<[\/!?]?[\w:.-]+|[\/?]?>`,
        String.raw`(?<=\s)[\w:@.|-]+(?==)`,
        `(?<==)(?:"[^"]*"?|'[^']*'?)`,
      ),
      kinds: ['c', 'k', 'f', 's'],
    }),
  ],
  [
    'diff patch',
    () => ({
      find: pattern(
        String.raw`^(?:diff |index |--- |\+\+\+ |@@)[^\n]*`,
        String.raw`^\+[^\n]*`,
        String.raw`^-[^\n]*`,
      ),
      kinds: ['c', 'add', 'del'],
    }),
  ],
]

function pattern(...groups: string[]) {
  return new RegExp(groups.map((group) => `(${group})`).join('|'), 'gmu')
}

interface Differences {
  comments?: string
  /** Before the ones in quotes. */
  texts?: string
  quotes?: string
  numbers?: string
}

/** One with words, where `name(` is a call and `Name` a type. */
function like(
  words: string,
  { comments = slashes, texts, quotes = `${double}|${single}`, numbers }: Differences = {},
): Language {
  return {
    find: pattern(
      comments,
      texts ? `${texts}|${quotes}` : quotes,
      numbers ? `${numbers}|${number}` : number,
      word,
    ),
    kinds: ['c', 's', 'n'],
    words: new Set(words.split(' ')),
  }
}

const isConstant = new Set(constants.split(' '))
const made = new Map<string, Language | undefined>()

/** Nothing for one that isn't known, which then has no colours. */
export function languageOf(name: string): Language | undefined {
  const known = name.toLowerCase()
  if (!made.has(known)) {
    const found = languages.find(([names]) => names.split(' ').includes(known))
    // What somebody writes after a fence can be anything, and isn't kept.
    if (!found) return
    made.set(known, found[1]())
  }
  return made.get(known)
}

/** The same for a file with this path. */
export function languageOfFile(path: string): Language | undefined {
  const name = path.slice(path.lastIndexOf('/') + 1)
  return languageOf(name.slice(name.lastIndexOf('.') + 1))
}

export interface Piece {
  kind: Kind
  from: number
  to: number
}

/** What has a colour, from the beginning of a piece or of a line on. */
export function* pieces(source: string, language: Language, from = 0): Generator<Piece> {
  const { find, kinds, words, anyCase } = language
  find.lastIndex = from
  for (let match = find.exec(source); match; match = find.exec(source)) {
    const start = match.index
    const stop = find.lastIndex
    // None of them is empty. If one were, this would never end.
    if (stop === start) {
      find.lastIndex++
      continue
    }
    const group = kinds.findIndex((_, index) => match?.[index + 1] !== undefined)
    const kind = group >= 0 ? kinds[group] : kindOf(match[0], source[stop])
    if (kind) yield { kind, from: start, to: stop }
    find.lastIndex = stop
  }

  function kindOf(name: string, next: string | undefined): Kind | undefined {
    if (isConstant.has(name)) return 'n'
    if (words?.has(anyCase ? name.toLowerCase() : name)) return 'k'
    if (next === '(' || (!anyCase && /^\p{Lu}[\p{L}\p{N}]*\p{Ll}/u.test(name))) return 'f'
  }
}

/** Longer than that, nobody reads a line of a file as code. */
const longest = 2_000

/** The pieces of each line, one line after the other, with their places in it. */
function* byLine(lines: readonly string[], language: Language): Generator<Piece[], undefined> {
  const texts = lines.map((line) => (line.length > longest ? '' : line))
  const found = pieces(texts.join('\n'), language)
  const next = () => found.next().value as Piece | undefined
  let piece = next()
  let from = 0
  for (const { length } of texts) {
    const to = from + length
    const all: Piece[] = []
    while (piece && piece.from < to) {
      const start = Math.max(piece.from, from)
      const stop = Math.min(piece.to, to)
      if (stop > start) all.push({ kind: piece.kind, from: start - from, to: stop - from })
      // It goes on in the next line, such as a long comment.
      if (piece.to > to) break
      piece = next()
    }
    yield all
    from = to + 1
  }
}

/** A line of a change, and on which side of it it is. */
export interface ChangedLine {
  kind: 'same' | 'added' | 'removed'
  text: string
}

/**
 * The pieces of each of these lines, which follow one another. What begins in a line goes on in the
 * next one of the same side. Nothing is read before somebody asks for it, and nothing twice.
 */
export function colours(lines: readonly ChangedLine[], language: Language) {
  const side = (other: ChangedLine['kind']) => {
    const places = new Map<number, number>()
    const texts: string[] = []
    lines.forEach(({ kind, text }, index) => {
      if (kind === other) return
      places.set(index, texts.length)
      texts.push(text)
    })
    const reader = byLine(texts, language)
    const read: Piece[][] = []
    return (index: number) => {
      const place = places.get(index) ?? -1
      while (read.length <= place) read.push(reader.next().value ?? [])
      return read[place] ?? []
    }
  }
  let before: ReturnType<typeof side> | undefined
  let after: ReturnType<typeof side> | undefined
  return (index: number): readonly Piece[] => {
    if (lines[index]?.kind !== 'removed') {
      after ??= side('removed')
      return after(index)
    }
    before ??= side('added')
    return before(index)
  }
}
