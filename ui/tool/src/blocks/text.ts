import { Lexer, type MarkedToken, type Token, type Tokens } from 'marked'
import { hostBehindName, saysTarget, web } from '../address.ts'
import { link } from '../printed.ts'
import { visibly } from '../visibly.ts'
import { type Block, type BlockOptions, createBlock } from './block.ts'
import { make, revealHidden, setAttribute, setChildren } from './dom.ts'
import { type CodeBlock, fenced, languageOf } from './fenced.ts'

export type { CodeBlock } from './fenced.ts'

export interface TextOptions extends BlockOptions {
  /** Uses the typeface for long answers from an agent. */
  answer?: boolean
  /** The level of the largest heading. 2 if you leave it out. */
  heading?: number
  /**
   * With this, links can be opened. A tool can't open one by itself, so without it a link is text
   * with its target next to it.
   */
  onLink?(target: string): void
  /**
   * Draws fenced code on the top level in another way, if it gives back an element. `shown` is what
   * it gave for this piece before, and the same element stays as it is. Code in a quote or a list
   * is never asked about.
   */
  onCode?(code: CodeBlock, shown?: HTMLElement): HTMLElement | undefined
  /** Draws all other code, also in a quote or a list. `language` is empty if it names none. */
  drawCode?(source: string, language: string): HTMLElement
  /** Puts something around a table, which scrolls sideways where it is wider than its room. */
  drawTable?(table: HTMLElement): HTMLElement
}

/**
 * Markdown. HTML in it is shown as text, images aren't loaded, and a link shows where it leads
 * unless its words, as they are drawn, already say so. More text at the end leaves the rest alone.
 */
export function text(place: Element, options: TextOptions = {}): Block<string, TextOptions> {
  const body = make('div', 'flab-words')
  let shown: { raw: string; element: HTMLElement; own?: boolean }[] = []
  let drawnWith = ''

  return createBlock<string, TextOptions>(place, 'text', style, options, {
    body,
    isEmpty: (source) => source === null || source.trim() === '',
    changed: () => {
      drawnWith = ''
    },
    draw(source, options) {
      setAttribute(body, 'aria-label', options.label)
      setAttribute(body, 'role', options.label ? 'group' : undefined)
      body.classList.toggle('flab-answer', options.answer === true)
      const tokens = Lexer.lex(source)
      // What `onCode` drew stays, also when everything else is drawn again.
      const own = shown.filter((part) => part.own)
      // A link's target can be defined after it, and then everything may look different.
      const links = JSON.stringify(tokens.links)
      if (links !== drawnWith) shown = []
      drawnWith = links
      const blocks = tokens.filter(({ type }) => type !== 'space' && type !== 'def')
      const same = shown.findIndex(({ raw }, index) => raw !== blocks[index]?.raw)
      const keep = same === -1 ? shown.length : same
      const write = writer(options)
      const languages = new Map<string, number>()
      let owned = 0
      shown = blocks.map((token, at) => {
        const { raw } = token
        const code = options.onCode && fenced(token as MarkedToken, languages)
        if (code) {
          const element = options.onCode?.(code, own[owned]?.element)
          if (element) {
            owned++
            return { raw, element, own: true }
          }
        }
        const before = at < keep ? shown[at] : undefined
        if (before && !before.own) return before
        return { raw, element: write.block(token as MarkedToken, 0) }
      })
      setChildren(
        body,
        shown.map(({ element }) => element),
      )
    },
  })
}

/** Deeper than this, Markdown is shown as it was written. Nobody nests like that by accident. */
const deepest = 40

