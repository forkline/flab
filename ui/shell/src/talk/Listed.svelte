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
import type { Looked } from '../opened.ts'
import { untitled, visibly } from '../visibly.ts'
import { watched } from '../watched.svelte.ts'
import { isSameAddress, partsOf } from '../where.ts'
import Finder from './Finder.svelte'
import {
  areOneOnly,
  asBefore,
  atTime,
  type CopyWords,
  choices,
  copyWords,
  type Group,
  groups,
  isUnread,
  type Listed,
  lineOf,
  listed,
  markOf,
  nextBack,
  waits,
  works,
} from './listed.ts'
import RowMenu, { type Items } from './RowMenu.svelte'
import RenameForm from './RenameForm.svelte'
import { becameOf, lookAt } from './removing.ts'
import type { TalkServices } from './services.ts'
import type { How, Removal } from './source.ts'
import { Steady, settle } from './steady.svelte.ts'
import { sizeOf } from './words.ts'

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

/** The core gives no more at once. The newest are those that began last. */
const most = 500
/** Of those that nothing is to be done with, so many are there at first. */
const mostEarlier = 50

const local = (kind: string, id: string): Ref => ({ connection: 'local', kind, id })
const read = untrack(() =>
  watched(
    api,
    (reader) =>
      reader.list('flab/conversation', local('flab/limit', String(most))) as Promise<
        ConversationSummary[]
      >,
  ),
)
onDestroy(() => read.close())

let known = $state.raw<Record<string, Attended>>()
let looked = $state.raw<Looked>()
/** Why what the person did can't be read. The conversations are there all the same. */
let problem = $state('')
let reads = 0
async function readAttention() {
  const mine = ++reads
  const [did, saw] = await Promise.allSettled([
    untrack(() => attention).read(),
    untrack(() => attention).looked(),
  ])
  if (mine !== reads) return
  looked = saw.status === 'fulfilled' ? saw.value : { opened: {}, on: {} }
  if (did.status === 'fulfilled') known = did.value
  else known ??= {}
  problem = did.status === 'fulfilled' ? '' : String(did.reason)
}
void readAttention()
onDestroy(untrack(() => attention).onChange(() => void readAttention()))

let titles = $state.raw<Record<string, string>>({})
void untrack(() => talks)
  .engines()
  .then(({ about = {} }) => {
    titles = Object.fromEntries(Object.entries(about).map(([name, { title }]) => [name, title]))
  })
  // Then its row has the name from the settings.
  .catch(() => {})

/** Pinned ones and those put off that began before all of these. "Later" is a promise. */
const far = $derived.by(() => {
  if (!read.value || !known) return ''
  const there = new Set(read.value.map(({ ref }) => ref.id))
  const missing = Object.entries(known).filter(
    ([id, { pinned, later }]) => (pinned || later) && !there.has(id),
  )
  return missing.map(([id]) => id).join(' ')
})
let fetched = $state.raw<ConversationSummary[]>([])
$effect(() => {
  const ids = far.split(' ').filter(Boolean)
  if (ids.length === 0) return
  const one = untrack(() =>
    watched(api, async (reader) => {
      const all = await Promise.allSettled(
        ids.map((id) => reader.read(local('flab/conversation', id)) as Promise<ConversationSummary>),
      )
      return all.flatMap((answer) => (answer.status === 'fulfilled' ? [answer.value] : []))
    }),
  )
  $effect(() => {
    fetched = one.value ?? []
  })
  return () => {
    one.close()
    fetched = []
  }
})

const all = $derived.by(() => {
  const byId = new Map((read.value ?? []).map((one) => [one.ref.id, one]))
  for (const one of [...services.asking, ...fetched])
    if (!byId.has(one.ref.id)) byId.set(one.ref.id, one)
  return [...byId.values()]
})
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

// Where each stands

