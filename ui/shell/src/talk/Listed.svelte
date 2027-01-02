<script lang="ts">
/**
 * The list beside the conversation, with what the person can do with each. Flab draws it itself: what
 * they did there is nobody else's business, and a tool can't press these buttons. See
 * `docs/decisions/0061-a-conversation.md#the-list-beside-the-conversation`.
 */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { agoOf } from '@forkline/flab-tool/when'
import { onDestroy, type Snippet, tick, untrack } from 'svelte'
import { SvelteSet } from 'svelte/reactivity'
import type { Attended, Attending, Fact, FlabApi } from '../api.ts'
import Icon from '../Icon.svelte'
import { untitled, visibly } from '../visibly.ts'
import { isSameAddress, partsOf } from '../where.ts'
import { attending, most } from './attending.svelte.ts'
import Copies from './Copies.svelte'
import Finder from './Finder.svelte'
import {
  areOneOnly,
  asBefore,
  atTime,
  choices,
  type Group,
  groups,
  isUnread,
  type Listed,
  lineOf,
  listed,
  markOf,
  waits,
  works,
} from './listed.ts'
import RenameForm from './RenameForm.svelte'
import RowMenu, { type Items } from './RowMenu.svelte'
import { rowPresses } from './row-press.ts'
import type { TalkServices } from './services.ts'
import type { FoundIn, How } from './source.ts'
import { Steady, settle } from './steady.svelte.ts'
import { nearWords } from './words.ts'

interface Props {
  id: string
  api: FlabApi
  attention: Attending
  services: TalkServices
  /** The name of the one that the page is about. */
  product: string | undefined
  /** The id of the one that is shown beside it. */
  selected: string | undefined
  /** It is as high as what is in it, up to a limit. */
  flows: boolean
  /** Nothing is above it in its panel. */
  isBare: boolean
  /** What stands beside the title of the workspace elsewhere, if the list has a head of its own. */
  head?: Snippet | undefined
  /** `null` is the form for a new one. */
  onChoose(conversation: Ref | null): void
  /** Goes to one that is shown elsewhere, beside what it makes. */
  onShow(conversation: Ref): void
  /** The first answers are there. */
  onRead(): void
}

const {
  id,
  api,
  attention,
  services,
  product,
  selected,
  flows,
  isBare,
  head,
  onChoose,
  onShow,
  onRead,
}: Props = $props()
const { talks, drafts } = untrack(() => services)

// What there is

/** Of those that nothing is to be done with, so many are there at first. */
const mostEarlier = 50

const from = untrack(() => attending(api, attention, services))
const { known, looked, now, all, problem } = $derived(from)

let titles = $state.raw<Record<string, string>>({})
void untrack(() => talks)
  .engines()
  .then(({ about = {} }) => {
    titles = Object.fromEntries(Object.entries(about).map(([name, { title }]) => [name, title]))
  })
  // Then its row has the name from the settings.
  .catch(() => {})

/** Nobody overlooks one that asks, whatever the list is narrowed to. */
const asks = ({ state }: ConversationSummary) => state === 'asking'
const ofProduct = $derived(
  all.filter((one) => !product || !one.product || one.product === product || asks(one)),
)

// By repository

const kept = 'flab list repository'
let chosen = $state(sessionStorage.getItem(kept) ?? '')
const repositories = $derived.by(() => {
  const mine = ofProduct.filter((one) => !product || one.product === product || !one.product)
  const found = new Map(
    mine.flatMap(({ repository = [] }) => repository.map((one) => [one.toLowerCase(), one])),
  )
  return [...found.values()].sort((a, b) => partsOf(a).path.localeCompare(partsOf(b).path))
})
const repository = $derived(
  repositories.length > 1 ? repositories.find((one) => isSameAddress(one, chosen)) : undefined,
)
function narrow(to: string) {
  byHand(() => {
    release()
    chosen = to
  })
  sessionStorage.setItem(kept, to)
}

const isOfRepository = (one: ConversationSummary) =>
  !repository || asks(one) || one.repository?.some((other) => isSameAddress(other, repository))

// Where each stands

const placed = $derived.by(() => {
  if (!from.read || !known || !looked) return
  return listed(ofProduct.filter(isOfRepository), known, looked, now)
})
$effect(() => {
  if (placed || from.unread) untrack(onRead)
})

/**
 * While the pointer goes through the rows, they stay where they were when it came, and only say what
 * is new about each. They move once it is gone, rests, or the person types elsewhere. What they do
 * here themselves shows at once.
 */
let stays = $state.raw<Map<Group, Listed[]>>()
const rests = 3_000
let resting: ReturnType<typeof setTimeout> | undefined
function release() {
  clearTimeout(resting)
  stays = undefined
}
function goesThrough({ pointerType }: PointerEvent) {
  if (pointerType !== 'mouse' || !placed) return
  stays ??= placed
  clearTimeout(resting)
  resting = setTimeout(release, rests)
}
onDestroy(release)
const shownNow = $derived(placed && stays ? asBefore(placed, stays) : placed)