function writer({
  heading = 2,
  onLink,
  drawCode = codeBlock,
  drawTable = (table) => table,
}: TextOptions) {
  function block(token: MarkedToken, depth: number): HTMLElement {
    if (depth > deepest) return make('p', '', token.raw)
    switch (token.type) {
      case 'heading': {
        const level = Math.min(6, Math.max(1, heading) + token.depth - 1) as 1 | 2 | 3 | 4 | 5 | 6
        const element = make(`h${level}`, 'flab-heading')
        element.dataset.depth = String(token.depth)
        return fill(element, token.tokens, depth)
      }
      case 'paragraph':
        return fill(make('p'), token.tokens, depth)
      case 'blockquote':
        return fillBlocks(make('blockquote'), token.tokens, depth)
      case 'code':
        return drawCode(token.text, languageOf(token))
      case 'hr':
        return make('hr')
      case 'list': {
        const element = make(token.ordered ? 'ol' : 'ul')
        if (element instanceof HTMLOListElement && token.start !== '') element.start = token.start
        for (const item of token.items) element.append(fillBlocks(make('li'), item.tokens, depth))
        return element
      }
      case 'table':
        return drawTable(tableOf(token, depth))
      case 'text':
        return token.tokens
          ? fill(make('div'), token.tokens, depth)
          : make('div', '', decode(token.text))
      // Raw HTML and anything unknown.
      default:
        return make('p', '', 'text' in token ? String(token.text).trimEnd() : token.raw)
    }
  }

  function fillBlocks(parent: HTMLElement, tokens: Token[], depth: number) {
    for (const token of tokens as MarkedToken[]) {
      if (token.type === 'space' || token.type === 'def') continue
      parent.append(token.type === 'checkbox' ? tick(token.checked) : block(token, depth + 1))
    }
    return parent
  }

  function fill(parent: HTMLElement, tokens: Token[], depth: number) {
    for (const token of tokens as MarkedToken[]) parent.append(inline(token, depth + 1))
    return parent
  }

  function inline(token: MarkedToken, depth: number): Node {
    if (depth > deepest) return new Text(token.raw)
    switch (token.type) {
      case 'text':
        return token.tokens
          ? fill(make('span'), token.tokens, depth)
          : new Text(revealHidden(decode(token.text)))
      case 'escape':
        return new Text(token.text)
      case 'strong':
      case 'em':
      case 'del':
        return fill(make(token.type), token.tokens, depth)
      case 'codespan':
        return make('code', '', visibly(token.text))
      case 'br':
        return make('br')
      case 'checkbox':
        return tick(token.checked)
      case 'image':
        // Loading it would tell somebody that you're reading this.
        return pointer(token.href, new Text(`Image: ${decode(token.text) || 'without a name'}`))
      case 'link': {
        const words = fill(make('bdi'), token.tokens, depth)
        // A line break has no text, so the words on both sides of it would read as one.
        for (const broken of words.querySelectorAll('br')) broken.replaceWith(' ')
        return pointer(token.href, words)
      }
      default:
        return new Text('text' in token ? String(token.text) : token.raw)
    }
  }

  /** The words of a link, and its target unless the words are the target. */
  function pointer(href: string, words: Node) {
    const { target, opens, host } = readTarget(href)
    // What is drawn, which Markdown and hidden characters make another text than what was written.
    const said = words.textContent ?? ''
    const element = make('span')
    if (opens && onLink) {
      element.append(link(target, words, onLink))
    } else {
      element.append(words)
    }
    if (!saysTarget(said, target)) {
      const shown = make('bdi', 'flab-target', target)
      element.append(' (', shown, ')')
    }
    // A name before an `@` reads like the host, so the host is said by itself.
    if (host) element.append(' (goes to ', make('bdi', 'flab-target', host), ')')
    return element
  }

  function tableOf(token: Tokens.Table, depth: number) {
    const scroller = make('div', 'flab-wide')
    const element = make('table')
    // It scrolls sideways, so it has to be reachable by keyboard.
    scroller.tabIndex = 0
    scroller.setAttribute('role', 'group')
    scroller.setAttribute('aria-label', 'Table')
    const row = (cells: Tokens.TableCell[], tag: 'th' | 'td') => {
      const element = make('tr')
      for (const cell of cells) {
        const made = make(tag)
        if (cell.align) made.style.textAlign = cell.align
        element.append(fill(made, cell.tokens, depth))
      }
      return element
    }
    const head = make('thead')
    const rows = make('tbody')
    head.append(row(token.header, 'th'))
    rows.append(...token.rows.map((cells) => row(cells, 'td')))
    element.append(head, rows)
    scroller.append(element)
    return scroller
  }

  return { block }
}