let now = $state(Date.now())
$effect(() => {
  const look = () => {
    if (document.visibilityState === 'visible') now = Date.now()
  }
  const timer = setInterval(look, 20_000)
  document.addEventListener('visibilitychange', look)
  return () => {
    clearInterval(timer)
    document.removeEventListener('visibilitychange', look)
  }
})
$effect(() => {
  const next = nextBack(known ?? {}, now)
  // The timer above is enough for one that is far away.
  if (next === undefined || next - now > 60_000) return
  const timer = setTimeout(() => {
    now = Date.now()
  }, next - now)
  return () => clearTimeout(timer)
})

const placed = $derived.by(() => {
  if (!read.value || !known || !looked) return
  const shown = ofProduct.filter(
    (one) =>
      !repository || asks(one) || one.repository?.some((other) => isSameAddress(other, repository)),
  )
  return listed(shown, known, looked, now)
})
$effect(() => {
  if (placed || read.problem) untrack(onRead)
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
const folds = (group: Group) => group === 'Later' || group === 'Done'
const rowsOf = (group: Group, rows: Listed[]) => {
  if (folds(group) && !unfolded.has(group)) return []
  return group === 'Earlier' && !showsAll ? rows.slice(0, mostEarlier) : rows
}
const parts = $derived(
  groups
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
  /** It asks whether the private copy goes too. */
  copy?: { sure: string; size: number; words: CopyWords; changed: boolean }
  /** Its private copy is being removed, which nothing can stop. */
  goes?: boolean
}
let bar = $state.raw<Bar>()
/** What became of a private copy while something else was done. */
let told = $state.raw<string[]>([])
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
let finding = $state.raw<{ ask?: { id: string; how: How } }>()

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
const movers = () => [parts, repositories, problem, bar, told]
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

async function attend(row: Listed, fact: Fact, words: string, undo: Fact) {
  const { one } = row
  const { id } = one.ref
  const at = openers().findIndex((opener) => opener.dataset.id === id)
  const by = document.activeElement
  quiet = performance.now() + settle
  const title = short(titleOf(one))
  const did = await write(id, title, fact)
  if (!did) return
  say({ id, title, words, undo, did })
  await tick()
  const rows = openers()
  if (at >= 0 && wasLeft(by)) rows[Math.min(at, rows.length - 1)]?.focus({ preventScroll: true })
}

async function write(id: string, title: string, fact: Fact) {
  try {
    const did = await attention.attend(id, fact)
    // A look that is on its way may not have this yet. The event brings another one.
    reads++
    known = { ...known, [id]: did }
    release()
    now = Date.now()
    quiet = performance.now() + settle
    void readAttention()
    return did
  } catch (error) {
    say({ id, title, words: `That didn’t work. ${String(error)}` })
    return undefined
  }
}

async function done(row: Listed) {
  const { one } = row
  await attend(row, { done: { seen: one.mark } }, `“${short(titleOf(one))}” is done.`, { done: null })
  if (one.copy && bar?.id === one.ref.id && bar.undo) await askCopy(bar)
}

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
  const { id, title, undo, did } = bar
  const [fact] = Object.keys(undo) as (keyof Attended)[]
  const isSame = fact && JSON.stringify(known?.[id]?.[fact]) === JSON.stringify(did?.[fact])
  if (!isSame)
    return say({ id, title, words: `“${title}” was changed again since, so it stays as it is.` })
  const by = document.activeElement
  if (!(await write(id, title, undo))) return
  say(undefined)
  await tick()
  const row = openers().find((opener) => opener.dataset.id === id)
  if (wasLeft(by)) (row ?? openers()[0])?.focus()
}

// Its private copy

/** Without a second press, it stays. What it says are the facts that this press agrees to. */
async function askCopy(asked: Bar) {
  const outcome = await talks.remove(asked.id, 'remove-copy')
  // It says why under "Remove the copy…". Nobody asked for it here.
  if (bar !== asked || outcome.result !== 'done') return
  shows(asked, outcome.value)
}

function shows(asked: Bar, { sure, loses, changed = false }: Removal) {
  if (!sure || !loses) return
  say({ ...asked, copy: { sure, size: loses.size, words: copyWords(loses), changed } })
}

let isOver = false
onDestroy(() => {
  isOver = true
})

async function removeCopy(event: Event) {
  const asked = bar
  if (!asked?.copy || !steady.allows(event)) return
  const { copy, ...rest } = asked
  const { id, title } = asked
  let last: Bar = { ...rest, words: `${asked.words} Flab is removing its private copy…`, goes: true }
  let lastTold = ''
  say(last)
  /** Something else can have been done meanwhile, and this is said all the same. */
  const tell = (next: Omit<Bar, 'words'>, words: string) => {
    if (bar === last) {
      last = { ...next, words: `${asked.words} ${words}` }
      return say(last)
    }
    const line = `“${title}”: ${words}`
    told = [...told.filter((one) => one !== lastTold), line]
    lastTold = line
  }
  const outcome = await talks.remove(id, 'remove-copy', copy.sure)
  if (outcome.result === 'refused') return tell(rest, notRemoved(outcome.reason))
  if (outcome.result === 'done' && !outcome.value.going_on) {
    if (!outcome.value.loses) return tell(rest, whatBecame(outcome.value))
    if (bar === last) return shows(asked, outcome.value)
    return tell(rest, 'Something changed in its private copy, so it wasn’t removed.')
  }
  // It can have failed after it was decided, also half way. Flab tries that again by itself, after
  // longer and longer pauses, so nobody asks for it here.
  if (outcome.result === 'unknown' && outcome.reason) {
    const now = await lookAt(talks, id)
    const why = visibly(outcome.reason)
    if (!now) return tell(rest, `It isn’t known if its private copy was removed. ${why}`)
    if (now.going_on)
      return tell({ id, title }, `Its private copy isn’t all removed. Flab tries again later. ${why}`)
    return tell(rest, now.done ? whatBecame(now) : notRemoved(outcome.reason))
  }
  // Nothing is offered to be undone until it is known.
  tell(
    { id, title },
    outcome.result === 'done'
      ? 'Flab goes on removing its private copy.'
      : 'Flab didn’t answer, so it isn’t known yet if its private copy was removed.',
  )
  const became = await becameOf(talks, id, 'remove-copy', () => isOver)
  if (isOver) return
  if (!became)
    tell(rest, 'It still isn’t known if its private copy was removed. Look at it again later.')
  else if ('refused' in became) tell(rest, notRemoved(became.refused))
  else if (became.going_on)
    tell({ id, title }, 'Its private copy still isn’t all removed. Flab goes on trying.')
  else tell(rest, whatBecame(became))
}

const notRemoved = (why = '') => `Its private copy wasn’t removed. ${visibly(why)}`.trimEnd()

function whatBecame({ done, left = [] }: Removal) {
  if (left.length > 0) {
    const some = left.slice(0, 3).map(({ path, why }) => `${visibly(path)} (${visibly(why)})`)
    const rest = left.length > 3 ? ` and ${left.length - 3} more` : ''
    return `Not all of its private copy could be removed. Still there: ${some.join(', ')}${rest}.`
  }
  return done ? 'Its private copy is removed.' : notRemoved()
}

function keepCopy() {
  if (!bar) return
  const { copy: _, ...rest } = bar
  say(rest)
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
  if (one.makes) onShow(one.ref)
  else onChoose(one.ref)
}
</script>

{#snippet rowOf(row: Listed)}
  {const { one, group } = $derived(row)}
  {const { id: own } = $derived(one.ref)}
  {const title = $derived(titleOf(one))}
  {const draft = $derived(hasDraft(own))}
  {const line = $derived(lineOf(row, now, isOneOnly, draft))}
  {const tab = $derived(own === stop ? 0 : -1)}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -- The same menu as its button. -->
  <li
    class={{ on: own === selected, opened: menu?.row.one.ref.id === own, loud: isLoud(row) }}
    data-mark={markOf(row) ?? (draft ? 'draft' : undefined)}
    oncontextmenu={(event) => openAnywhere(event, row)}
  >
    <button
      type="button"
      class="open"
      data-id={own}
      aria-current={own === selected ? 'true' : undefined}
      tabindex={tab}
      title={[title, line, engineOf(one), one.failed && visibly(one.failed)].filter(Boolean).join('\n')}
      onfocus={() => (focused = own)}
      onclick={(event) => !isTooSoon(event, row) && open(one)}
    >
      <i>
        {#if draft && !markOf(row)}<Icon path="M4 20l1-4L16 5l3 3L8 19z" size={13} />{/if}
      </i>
      <strong>{title}</strong>
      <span class="about">
        {#if line}<small>{line}</small>{/if}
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
  {#if head && isBare}
    <div class="top">
      <!-- The heading of the panel says it to a screen reader. -->
      <span class="name" aria-hidden="true">Conversations</span>
      {@render head()}
      <button
        type="button"
        class="find"
        title="Find a conversation"
        aria-label="Find a conversation"
        onclick={() => (finding = {})}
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
  <div class="groups" role="presentation" bind:this={list} onkeydown={move} onpointermove={goesThrough} onpointerleave={release}>
    {#if read.problem && !read.value}
      <p class="says" role="alert">
        The conversations can’t be read. {visibly(String(read.problem))}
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
    {#if placed && parts.length === 0}
      <p class="says quiet">What you talk about is listed here.</p>
    {/if}
    {#if read.value && read.value.length >= most}
      <button type="button" class="rest" onclick={() => (finding = {})}>Find older ones</button>
    {/if}
  </div>

  <!-- Always there, so that a screen reader says it when it appears. -->
  <div role="status">
    {#if told.length > 0}
      <div class="bar">
        {#each told as words, at (at)}<p>{words}</p>{/each}
        <span class="does"><button onclick={() => (told = [])}>Hide</button></span>
      </div>
    {/if}
    {#if bar}
      <div class="bar" bind:this={foot}>
        <p>{bar.words}</p>
        {#if bar.copy}
          {const { size, words, changed } = $derived(bar.copy)}
          <p>
            {#if changed}Something changed since you looked, so nothing was removed.{/if}
            <strong>Remove its private copy too?</strong>
            {#if words.unsure}
              Flab can’t say all that would be lost.
            {:else}
              {sizeOf(size)}.
              {words.kept ? `Kept as a patch: ${words.kept}.` : 'No file in it was changed.'}
              {#if words.lost}<b>Lost: {words.lost}.</b>{/if}
              You can’t go on with the conversation then.
            {/if}
          </p>
        {/if}
        <span class="does">
          {#if bar.copy}
            {#if !bar.copy.words.unsure}
              <button aria-disabled={!steady.ready} onclick={removeCopy}>
                Remove the copy
              </button>
            {/if}
            <button onclick={keepCopy}>Keep it</button>
            <button
              onclick={() => {
                if (bar) finding = { ask: { id: bar.id, how: 'remove-copy' } }
                keepCopy()
              }}
            >
              Look at it…
            </button>
          {/if}
          {#if bar.undo && !bar.goes}
            <button aria-disabled={!steady.ready} onclick={undo}>Undo</button>
          {/if}
          {#if !bar.copy && !bar.goes}<button onclick={() => say(undefined)}>Hide</button>{/if}
        </span>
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

  li:hover,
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
    gap: 5px;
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
    content: '· ';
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

  .bar {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-top: 1px solid var(--flab-line);
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .bar strong {
    white-space: normal;
  }

  .does {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .does button {
    min-height: 32px;
    padding: 0 10px;
    background: var(--flab-panel);
    color: var(--flab-text);
    font-size: 13px;
  }

  .does [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  @media (pointer: coarse) {
    .does button {
      min-height: 44px;
    }
  }
</style>