/** What every row would say doesn't tell one from another. */
const isOneOnly = $derived(areOneOnly(ofProduct))
const engines = $derived(new Set(ofProduct.map(({ engine }) => engine)))
const engineOf = ({ engine }: ConversationSummary) => engine && visibly(titles[engine] ?? engine)
/** What was begun in the field of another one and not sent. In the open one, one sees it. */
const hasDraft = (id: string) => id !== selected && drafts.waiting.has(id)

const unfolded = new SvelteSet<Group>()
let showsAll = $state(false)
const folds = (group: Group | 'Found') => group === 'Later' || group === 'Done'
const rowsOf = (group: Group, rows: Listed[]) => {
  if (folds(group) && !unfolded.has(group)) return []
  return group === 'Earlier' && !showsAll ? rows.slice(0, mostEarlier) : rows
}

// Finding one, in place of the groups

/** What is typed above the list. `undefined` while nobody looks for one. */
let words = $state<string>()
const wanted = $derived(words?.trim() ?? '')
let hits = $state.raw<{ for: string; of: FoundIn[]; more: boolean; problem?: string }>()
let waiting: ReturnType<typeof setTimeout> | undefined
function typed() {
  clearTimeout(waiting)
  first = undefined
  if (wanted) waiting = setTimeout(() => void look(wanted), 150)
}
onDestroy(() => clearTimeout(waiting))
async function look(text: string) {
  let now: typeof hits
  try {
    const { conversations, more } = await talks.search(text)
    now = { for: text, of: conversations, more }
  } catch (error) {
    now = { for: text, of: [], more: false, problem: String(error) }
  }
  if (text === wanted) hits = now
}
/** Those whose title has the words are there at once, and what the search finds comes below them. */
const matches = $derived.by(() => {
  if (!wanted || !known || !looked) return
  const each = wanted.toLowerCase().split(/\s+/)
  const titled = ofProduct
    .filter(isOfRepository)
    .filter(({ title }) => each.every((word) => title.toLowerCase().includes(word)))
    .sort((a, b) => Date.parse(b.changed ?? '') - Date.parse(a.changed ?? '') || 0)
  const own = new Set(titled.map(({ ref }) => ref.id))
  const found = hits?.for === wanted ? hits.of : []
  const more = found.filter(
    (one) =>
      !own.has(one.ref.id) &&
      (!product || !one.product || one.product === product) &&
      isOfRepository(one),
  )
  const all = [...titled, ...more]
  const placed = new Map(
    [...listed(all, known, looked, now).values()].flat().map((row) => [row.one.ref.id, row]),
  )
  return {
    rows: all.flatMap(({ ref }) => {
      const row = placed.get(ref.id)
      return row ? [{ ...row, isAside: false }] : []
    }),
    /** What was found in the text of those whose title doesn't say it. */
    inText: new Map(
      more.flatMap(({ ref, hits }) => {
        const hit = hits.findLast(({ kind }) => kind !== 'title')
        return hit ? [[ref.id, hit] as const] : []
      }),
    ),
    isElsewhere:
      (hits?.for === wanted && hits.more) || found.some(({ ref }) => !placed.has(ref.id)),
    isDone: hits?.for === wanted,
  }
})
function findHere() {
  words = ''
}
const focusIt = (input: HTMLElement) => input.focus()
let glass = $state<HTMLElement>()
async function found() {
  words = hits = first = undefined
  clearTimeout(waiting)
  await tick()
  glass?.focus()
}
/** The row that `Enter` opens. The keyboard stays where the words are typed. */
let first = $state<string>()
const aimed = $derived(
  matches?.rows.find(({ one }) => one.ref.id === first)?.one.ref.id ?? matches?.rows[0]?.one.ref.id,
)
function aim(event: KeyboardEvent) {
  if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return
  const { key } = event
  if (key === 'Escape') void found()
  else if (key === 'Enter' && aimed) {
    if (!event.repeat) openOne(aimed)
  } else if (key === 'ArrowDown' || key === 'ArrowUp') {
    const ids = matches?.rows.map(({ one }) => one.ref.id) ?? []
    const at = ids.indexOf(aimed ?? '') + (key === 'ArrowDown' ? 1 : -1)
    first = ids[Math.min(Math.max(at, 0), ids.length - 1)]
    openers()
      .find(({ dataset }) => dataset.id === first)
      ?.scrollIntoView({ block: 'nearest' })
  } else return
  event.preventDefault()
}

interface Shown {
  group: Group | 'Found'
  all: Listed[]
  rows: Listed[]
}
const parts = $derived<Shown[]>(
  matches
    ? matches.rows.length > 0
      ? [{ group: 'Found', all: matches.rows, rows: matches.rows }]
      : []
    : groups
        .map((group) => ({ group, all: shownNow?.get(group) ?? [] }))
        .filter(({ all }) => all.length > 0)
        .map(({ group, all }) => ({ group, all, rows: rowsOf(group, all) })),
)