export function codeBlock(source: string) {
  const element = make('pre')
  element.tabIndex = 0
  element.setAttribute('role', 'group')
  element.setAttribute('aria-label', 'Code')
  element.append(make('code', '', visibly(source)))
  return element
}

function tick(checked: boolean) {
  const box = make('input')
  box.type = 'checkbox'
  box.checked = checked
  box.disabled = true
  box.setAttribute('aria-label', checked ? 'Done' : 'To do')
  return box
}

/**
 * Where a link leads, written so that it can't pretend to be another place. `host` is there if the
 * address has a name or a password before it.
 */
function readTarget(href: string): { target: string; opens: boolean; host?: string } {
  const url = URL.parse(decode(href))
  if (url && [...web, 'mailto:'].includes(url.protocol)) {
    const host = hostBehindName(url)
    return { target: url.href, opens: true, ...(host !== undefined && { host }) }
  }
  const long = href.length > 500 ? `${href.slice(0, 500)}… (${href.length} characters)` : href
  return { target: visibly(long), opens: false }
}

const entities: Record<string, string> = { amp: '&', lt: '<', gt: '>', quot: '"', nbsp: '\u00a0' }

/** The few entities that people write in Markdown. Others stay as they are. */
function decode(text: string) {
  return text.replace(
    /&(?:#(\d{1,7})|#x([\da-f]{1,6})|(amp|lt|gt|quot|nbsp));/gi,
    (all, number, hex, name) => {
      if (name) return entities[name.toLowerCase()] ?? all
      const code = number ? Number(number) : Number.parseInt(hex, 16)
      return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all
    },
  )
}

const style = `
.flab-text .flab-words { max-width: 75ch; }
.flab-text .flab-answer { font-family: var(--flab-type-answer); line-height: 1.5; }
.flab-text .flab-words > * + * { margin-top: 0.75em; }
.flab-text .flab-heading { margin: 0; font: 600 1.05em / 1.35 var(--flab-type-text); }
.flab-text .flab-heading[data-depth='1'] { font-size: 1.3em; }
.flab-text .flab-heading[data-depth='2'] { font-size: 1.15em; }
.flab-text .flab-words > * + .flab-heading { margin-top: 1.2em; }
.flab-text :is(ul, ol) { padding-left: 1.5em; list-style: revert; }
.flab-text :is(ul, ol) :is(ul, ol) { margin: 0; }
.flab-text li { margin: 0.2em 0; }
.flab-text li:has(> input) { list-style: none; }
.flab-text li > input { margin: 0 0.5em 0 -1.4em; vertical-align: middle; }
.flab-text li > input + div { display: inline; }
.flab-text blockquote { margin: 0; padding-left: 14px; border-left: 3px solid var(--flab-line); color: var(--flab-text-quiet); }
.flab-text hr { height: 0; border: 0; border-top: 1px solid var(--flab-line); }
.flab-text a { color: var(--flab-selected-text); }
.flab-text .flab-target { color: var(--flab-text-quiet); font-size: 0.92em; }
.flab-text :is(code, pre) { font-family: var(--flab-type-code); font-size: var(--flab-type-size-code); font-variant-ligatures: none; }
.flab-text :not(pre) > code { padding: 1px 5px; border-radius: min(5px, var(--flab-shape-item)); background: var(--flab-quiet); }
.flab-text pre { margin: 0; padding: 12px 14px; overflow: auto; border-radius: var(--flab-shape-item); background: var(--flab-code); line-height: 1.6; overflow-wrap: normal; }
.flab-text .flab-wide { overflow-x: auto; overflow-wrap: normal; }
.flab-text table { border-collapse: collapse; }
.flab-text :is(th, td) { padding: 7px 14px 7px 0; border-bottom: 1px solid var(--flab-line); text-align: left; vertical-align: top; }
.flab-text th { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); font-weight: 600; }
`
