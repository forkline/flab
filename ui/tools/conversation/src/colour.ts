/**
 * Colours for the code in an answer. It knows comments, texts, numbers, the words of a language and
 * the names of what is called, and no grammar. So it is small, and never wrong by more than a colour.
 *
 * What an agent writes can say anything. Each pattern takes what it looked at, also without an end,
 * so that the time grows with the length of the code and with nothing else.
 */

/** Comment, keyword, text, number or constant, name, and what a change adds and removes. */
export type Kind = 'c' | 'k' | 's' | 'n' | 'f' | 'add' | 'del'

interface Language {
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
const backtick = '`(?:[^`\\\\]|\\\\[\\s\\S])*`?'
const triple = String.raw`"""[\s\S]*?(?:"""|${end})|'''[\s\S]*?(?:'''|${end})`
const number = String.raw`(?<![\w$])\d[\w.]*`
const word = String.raw`[\p{L}_$][\p{L}\p{N}_$]*`

const constants = 'true false null undefined NaN Infinity None True False nil'
const js =
  'as async await break case catch class const continue debugger default delete do else enum export extends finally for from function get if implements import in instanceof interface let new of private protected public readonly return satisfies set static super switch this throw try type typeof var void while yield'
const c =
  'auto break case catch char class const constexpr continue default delete do double else enum explicit extern float for friend goto if inline int long namespace new operator private protected public return short signed sizeof static struct switch template this throw try typedef typename union unsigned using virtual void volatile while'
const java =
  'abstract as async await boolean break byte case catch char class companion const continue data default do double else enum extends final finally float for foreach fun func get guard if implements import in init instanceof int interface internal is let long namespace new object open operator out override package private protected public readonly record return sealed set short static string struct super suspend switch this throw throws try typealias using val var virtual void when where while yield'

/** Languages that have much in common, by all of their names after a fence. */
const languages: [names: string, make: () => Language][] = [
  ['js jsx ts tsx javascript typescript mjs cjs mts cts', () => like(js, { texts: backtick })],
  ['c h cpp cc cxx hpp c++ objc glsl', () => like(c)],
  [
    'java kotlin kt kts cs csharp c# swift scala dart groovy gradle',
    () => like(java, { texts: triple }),
  ],
  [
    'rust rs',
    () =>
      like(
        'as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait type unsafe use where while',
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
        'break case chan const continue default defer else fallthrough for func go goto if import interface iota map package range return select struct switch type var',
        { texts: '`[^`]*`?' },
      ),
  ],
  [
    'php',
    () =>
      like(
        'abstract and array as break case catch class clone const continue declare default do echo else elseif enum extends final finally fn for foreach function global if implements include instanceof interface match namespace new or print private protected public readonly require return static switch throw trait try use var while yield',
      ),
  ],
  [
    'python py python3',
    () =>
      like(
        'and as assert async await break case class continue def del elif else except finally for from global if import in is lambda match nonlocal not or pass raise return self try while with yield',
        { comments: '#[^\\n]*', texts: triple },
      ),
  ],
  [
    'ruby rb elixir ex exs perl pl r julia jl',
    () =>
      like(
        'alias and begin break case class cond def defmodule defp do else elsif end ensure fn for function if in module my next not or redo require rescue retry return self sub super then unless until use when while yield',
        { comments: hash },
      ),
  ],
  [
    'sh bash zsh shell fish dockerfile docker makefile make just justfile',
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
    'lua haskell hs',
    () =>
      like(
        'and break case class data deriving do else elseif end for function goto if import in instance let local module newtype not of or repeat return then type until where while',
        { comments: String.raw`--[^\n]*` },
      ),
  ],
  [
    'yaml yml',
    () => ({
      find: pattern(
        hash,
        String.raw`^[ \t]*(?:- +)*[\w./@$-]+(?=:(?:\s|$))`,
        `${double}|${single}`,
        number,
      ),
      kinds: ['c', 'f', 's', 'n'],
    }),
  ],
  [
    'toml ini conf properties env',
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
    'json jsonc json5 jsonl',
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
    'css scss less',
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
    'html xml svg svelte vue astro',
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