// The keyboard

let list = $state<HTMLElement>()
let focused = $state<string>()
/** `Tab` stops at one row, and the arrows go to the others. */
const stop = $derived.by(() => {
  const ids = parts.flatMap(({ rows }) => rows.map(({ one }) => one.ref.id))
  return [focused, selected].find((id) => id && ids.includes(id)) ?? ids[0]
})
const openers = () => [...(list?.querySelectorAll<HTMLElement>('.open') ?? [])]

function move(event: KeyboardEvent) {
  const rows = openers()
  const row = (event.target as Element).closest('li')?.querySelector<HTMLElement>('.open')
  const at = row ? rows.indexOf(row) : -1
  if (at < 0 || event.ctrlKey || event.metaKey || event.altKey) return
  const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: rows.length - 1 }[event.key]
  if (to === undefined) return
  event.preventDefault()
  rows[to]?.focus()
}

// What to do with one

interface Bar {
  id: string
  title: string
  words: string
  /** What takes it back, as long as it is still `did`. */
  undo?: Fact
  did?: Attended
  /** With this one open, it is still about what one sees. */
  beside?: string | undefined
  /** It was the open one, and "Undo" opens it again. */
  opens?: Ref
}
let bar = $state.raw<Bar>()
let foot = $state<HTMLElement>()
const steady = new Steady(
  () => {
    const { left, right, bottom } = foot?.getBoundingClientRect() ?? new DOMRect()
    return [left, right, bottom].map(Math.round).join(' ')
  },
  () => false,
)
function say(next: Bar | undefined) {
  bar = next
  if (next) steady.touch()
}
let menu = $state.raw<{ row: Listed; opener: HTMLElement; point?: { x: number; y: number } }>()
let renames = $state.raw<ConversationSummary>()
let finding = $state.raw<{ ask?: { id: string; how: How }; words?: string }>()

const titleOf = (one: ConversationSummary) => visibly(one.title) || untitled
const short = (title: string) => (title.length > 60 ? `${title.slice(0, 59)}…` : title)

/**
 * The rows move up after a press, so the second click of a double click would be for the next one.
 * It counts for nothing, also from the keyboard, which goes to the next one.
 */
let quiet = 0
/**
 * An answer or another tab can move a row under the pointer too. Since when each is seen where it is,
 * which is not before a frame has shown it there, however busy the page is, and not in a hidden tab.
 */
const moved = new Map<string, { since: number }>()
/** While what moves them is what the person just chose, such as unfolding "Done". */
let isOwn = false
function byHand(change: () => void) {
  isOwn = true
  change()
  void tick().then(() => {
    isOwn = false
  })
}
/**
 * On the screen, because a shorter list can also scroll. None while the list is hidden. It measures
 * the row and nothing in it, because the browser leaves out what is in rows that nobody sees.
 */
const tops = () =>
  new Map(
    openers().flatMap(({ dataset, parentElement }) => {
      const row = parentElement?.closest('li')
      if (!row?.getClientRects().length) return []
      return [[dataset.id ?? '', Math.round(row.getBoundingClientRect().top)] as const]
    }),
  )
/** All that can move a row. */
const movers = () => [parts, repositories, problem, bar]
let before = new Map<string, number>()
$effect.pre(() => {
  movers()
  before = untrack(tops)
})
$effect(() => {
  movers()
  const after = untrack(tops)
  for (const id of moved.keys()) if (!after.has(id)) moved.delete(id)
  // The first ones have been nowhere else.
  if (isOwn || before.size === 0) return
  const move = { since: Number.POSITIVE_INFINITY }
  for (const [id, top] of after) if (before.get(id) !== top) moved.set(id, move)
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      move.since = performance.now()
    }),
  )
})
// The open one stays in sight, also when it goes elsewhere in the list, but nothing under the pointer.
const openRow = () => openers().find(({ dataset }) => dataset.id === selected)?.closest('li')
function isInSight() {
  const row = openRow()?.getBoundingClientRect()
  const all = list?.getBoundingClientRect()
  return !!row && !!all && row.top >= all.top && row.bottom <= all.bottom
}
let followed: string | undefined
let wasInSight = false
let isOwed = false
let isPointed = false
function toOpen() {
  if (!isPointed) openRow()?.scrollIntoView({ block: 'nearest' })
}
function follow() {
  isOwed = !isInSight()
  if (!isOwed || isPointed) return
  isOwed = false
  toOpen()
  // Rows have their real height only once they are near what is seen, which can move it again.
  requestAnimationFrame(() => requestAnimationFrame(toOpen))
}
$effect.pre(() => {
  movers()
  wasInSight = untrack(isInSight)
})
$effect(() => {
  movers()
  const id = selected
  untrack(() => {
    if (!openRow()) return
    // Who scrolled away from it stays where they are.
    if (id !== followed || wasInSight) follow()
    followed = id
  })
})
function left() {
  isPointed = false
  release()
  if (isOwed) void tick().then(follow)
}

