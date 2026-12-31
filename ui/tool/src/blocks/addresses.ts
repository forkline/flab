/**
 * Links, and the addresses of web pages in what a program printed. What a program printed is text,
 * and nothing in it is read as markup: a link there says exactly the address that opens, and where
 * that isn't sure, there is none.
 */
import { visibly } from '../visibly.ts'
import { addStyle, make } from './dom.ts'

/** What opens from a link in a tool. An answer has addresses of mail besides. */
export const web = ['http:', 'https:']

/** Where a text isn't all of it, so that an address there may be a part of a longer one. */
export interface Cut {
  /** It begins in the middle of something. */
  start?: boolean
  /** More may have followed where it ends. */
  end?: boolean
}

export interface Address {
  from: number
  to: number
  target: string
}

/** Longer than this, it isn't an address that somebody presses. */
const longest = 2_000
/** A line can be long, and a text can have many. */
const mostInALine = 20
const mostInAText = 200

/** The line where Flab left something out, which cuts the lines around it. */
export const isGap = (line = '') => /^\[(?:… )?Flab left out /.test(line)

/** The addresses in one line, in the order in which they stand. */
export function addressesIn(line: string, cut: Cut = {}): Address[] {
  // What hides or reorders text can make an address look like another one.
  if (!line.includes('://') || visibly(line) !== line) return []
  const found: Address[] = []
  const runs = /https?:\/\/[^\s"<>`]*/gi
  let looked = 0
  for (let match = runs.exec(line); match && looked < mostInALine; match = runs.exec(line)) {
    looked++
    const from = match.index
    const before = line[from - 1] ?? ''
    // After a letter it is the end of another word, such as `git+https`.
    if (/[a-z\d+.-]/i.test(before)) continue
    let run = match[0]
    if (before === "'") {
      run = run.split("'", 1)[0] as string
      runs.lastIndex = from + run.length
    }
    const end = from + run.length
    if (cut.start && !/\s/.test(line.slice(0, from))) continue
    if (cut.end && end === line.length) continue
    // Such as `http://localhost:<port>`, which is only the beginning of one.
    if (line[end] === '<' && line[end + 1] !== '/' && /[/:=]$/.test(run)) continue
    if (run.length > longest) continue
    const length = lengthOf(run, before)
    const after = run.slice(length)
    // Some programs shorten an address with dots.
    if (after.includes('…') || after.includes('...')) continue
    const target = targetOf(run.slice(0, length))
    if (target) found.push({ from, to: from + length, target })
  }
  return found
}

/** How much of it is the address, without the full stop or the bracket of the sentence around it. */
function lengthOf(run: string, before: string) {
  const opening: Record<string, string> = { '(': ')', '[': ']', '{': '}' }
  /** How many more of a kind of bracket close than open. */
  const over: Record<string, number> = { ')': 0, ']': 0, '}': 0 }
  for (const character of run) {
    const closing = opening[character]
    if (closing) over[closing] = (over[closing] ?? 0) - 1
    else if (character in over) over[character] = (over[character] ?? 0) + 1
  }
  let length = run.length
  while (length > 0) {
    const last = run[length - 1] as string
    const isMark = /[.,:;!?'|…“”‘’«»‹›。、，．）】」』│┃║]/.test(last)
    // `**address**` has them around it. Alone, an address can end with one.
    if (isMark || (/[*_~]/.test(last) && last === before)) length--
    else if ((over[last] ?? 0) > 0) {
      over[last] = (over[last] ?? 0) - 1
      length--
    } else break
  }
  return length
}

/** What a press opens, if that is what is written. */
function targetOf(address: string): string | undefined {
  // Only plain letters. Others can look like them, and the browser would write them in another way.
  if (!/^[!-~]+$/.test(address)) return
  const url = URL.parse(address)
  // A name before an `@` reads like the host, and isn't.
  if (!url || !web.includes(url.protocol) || url.username || url.password) return
  // The scheme and the host can be written in any case. All else is as the browser reads it, or a
  // number could be another host, and `..` another page.
  const [, start = '', rest = ''] = /^([^:]+:\/\/[^/?#]*)(.*)$/.exec(address) ?? []
  const read = `${start.toLowerCase()}${rest.startsWith('/') ? '' : '/'}${rest}`
  return url.href === read ? url.href : undefined
}

/** The addresses in a text of several lines. */
export function addressesOf(text: string, cut: Cut = {}): Address[] {
  const found: Address[] = []
  const lines = text.split('\n')
  let at = 0
  for (let index = 0; index < lines.length && found.length < mostInAText; index++) {
    const line = lines[index] as string
    const inLine = addressesIn(line.replace(/\r$/, ''), {
      start: (index === 0 && cut.start) || isGap(lines[index - 1]),
      end: (index === lines.length - 1 && cut.end) || isGap(lines[index + 1]),
    })
    for (const { from, to, target } of inLine) found.push({ from: at + from, to: at + to, target })
    at += line.length + 1
  }
  return found.slice(0, mostInAText)
}

/** A link that opens only through `onLink`. */
export function link(target: string, words: Node, onLink: (target: string) => void) {
  const element = make('a')
  element.href = target
  element.rel = 'noreferrer'
  element.append(words)
  element.onclick = (event) => {
    event.preventDefault()
    onLink(target)
  }
  // The middle button would open it without asking anybody.
  element.onauxclick = (event) => event.preventDefault()
  return element
}

/** The links that an element has, so that it is only made again when they change. */
const linked = new WeakMap<Element, string>()

/**
 * Shows what a program printed, with a link for each address if there is `onLink`. It reads the same
 * with and without them. What stays the same is left alone, and with it what somebody selected.
 */
export function setPrinted(
  element: Element,
  text: string,
  onLink?: (target: string) => void,
  cut?: Cut,
) {
  const found = onLink ? addressesOf(text, cut) : []
  const links = found.map(({ from, to }) => `${from}-${to}`).join()
  if (element.textContent === text && (linked.get(element) ?? '') === links) return
  linked.set(element, links)
  if (!onLink || found.length === 0) {
    element.textContent = text
    return
  }
  addStyle(style)
  let at = 0
  const parts: (Node | string)[] = []
  for (const { from, to, target } of found) {
    const address = link(target, make('bdi', '', text.slice(from, to)), onLink)
    address.className = 'flab-address'
    parts.push(text.slice(at, from), address)
    at = to
  }
  element.replaceChildren(...parts, text.slice(at))
}

const style = `
a.flab-address { color: var(--flab-selected-text); text-decoration: underline; }
`
