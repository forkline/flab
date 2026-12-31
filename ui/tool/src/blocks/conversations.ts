import type { ConversationSummary } from '../model.ts'
import { untitled, visibly } from '../visibly.ts'
import { type Block, type BlockOptions, createBlock, hasNoRows } from './block.ts'
import { make, setAttribute, setChildren, setText } from './dom.ts'

export interface ConversationsOptions extends BlockOptions {
  /** The id of the one that is shown beside it. */
  selected?: string | null
  /** The product that the page is about, whose name no row has to say. */
  product?: string | undefined
  onSelect?(one: ConversationSummary): void
}

const groups = ['Needs you', 'At work', 'Earlier'] as const
type Group = (typeof groups)[number]

const groupOf = ({ state, held }: ConversationSummary): Group => {
  if (state === 'asking' || state === 'interrupted' || held !== undefined) return 'Needs you'
  return state === 'working' ? 'At work' : 'Earlier'
}

const changedAt = ({ changed, started }: ConversationSummary) =>
  Date.parse(changed ?? started ?? '') || 0

const day = 86_400_000

/** How long ago, as short as it can be said. */
function agoOf(at: number, now: number) {
  if (at === 0) return ''
  const minutes = Math.floor((now - at) / 60_000)
  if (minutes < 1) return 'now'
  if (minutes < 60) return `${minutes} min`
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h`
  const date = new Date(at)
  if (now - at < 7 * day) return date.toLocaleDateString('en-GB', { weekday: 'short' })
  return date.toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'short',
    ...(date.getFullYear() !== new Date(now).getFullYear() && { year: '2-digit' }),
  })
}

function noteOf(one: ConversationSummary, product: string | undefined) {
  const says = {
    asking: 'It asks and can’t go on',
    interrupted: 'It stopped half way',
    working: undefined,
    ready: undefined,
  }
  const isUnsent = one.held !== undefined && one.state !== 'asking'
  return [
    isUnsent
      ? 'Your message wasn’t sent'
      : one.state
        ? says[one.state]
        : 'Its folder can’t be read',
    one.product !== product && one.product && visibly(one.product),
    one.folder && 'in your own folder',
    one.makes && 'makes a tool',
  ]
    .filter(Boolean)
    .join(' · ')
}

/** All conversations, those that need the person first. */
export function conversations(
  place: Element,
  options: ConversationsOptions = {},
): Block<readonly ConversationSummary[], ConversationsOptions> {
  const body = make('div')
  const parts = groups.map((name) => {
    const part = make('section')
    const heading = make('h2')
    const list = make('ul')
    heading.textContent = name
    setAttribute(list, 'aria-label', name)
    part.append(heading, list)
    body.append(part)
    return { name, part, list }
  })
  interface Row {
    element: HTMLElement
    button: HTMLButtonElement
    title: HTMLElement
    time: HTMLElement
    note: HTMLElement
    one: ConversationSummary
  }
  let rows = new Map<string, Row>()
  let selected = options.selected ?? undefined

  function newRow(one: ConversationSummary): Row {
    const element = make('li')
    const button = make('button', 'flab-conversation')
    button.type = 'button'
    const title = make('strong')
    const time = make('time')
    const note = make('small')
    button.append(make('i'), title, time, note)
    element.append(button)
    return { element, button, title, time, note, one }
  }

  return createBlock<readonly ConversationSummary[], ConversationsOptions>(
    place,
    'conversations',
    style,
    options,
    {
      body,
      isEmpty: hasNoRows,
      changed(changes) {
        if ('selected' in changes) selected = changes.selected ?? undefined
      },
      draw(given, now) {
        const time = Date.now()
        const next = new Map<string, Row>()
        const sorted = given.toSorted((a, b) => changedAt(b) - changedAt(a))
        for (const one of sorted) {
          const drawn = rows.get(one.ref.id) ?? newRow(one)
          drawn.one = one
          drawn.button.onclick = () => now.onSelect?.(drawn.one)
          setAttribute(drawn.button, 'data-state', one.state ?? 'unknown')
          setAttribute(drawn.button, 'data-held', one.held === undefined ? undefined : 'true')
          setAttribute(drawn.button, 'aria-current', one.ref.id === selected ? 'true' : undefined)
          const title = visibly(one.title) || untitled
          const note = noteOf(one, now.product)
          setText(drawn.title, title)
          setText(drawn.time, agoOf(changedAt(one), time))
          setText(drawn.note, note)
          // A narrow list cuts both. A screen reader has all of them anyway.
          setAttribute(drawn.title, 'title', title)
          setAttribute(drawn.note, 'title', note || undefined)
          next.set(one.ref.id, drawn)
        }
        rows = next
        for (const { name, part, list } of parts) {
          const mine = sorted.filter((one) => groupOf(one) === name)
          part.hidden = mine.length === 0
          setChildren(
            list,
            mine.map((one) => (rows.get(one.ref.id) as Row).element),
          )
        }
      },
    },
  )
}

const style = `
.flab-block.flab-conversations > .flab-message { padding: 0 10px; }
.flab-conversations section + section { margin-top: 14px; }
.flab-conversations section[hidden] { display: none; }
.flab-conversations h2 { padding: 0 10px 5px; color: var(--flab-text-quiet); font-size: 13px; font-weight: 600; line-height: 1.5; }
.flab-conversations li { content-visibility: auto; contain-intrinsic-height: auto 60px; }
.flab-block.flab-conversations li + li { margin-top: 2px; }
.flab-block .flab-conversation {
  display: grid; grid-template-columns: 12px minmax(0, 1fr) auto; align-items: start; gap: 0 9px;
  width: 100%; min-height: 0; padding: 9px 10px; border: 1px solid transparent; border-radius: var(--flab-shape-item);
  background: none; font-weight: 400; line-height: 1.5; text-align: left;
}
.flab-block .flab-conversation:hover { background: var(--flab-quiet); box-shadow: none; }
.flab-block .flab-conversation[aria-current] { border-color: var(--flab-selected-text); background: var(--flab-selected-fill); }
.flab-conversation strong { overflow: hidden; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; unicode-bidi: isolate; }
.flab-conversation small { grid-column: 2 / 4; overflow: hidden; color: var(--flab-text-quiet); font-size: 12.5px; line-height: 1.4; text-overflow: ellipsis; white-space: nowrap; unicode-bidi: isolate; }
.flab-conversation small:empty { display: none; }
.flab-conversation time { color: var(--flab-text-quiet); font-size: 12.5px; font-variant-numeric: tabular-nums; }
.flab-conversation i { width: 10px; height: 10px; margin-top: 6px; border-radius: 50%; }
.flab-conversation[data-state=asking] i { background: var(--flab-attention-text); }
.flab-conversation[data-state=interrupted] i { border-radius: 2px; background: var(--flab-bad-text); }
.flab-conversation[data-state=working] i { border: 2px solid var(--flab-line); border-top-color: var(--flab-selected-text); animation: flab-turn 1s linear infinite; }
.flab-conversation[data-held]:not([data-state=asking]) i { border: 0; border-radius: 2px; background: var(--flab-bad-text); animation: none; }
@keyframes flab-turn { to { transform: rotate(1turn); } }
@media (prefers-reduced-motion: reduce) { .flab-conversation i { animation: none !important; } }
@media (pointer: coarse) { .flab-block .flab-conversation { min-height: 44px; align-content: center; } }
`