const isTooSoon = (event: MouseEvent, { one }: Listed) => {
  const since = moved.get(one.ref.id)?.since ?? -settle
  // The keyboard goes with its row.
  return event.timeStamp < quiet || (event.detail > 0 && event.timeStamp < since + settle)
}

/** The button that had the keyboard is gone. Who went on to something else stays there. */
function wasLeft(by: Element | null) {
  const at = document.activeElement
  return at === by || (at === document.body && !by?.isConnected)
}

/**
 * What comes after this one in the list, or else before it. Not what was put away, and not one that
 * is open in another workspace. Without any, it is the form for a new one.
 */
function nextTo(id: string): Ref | null {
  const rows = parts.flatMap(({ rows }) => rows)
  const at = rows.findIndex(({ one }) => one.ref.id === id)
  const isNext = ({ one, group }: Listed) =>
    one.ref.id !== id && !folds(group) && !one.makes && one.closing !== 'delete' && !isUnread(one)
  return (rows.slice(at + 1).find(isNext) ?? rows.slice(0, Math.max(at, 0)).findLast(isNext))?.one.ref ?? null
}

async function attend(row: Listed, fact: Fact, words: string, undo: Fact, goesOn = false) {
  const { one } = row
  const { id } = one.ref
  const next = nextTo(id)
  const at = openers().findIndex((opener) => opener.dataset.id === id)
  const by = document.activeElement
  quiet = performance.now() + settle
  const title = short(titleOf(one))
  const did = await write(id, title, fact)
  if (!did) return
  // Who opened another one meanwhile is there already.
  if (goesOn && selected === id) {
    say({ id, title, words, undo, did, beside: next?.id, opens: one.ref })
    return onChoose(next)
  }
  say({ id, title, words, undo, did, beside: selected })
  await tick()
  const rows = openers()
  if (at >= 0 && wasLeft(by)) rows[Math.min(at, rows.length - 1)]?.focus({ preventScroll: true })
}

async function write(id: string, title: string, fact: Fact) {
  try {
    const did = await from.write(id, fact)
    release()
    quiet = performance.now() + settle
    return did
  } catch (error) {
    say({ id, title, words: `That didn’t work. ${String(error)}` })
    return undefined
  }
}

const done = (row: Listed) =>
  attend(
    row,
    { done: { seen: row.one.mark } },
    `“${short(titleOf(row.one))}” is done.`,
    { done: null },
    true,
  )

/** Who opens another conversation is past it. What went wrong stays until it is read. */
$effect(() => {
  const now = selected
  untrack(() => {
    if (bar?.undo && bar.beside !== now) bar = undefined
  })
})

function later(row: Listed, until: number | undefined) {
  const { one, attended } = row
  const when = until === undefined ? 'something new comes' : atTime(until, Date.now())
  const before = attended.later && attended.later.seen >= one.mark ? attended.later : null
  void attend(
    row,
    { later: { seen: one.mark, ...(until && { until: new Date(until).toISOString() }) } },
    `“${short(titleOf(one))}” is put off until ${when}.`,
    { later: before },
  )
}

const pin = (row: Listed, pinned: boolean) =>
  attend(row, { pinned }, `“${short(titleOf(row.one))}” is ${pinned ? 'pinned' : 'not pinned any more'}.`, {
    pinned: !pinned,
  })

function back(row: Listed) {
  const { one, attended, group } = row
  const words = `“${short(titleOf(one))}” is back in the list.`
  if (group === 'Done') void attend(row, { done: null }, words, { done: attended.done ?? null })
  else void attend(row, { later: null }, words, { later: attended.later ?? null })
}

async function undo(event: Event) {
  if (!bar?.undo || !steady.allows(event)) return
  const { id, title, undo, did, beside, opens } = bar
  const [fact] = Object.keys(undo) as (keyof Attended)[]
  const isSame = fact && JSON.stringify(known?.[id]?.[fact]) === JSON.stringify(did?.[fact])
  if (!isSame)
    return say({ id, title, words: `“${title}” was changed again since, so it stays as it is.` })
  const by = document.activeElement
  if (!(await write(id, title, undo))) return
  say(undefined)
  if (opens && selected === beside) return onChoose(opens)
  await tick()
  const row = openers().find((opener) => opener.dataset.id === id)
  if (wasLeft(by)) (row ?? openers()[0])?.focus()
}

// The menu of a row

function openMenu(event: MouseEvent, row: Listed) {
  if (isTooSoon(event, row)) return
  const opener = event.currentTarget as HTMLElement
  menu = menu?.opener === opener ? undefined : { row, opener }
}

/** With the other button of the pointer, at it, and with the key for menus. */
function openAnywhere(event: MouseEvent & { currentTarget: HTMLElement }, row: Listed) {
  const opener = event.currentTarget.querySelector<HTMLElement>('.more')
  if (!opener) return
  event.preventDefault()
  if (isTooSoon(event, row)) return
  const point = event.button === 2 ? { x: event.clientX, y: event.clientY } : undefined
  menu = { row, opener, ...(point && { point }) }
}

function itemsOf(row: Listed): Items[] {
  const { one, group, attended } = row
  const time = Date.now()
  const isFolded = folds(group)
  const acts: Items['items'] = []
  if (isFolded) acts.push({ words: group === 'Done' ? 'Not done' : 'Bring back', does: () => back(row) })
  if (group !== 'Done' && !works(one) && !waits(one))
    acts.push({ words: 'Done', does: () => void done(row) })
  if (!isFolded) {
    const isPinned = attended.pinned !== undefined
    acts.push({ words: isPinned ? 'Unpin' : 'Pin', does: () => void pin(row, !isPinned) })
  }
  if (!isFolded && one.state === 'ready' && !row.isNew)
    acts.push({
      words: 'Mark as not read',
      does: () => {
        release()
        attention.unread(one.ref.id)
      },
    })
  if (!isUnread(one))
    acts.push({
      words: 'Rename…',
      does: () => {
        renames = one
      },
    })
  const found: Items[] = [{ items: acts }]
  if (works(one)) return found
  if (group !== 'Done' && !isUnread(one))
    found.push({
      label: 'Later',
      items: choices(time).map(({ words, until }) => ({
        words,
        detail: until === undefined ? undefined : atTime(until, time),
        does: () => later(row, until),
      })),
    })
  const find = (how: How) => () => {
    finding = { ask: { id: one.ref.id, how } }
  }
  found.push({
    items: [
      ...(one.copy ? [{ words: 'Remove the copy…', does: find('remove-copy') }] : []),
      { words: 'Delete…', does: find('delete') },
    ],
  })
  return found
}

/** What waits for the person stands out, and nothing else does. */
const isLoud = ({ group, isNew, one }: Listed) =>
  group === 'Needs you' || group === 'New' || (group === 'Pinned' && (isNew || waits(one)))

function open(one: ConversationSummary) {
  const at = matches?.inText.get(one.ref.id)?.entry
  const ref = at === undefined ? one.ref : { ...one.ref, at }
  if (one.makes) onShow(ref)
  else onChoose(ref)
}
const openOne = (id: string) => {
  const row = parts.flatMap(({ rows }) => rows).find(({ one }) => one.ref.id === id)
  if (row) open(row.one)
}
</script>

{#snippet rowOf(row: Listed)}
  {const { one, group } = $derived(row)}
  {const { id: own } = $derived(one.ref)}
  {const title = $derived(titleOf(one))}
  {const draft = $derived(hasDraft(own))}
  {const line = $derived(lineOf(row, now, isOneOnly, draft))}
  {const hit = $derived(matches?.inText.get(own))}
  {const tab = $derived(own === stop ? 0 : -1)}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -- The same menu as its button. -->
  <li
    class={{ on: own === selected, aimed: matches && own === aimed, opened: menu?.row.one.ref.id === own, loud: isLoud(row), aside: row.isAside }}
    data-mark={markOf(row) ?? (draft ? 'draft' : undefined)}
    oncontextmenu={(event) => openAnywhere(event, row)}
  >
    <button
      type="button"
      class="open"
      id="{id}-row-{own}"
      data-id={own}
      aria-current={own === selected ? 'true' : undefined}
      tabindex={tab}
      title={[title, line, engineOf(one), one.failed && visibly(one.failed)].filter(Boolean).join('\n')}
      onfocus={() => (focused = own)}
    >
      <i>
        {#if draft && !markOf(row)}<Icon path="M4 20l1-4L16 5l3 3L8 19z" size={13} />{/if}
      </i>
      <strong>{title}</strong>
      <span class="about">
        {#if hit}
          <small>{#each nearWords(hit.text, 12) as piece, at (at)}{#if piece.found}<mark>{piece.text}</mark>{:else}{piece.text}{/if}{/each}</small>
        {:else if line}<small>{line}</small>{/if}
        <time>{agoOf(row.since, now)}</time>
        {#if engines.size > 1 && engineOf(one)}
          <span class="engine" role="img" aria-label={engineOf(one)}>{engineOf(one)?.[0]}</span>
        {/if}
      </span>
    </button>
    {#if one.closing !== 'delete'}
      <span class="acts">
        {#if folds(group)}
          <button
            type="button"
            class="first"
            tabindex={tab}
            title={group === 'Done' ? 'Not done' : 'Bring back'}
            aria-label="{group === 'Done' ? 'Not done with' : 'Bring back'} “{title}”"
            onclick={(event) => !isTooSoon(event, row) && back(row)}
          >
            <Icon path="M9 14l-4-4 4-4M5 10h9a5 5 0 0 1 0 10h-3" size={16} />
          </button>
        {:else if !works(one) && !waits(one)}
          <button
            type="button"
            class="first"
            tabindex={tab}
            title="Done"
            aria-label="Done with “{title}”"
            onclick={(event) => !isTooSoon(event, row) && void done(row)}
          >
            <Icon path="M5 12.5l4.5 4.5L19 7.5" size={16} />
          </button>
        {/if}
        <button
          type="button"
          class="more"
          tabindex={tab}
          title="Later, pin and more"
          aria-label="More about “{title}”"
          aria-haspopup="menu"
          aria-expanded={menu?.row.one.ref.id === own}
          onclick={(event) => openMenu(event, row)}
        >
          <Icon path="M5 12h.01M12 12h.01M19 12h.01" size={16} />
        </button>
      </span>
    {/if}
  </li>
{/snippet}

<svelte:window onkeydown={({ target }) => !list?.contains(target as Node) && release()} />

<div class={['listed', { flows, bare: isBare }]}>
  {#if head && isBare && words !== undefined}
    <search class="top">
      <input
        type="search"
        aria-label="Words to find"
        aria-controls="{id}-groups"
        aria-activedescendant={aimed && `${id}-row-${aimed}`}
        placeholder="Find in titles and texts"
        autocomplete="off"
        spellcheck="false"
        bind:value={words}
        {@attach focusIt}
        oninput={typed}
        onkeydown={aim}
      />
      <button
        type="button"
        class="find"
        title="Show all again"
        aria-label="Show all again"
        onclick={() => void found()}
      >
        <Icon path="M7 7l10 10M17 7L7 17" size={16} />
      </button>
    </search>
  {:else if head && isBare}
    <div class="top">
      <!-- The heading of the panel says it to a screen reader. -->
      <span class="name" aria-hidden="true">Conversations</span>
      {@render head()}
      <button
        type="button"
        class="find"
        title="Find a conversation"
        aria-label="Find a conversation"
        bind:this={glass}
        onclick={findHere}
      >
        <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" size={18} />
      </button>
    </div>
  {/if}
  {#if repositories.length > 1}
    <div class="head">
      <select
        aria-label="Repository"
        value={repository ?? ''}
        onchange={({ currentTarget }) => narrow(currentTarget.value)}
      >
        <option value="">All repositories</option>
        {#each repositories as one (one)}
          <option value={one}>{partsOf(one).path}</option>
        {/each}
      </select>
    </div>
  {/if}
  <!-- biome-ignore lint/a11y/noStaticElementInteractions: the arrows only go from button to button. -->
  <div class="groups" id="{id}-groups" role="presentation" bind:this={list} {@attach rowPresses(openOne)} onkeydown={move} onpointermove={goesThrough} onpointerleave={left} onpointerenter={(event) => { isPointed = event.pointerType === 'mouse' }}>
    {#if from.unread && !from.read}
      <p class="says" role="alert">
        The conversations can’t be read. {visibly(String(from.unread))}
      </p>
    {:else if problem}
      <p class="says" role="alert">
        Flab can’t read what you pinned, put off or were done with. {visibly(problem)}
      </p>
    {/if}
    {#each parts as { group, all, rows } (group)}
      <section>
        <h3>
          {#if folds(group)}
            <button
              type="button"
              class="fold"
              aria-expanded={unfolded.has(group)}
              onclick={() => {
                byHand(() => {
                  if (!unfolded.delete(group)) unfolded.add(group)
                })
              }}
            >
              {group} <span>{all.length}</span>
            </button>
          {:else}
            {group}
          {/if}
        </h3>
        {#if group === 'Done'}
          <Copies
            of={all.flatMap(({ one }) => (one.copy ? [one] : []))}
            isOpen={unfolded.has(group)}
            {talks}
            titleOf={(one) => short(titleOf(one))}
          />
        {/if}
        {#if rows.length > 0}
          <ul aria-label={group}>
            {#each rows as row (row.one.ref.id)}{@render rowOf(row)}{/each}
          </ul>
        {/if}
        {#if group === 'Earlier' && rows.length < all.length}
          <button
            type="button"
            class="rest"
            onclick={() =>
              byHand(() => {
                showsAll = true
              })}
          >
            Show all {all.length}
          </button>
        {/if}
      </section>
    {/each}
    {#if matches}
      {#if hits?.for === wanted && hits.problem}
        <p class="says" role="alert">Flab can’t search. {visibly(hits.problem)}</p>
      {:else if matches.isDone && parts.length === 0}
        <p class="says quiet" role="status">Nothing here has all of these words.</p>
      {/if}
      {#if matches.isElsewhere}
        <button type="button" class="rest" onclick={() => (finding = { words: wanted })}>
          Look in all conversations
        </button>
      {/if}
    {:else if placed && parts.length === 0}
      <p class="says quiet">What you talk about is listed here.</p>
    {/if}
    {#if !matches && from.read && from.read.length >= most}
      <button type="button" class="rest" onclick={() => (finding = {})}>Find older ones</button>
    {/if}
  </div>

  <!-- Always there, so that a screen reader says it when it appears. -->
  <div role="status">
    {#if bar}
      <div class="bar" bind:this={foot}>
        <p>{bar.words}</p>
        {#if bar.undo}
          <button class="undo" aria-disabled={!steady.ready} onclick={undo}>Undo</button>
        {/if}
        <button class="hide" title="Hide" aria-label="Hide" onclick={() => say(undefined)}>
          <Icon path="M7 7l10 10M17 7L7 17" size={14} />
        </button>
      </div>
    {/if}
  </div>
</div>

{#if menu}
  {#key menu.opener}
    <RowMenu
      id="{id}-menu"
      label="More about “{titleOf(menu.row.one)}”"
      opener={menu.opener}
      point={menu.point}
      groups={itemsOf(menu.row)}
      onClose={() => (menu = undefined)}
    />
  {/key}
{/if}
{#if renames}
  <RenameForm {services} talk={renames} onClose={() => (renames = undefined)} />
{/if}
{#if finding}
  <Finder
    {services}
    ask={finding.ask}
    words={finding.words}
    shown={selected}
    onShow={onChoose}
    onClose={() => (finding = undefined)}
  />
{/if}

<style>
  /* The row of the open one and what is said at the end have a color, which stays inside of the corners. */
  .listed {
    container-type: inline-size;
    overflow: clip;
    border-radius: 0 0 var(--flab-shape-panel) var(--flab-shape-panel);
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    color: var(--flab-text);
  }

  .bare {
    border-radius: var(--flab-shape-panel);
  }

  /* As high as a tool can be there. */
  .flows {
    flex: none;
    max-height: 560px;
  }

  /* As high as the head of the conversation beside it. */
  .top {
    display: flex;
    flex: none;
    align-items: center;
    gap: 4px;
    min-height: 44px;
    padding: 0 8px 0 16px;
  }

  .name {
    flex: 1;
    overflow: hidden;
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* What the list is narrowed to says more than its name. */
  .name:has(~ :global(:is(.product, .where))) {
    display: none;
  }

  .top > :global(:is(.product, .where)) {
    margin-right: auto;
  }

  .find {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    min-height: 32px;
    padding: 0;
    border-radius: var(--flab-shape-item);
    background: none;
  }

  .top input {
    flex: 1;
    min-width: 0;
    min-height: 32px;
    margin-left: -8px;
    padding: 0 8px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    font-size: 13.5px;
  }

  /* The button beside it does the same. */
  .top input::-webkit-search-cancel-button {
    display: none;
  }

  .top input:focus {
    border-color: var(--flab-selected-text);
    outline: none;
    box-shadow: 0 0 0 2px var(--flab-selected-fill);
  }

  mark {
    background: none;
    color: var(--flab-text);
    font-weight: 600;
  }

  .find:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .head {
    flex: none;
    padding: 8px 8px 0;
  }

  select {
    width: 100%;
    min-height: 32px;
    padding: 0 8px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    font-size: 13px;
    text-overflow: ellipsis;
  }

  .groups {
    flex: 1;
    min-height: 0;
    padding: 10px 6px;
    overflow-x: hidden;
    overflow-y: auto;
  }

  section + section {
    margin-top: 14px;
  }

  h3 {
    margin: 0;
    padding: 0 10px 4px;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.5;
  }

  .fold {
    display: flex;
    align-items: center;
    gap: 6px;
    width: calc(100% + 20px);
    min-height: 30px;
    margin: 0 -10px;
    padding: 0 10px;
    border-radius: var(--flab-shape-item);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
  }

  .fold::after {
    content: '';
    width: 6px;
    height: 6px;
    margin-left: auto;
    border: solid currentColor;
    border-width: 0 1.8px 1.8px 0;
    rotate: -45deg;
  }

  .fold[aria-expanded='true']::after {
    rotate: 45deg;
  }

  .fold span {
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    border: 1px solid transparent;
    border-radius: var(--flab-shape-item);
    content-visibility: auto;
    contain-intrinsic-height: auto 54px;
  }

  li + li {
    margin-top: 2px;
  }

  /* It went on from the one above it. */
  .aside {
    margin-left: 18px;
  }

  li:hover,
  .aimed,
  .opened,
  .fold:hover,
  .rest:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .on,
  .on:hover {
    border-color: var(--flab-selected-text);
    background: var(--flab-selected-fill);
  }

  .open {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr);
    grid-column: 1 / -1;
    grid-row: 1;
    align-items: start;
    gap: 0 8px;
    width: 100%;
    min-height: 0;
    padding: 7px 9px;
    border: 0;
    border-radius: inherit;
    background: none;
    color: inherit;
    font-weight: 400;
    line-height: 1.5;
    text-align: left;
  }

  .open:hover {
    box-shadow: none;
  }

  strong,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    unicode-bidi: isolate;
  }

  .open strong {
    font-weight: 450;
  }

  .loud strong {
    font-weight: 600;
  }

  /* A row clips what is outside of it, so the ring is inside. */
  li button:focus-visible {
    outline-offset: -2px;
  }

  /* Where nothing is to be said, the time is first. */
  .about {
    display: flex;
    grid-column: 2;
    gap: 4px;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    line-height: 1.4;
  }

  .about > * {
    flex: none;
  }

  small {
    flex: 0 1 auto;
    font-size: inherit;
  }

  small + time::before {
    content: '·';
    margin-right: 4px;
  }

  time {
    font-variant-numeric: tabular-nums;
  }

  .engine {
    display: grid;
    place-items: center;
    align-self: center;
    width: 14px;
    height: 14px;
    margin-left: auto;
    border-radius: 4px;
    background: var(--flab-quiet);
    font-size: 9.5px;
    font-weight: 600;
    line-height: 1;
  }

  /* The marks. The words of the second line say the same. */
  i {
    width: 10px;
    height: 10px;
    margin-top: 6px;
    border-radius: 50%;
  }

  /* A pen, which is no dot: nothing waits for the person but their own words. */
  [data-mark='draft'] i {
    width: 13px;
    height: 13px;
    margin-top: 4px;
    color: var(--flab-attention-text);
  }

  [data-mark='asks'] i {
    background: var(--flab-attention-text);
  }

  [data-mark='new'] i {
    background: var(--flab-selected-text);
  }

  [data-mark='stopped'] i,
  [data-mark='failed'] i {
    border-radius: 2px;
    background: var(--flab-bad-text);
  }

  [data-mark='works'] i {
    border: 2px solid var(--flab-line);
    border-top-color: var(--flab-selected-text);
    animation: turn 1s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    [data-mark='works'] i {
      animation: none;
    }
  }

  .acts {
    display: flex;
    grid-column: 2;
    grid-row: 1;
    align-self: start;
    gap: 2px;
    margin: 4px 4px 0 0;
  }

  .acts button {
    display: grid;
    place-items: center;
    width: 28px;
    min-height: 28px;
    padding: 0;
    border-radius: var(--flab-shape-item);
    background: none;
    color: var(--flab-text-quiet);
  }

  .acts button:hover,
  .acts [aria-expanded='true'] {
    background: var(--flab-panel);
    box-shadow: none;
    color: var(--flab-text);
  }

  .more :global(svg) {
    stroke-width: 3.5;
  }

  /* They come over the end of the title while the pointer or the keyboard is there. */
  @media (hover: hover) and (pointer: fine) {
    .acts {
      opacity: 0;
      pointer-events: none;
    }

    li:is(:hover, .opened, :has(:focus-visible)) {
      .acts {
        opacity: 1;
        pointer-events: auto;
      }

      strong {
        margin-right: 56px;
      }
    }
  }

  @media not ((hover: hover) and (pointer: fine)) {
    .open {
      grid-column: 1;
      min-height: 44px;
      align-content: center;
    }

    .acts {
      align-self: center;
      margin: 0;
    }

    .acts button {
      width: 44px;
      min-height: 44px;
    }

    .fold,
    .rest,
    select {
      min-height: 44px;
    }

    /* The title needs the whole width, so the buttons are beside the second line. */
    @container (width < 300px) {
      li {
        contain-intrinsic-height: auto 80px;
      }

      .open {
        grid-column: 1 / -1;
        align-content: start;
        min-height: 78px;
      }

      .about {
        margin: 12px 88px 0 0;
      }

      .acts {
        align-self: end;
      }
    }
  }

  .rest {
    width: 100%;
    min-height: 32px;
    margin-top: 4px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
  }

  .says {
    padding: 4px 10px;
    overflow-wrap: anywhere;
  }

  .says[role='alert'] {
    margin-bottom: 10px;
    padding: 8px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  [role='status'] {
    flex: none;
    max-height: 60%;
    overflow: auto;
  }

  /* One quiet line, because nothing in it has to be read. */
  .bar {
    display: flex;
    align-items: center;
    gap: 2px;
    min-height: 36px;
    padding: 2px 6px 2px 16px;
    border-top: 1px solid var(--flab-line);
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .bar p {
    flex: 1;
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }

  .bar button {
    flex: none;
    min-height: 30px;
    padding: 0 8px;
    border-radius: 7px;
    background: none;
    color: var(--flab-text);
    font-size: inherit;
    font-weight: 500;
  }

  .bar button:hover {
    background: var(--flab-quiet);
  }

  .bar .hide {
    display: grid;
    place-items: center;
    width: 30px;
    padding: 0;
    color: inherit;
  }

  .bar [aria-disabled='true'] {
    color: var(--flab-text-quiet);
  }

  @media (pointer: coarse) {
    .find,
    .bar button {
      min-width: 44px;
      min-height: 44px;
    }
  }
</style>
