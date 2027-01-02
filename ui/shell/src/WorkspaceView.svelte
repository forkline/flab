<script lang="ts">
import type { Theme } from '@forkline/flab-tool/protocol'
import type { Snippet } from 'svelte'
import { tick, untrack } from 'svelte'
import { MediaQuery, SvelteSet } from 'svelte/reactivity'
import Arrange from './Arrange.svelte'
import type { FileColumn, FilePlace, Problem } from './api.ts'
import { type Arranger, idOf } from './arranging.svelte.ts'
import { type Board, type Opened, type Tool, titleOf, waits } from './board.svelte.ts'
import Cover from './Cover.svelte'
import Elsewhere from './Elsewhere.svelte'
import { elsewhere } from './elsewhere.svelte.ts'
import ForNow from './ForNow.svelte'
import { frameIn } from './frames.ts'
import Held from './Held.svelte'
import Icon from './Icon.svelte'
import LocalPage from './LocalPage.svelte'
import { type Cell, type Column, panelsIn, place, type Spot, stack, wideAt } from './layout.ts'
import Overlay from './Overlay.svelte'
import type { Act } from './PanelMenu.svelte'
import type { Wired } from './Preview.svelte'
import ProblemList from './ProblemList.svelte'
import type { Comments } from './point/marks.ts'
import { pointing } from './point/spot.ts'
import { openRecovery } from './recovery.ts'
import Slot, { heightKeyOf, type Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import { bringTo } from './talk/keyboard.ts'
import type { Queue } from './talk/queue.svelte.ts'
import { settingsOf, valuesOf } from './tool-settings.ts'
import { quoted } from './visibly.ts'
import { isFlabs, type Workspace } from './workspaces.ts'
import YoursButton, { whatChanged } from './YoursButton.svelte'
import YoursLine from './YoursLine.svelte'

interface Draft {
  markOf(slot: Opened): 'new' | 'changed' | undefined
  /** Whether only a conversation has the tool of this panel. Then `panel` draws it. */
  isMade(slot: Opened): boolean
  panel: Snippet<[Opened, Wired]>
  /** The panels that the last step changed. */
  touched: readonly string[]
  /** The person closed a panel, which is a step of the draft. */
  onChanged(): void
}

interface Props {
  workspace: Workspace
  board: Board
  services: Services
  theme: Theme
  phone: boolean
  /** The page shows this workspace, and no other one. */
  isHere?: boolean
  /** Below the title, if there is more to say than the workspace's own note. */
  note?: string
  /** Where in the workspace this is, beside its title, which then leads back to all of it. */
  crumb?: string | undefined
  /** After the title. */
  controls?: Snippet
  /** Where this workspace is given away, if it is one of yours. */
  shareAt?: string | undefined
  /** Instead of the tools, while they would have nothing to show. */
  instead?: Snippet
  /** Between the title and the panels. */
  above?: Snippet
  /** On a page that flows, right after this panel, or on top if it isn't there. */
  after?: { panel: string; content: Snippet } | undefined
  /** Below the panels. */
  below?: Snippet
  /** What the heading and the part above the panels say is known, or can't be. */
  isRead?: boolean
  /** All that decides which buttons the heading has is known, or can't be. */
  isHeadingRead?: boolean
  /** What is wrong with the file of this workspace, or with one that would be here. */
  problems?: Problem[]
  /** The person pressed “Open it” for the panel with this key. */
  onOpenIt(key: string): Promise<void>
  /** Whether the file with the name of one of Flab's takes its place. */
  onUse(use: boolean): void
  /** What the line about your arrangement can do. */
  isPutAway: boolean | 'saved'
  onSave: (() => void) | undefined
  onBack(): void
  onUndo(): void
  onDifference(): void
  /** Keeps what was changed for now, where that can be done. */
  onKeep?: (() => void) | undefined
  onPutBack(): void
  onNewWork(): void
  onCommands(): void
  /** To the form for a new panel. Missing if Flab can't make one. */
  onMake?: ((spot: Spot | undefined) => void) | undefined
  /** A panel was being made for this workspace, and isn't saved. */
  isMaking?: boolean
  /**
   * The conversation that is shown now was chosen, also none of them, or the person just began it in
   * the form. A tool of theirs can also choose by itself.
   */
  onTalked?: (how: 'chosen' | 'begun' | 'in a tool') => void
  /** The person wants to choose or do something else with this panel. */
  onMenu(slot: Opened, acts?: Act[]): void
  /** Missing where nothing can be kept, such as with sample data. */
  arranger?: Arranger | undefined
  /** What can be added while arranging. */
  tools: readonly Tool[]
  adds: Adds
  /** Instead of the title and all beside it. It gets how to arrange, where that can be done. */
  heading?: Snippet<[(() => void) | undefined]> | undefined
  /** A workspace that is in the making. */
  draft?: Draft | undefined
}

const {
  workspace,
  board,
  services,
  theme,
  phone,
  isHere = true,
  note,
  crumb,
  controls,
  shareAt,
  instead,
  above,
  after,
  below,
  isRead = true,
  isHeadingRead = true,
  problems = [],
  onOpenIt,
  onUse,
  isPutAway,
  onSave,
  onBack,
  onUndo,
  onDifference,
  onKeep,
  onPutBack,
  onNewWork,
  onCommands,
  onMake,
  isMaking = false,
  onTalked,
  onMenu,
  arranger,
  tools,
  adds,
  heading: ownHeading,
  draft,
}: Props = $props()

const isArranging = $derived(arranger?.on === workspace.id)
const here = $derived({ board, workspace })
let heading = $state<HTMLElement>()
/** The workspace in the page, which App makes around these parts. */
const view = $derived(heading?.parentElement ?? undefined)
let arranging = $state<Arrange>()
let overlay = $state<Overlay>()
let arrangeButton = $state<HTMLButtonElement>()
/** One that is made of panels, which are there to be seen. */
const canArrange = $derived(arranger && workspace.layout && !workspace.gone && !instead)

export function arrange() {
  if (canArrange && !isArranging) void arranging?.start()
}

const onPutBackYours = $derived(
  arranger?.canPutBack(workspace) ? () => arranger.putBack(here) : undefined,
)
/** What you arranged is what one sees, so a button says so. */
const isYours = $derived(
  !isArranging && !draft && !workspace.made && !!workspace.yours?.columns && !workspace.yours.unreadable,
)
let yours = $state<HTMLElement>()
// The keyboard was in that button when it goes, such as after “Back to Flab’s”.
let wasInYours = false
$effect.pre(() => {
  if (!isYours) wasInYours = untrack(() => !!yours?.contains(document.activeElement))
})
$effect(() => {
  if (isYours || !wasInYours) return
  wasInYours = false
  if (!isArranging) focusArrange()
})
/** The button that leads to arranging, or the panel whose menu has it. */
function focusArrange() {
  const talks = `#slot-${(talker ?? panels[0])?.id}`
  ;(arrangeButton ?? view?.querySelector<HTMLElement>(talks))?.focus({ preventScroll: true })
}

/**
 * A joined one is one page: a line between its panels, and no row above them. What that row has is in
 * the list of conversations and in the menu of each panel. A phone and arranging have the row, and so
 * does one without a conversation: nothing else there has a menu and a head in every case.
 */
const joined = $derived(
  workspace.layout?.joined === true &&
    !phone &&
    !isArranging &&
    !ownHeading &&
    !instead &&
    !crumb &&
    board.slots.some(({ tool }) => tool.talks),
)
/** What can be done with all of the workspace, for the menus of its panels. */
const acts = $derived.by((): Act[] | undefined => {
  if (!joined) return
  const found: Act[] = []
  if (board.changed) {
    if (onKeep) found.push({ words: 'Keep what is open here', does: onKeep })
    found.push({ words: 'Put back what was here', does: onPutBack })
  }
  if (canArrange) found.push({ words: 'Arrange this workspace', does: arrange, isFirst: true })
  if (workspace.yours?.before && !workspace.yours.columns)
    found.push({ words: 'Bring back how you arranged it', does: onUndo })
  if (isYours) {
    const changed = whatChanged(workspace)
    const about = changed ? `${changed}. You see yours.` : 'Arranged by you.'
    if (onPutBackYours) found.push({ words: 'Undo how you arranged it', does: onPutBackYours, about })
    found.push({ words: 'Show the difference', does: onDifference, about })
    if (onSave) found.push({ words: 'Save to the file', does: onSave, about })
    found.push({ words: workspace.file ? 'Use the file' : 'Back to Flab’s', does: onBack, about })
  }
  if (shareAt) found.push({ words: 'Share', does: () => (location.hash = shareAt) })
  return found
})

/** The one button of a workspace with nothing in it. */
async function addFirst() {
  if (!isArranging) await arranging?.start()
  arranging?.place(undefined)
}

/** The one panel that a phone shows. */
let front = $state<number>()
const panels = $derived(board.ordered())
/** The list of conversations has a panel of its own here, and the one that is talked in none. */
const list = $derived(panels.find(({ tool }) => tool.name === 'flab/conversations'))
const talker = $derived(panels.find(({ tool }) => tool.talks))
/** Flab's own queue, which the conversation here goes through. */
const edge = $derived(
  panels.find(({ tool }) => tool.name === 'flab/queue' && tool.from === 'flab'),
)
let queue = $state.raw<Queue>()
const about = $derived(note ?? (edge ? queue?.words : undefined) ?? workspace.note)
/** Without a conversation that is open, a phone begins at the list, if it's known to have some. */
const first = $derived(
  phone && list?.panel?.hidden_when_empty && talker && !board.talk(talker) ? list : panels[0],
)
const shown = $derived(panels.find(({ id }) => id === front) ?? first)
// The list can come while somebody writes already.
$effect.pre(() => {
  if (!list) return
  untrack(() => {
    const at = talker && document.getElementById(`slot-${talker.id}`)
    if (front === undefined && at?.contains(document.activeElement)) front = talker?.id
  })
})
// Coming back to a conversation that never began is the same as coming here.
$effect(() => {
  if (!isHere) untrack(leaveTalk)
})
export function leaveTalk() {
  if (talker && front === talker.id && !board.talk(talker)) front = undefined
}

const flows = $derived(workspace.layout?.flows ?? workspace.flows ?? false)
/*
 * On a page that flows, a panel gets its height with its first answers. So what is above the panels
 * is seen once it is known, and each panel once it and those before it have theirs: nothing that one
 * sees moves while the rest loads. An answer can take long, such as one about a connection that
 * doesn't reply. So after a moment, a panel whose height is remembered is seen as high as it was,
 * and holds up nobody. After a while all of it is seen, whatever is still missing.
 */
const soon = 1_000
const longest = 6_000
let isDue = $state(false)
let isLate = $state(false)
$effect(() => {
  const timers = [
    setTimeout(() => (isDue = true), soon),
    setTimeout(() => (isLate = true), longest),
  ]
  return () => timers.forEach(clearTimeout)
})
/** What was remembered before anything here said its height. */
const remembered = new Set(Object.keys(localStorage))
/** The panels whose first answers are there. */
const answered = new SvelteSet<number>()
const seen = new SvelteSet<number>()
$effect(() => {
  if (!isRead) return
  for (const slot of panels) {
    const isKept = isDue && remembered.has(heightKeyOf(slot.tool.name))
    if (!isKept && !answered.has(slot.id) && !slot.missing && !waits(slot, board.wiring)) break
    seen.add(slot.id)
  }
})
const isUnseen = (id: number) => flows && !isLate && !isArranging && !seen.has(id)
/** Two frames later, when its place and those of the others are measured. */
const settle = (id: number) =>
  requestAnimationFrame(() => requestAnimationFrame(() => answered.add(id)))

const talksAmongOthers = $derived(list !== undefined && talker !== undefined)
/** On a phone, a conversation has the whole screen then, and an arrow leads back to the list. */
const isTalking = $derived(
  phone && !flows && talksAmongOthers && shown?.tool.talks !== undefined && shown.tool.talks !== null,
)
/** A phone shows one of several panels, and a row to choose it. */
const inTabs = $derived(talksAmongOthers ? panels.filter(({ tool }) => !tool.talks) : panels)
const hasTabs = $derived(phone && !flows && !isTalking && inTabs.length > 1)

/** What stands after a panel has a place like one, and this is its id. No panel has one below zero. */
const afterId = -1
const anchor = $derived(after && board.slots.find(({ panel }) => panel?.id === after.panel))
const isAfterUnseen = $derived(
  flows && !isLate && !isArranging && (!isRead || (anchor !== undefined && !seen.has(anchor.id))),
)
/** How far below its cell a panel begins, where tabs are above it. */
const bar = 50
/** The panels that were brought to the front, the latest last. */
let raised = $state.raw<number[]>([])
const frontOf = (ids: number[]) => raised.findLast((id) => ids.includes(id)) ?? ids[0]
/** How high each panel is, on a page that flows. */
const heights = $state<Record<number, number>>({})
let gap = $state(16)

/** Keeps in `heights` how high something is. A panel that is behind another one keeps what it had. */
const measured = (id: number) => (element: HTMLElement) => {
  const measure = () => {
    if (element.offsetHeight > 0 || id === afterId) heights[id] = element.offsetHeight
  }
  const observer = new ResizeObserver(measure)
  observer.observe(element)
  measure()
  return () => observer.disconnect()
}

/** The columns of the layout with the panels that are open, and those that the person opened. */
function columnsOf(layout: readonly FileColumn[]) {
  const flabs = isFlabs(workspace.id)
  const places = board.sides()?.places
  const slotOf = (id: string) =>
    board.slots.find((slot) => slot.panel?.id === id) ?? places?.get(id)
  const column = (width: number | undefined, cells: Cell[]): Column => {
    const slots = cells.flatMap(inside)
    // In one of Flab's own, the panel on top says how wide its column is.
    const needs = needOf(flabs ? slots.slice(0, 1) : slots)
    const own = needs === 'narrow' ? 'list' : needs === 'wide' ? 'board' : needs
    return { width, cells, needs: flabs ? own : needs }
  }
  const inside = (cell: Cell): Opened[] =>
    'ids' in cell
      ? cell.ids.flatMap((id) => board.slots.find((slot) => slot.id === id) ?? [])
      : cell.columns.flatMap((one) => one.cells.flatMap(inside))
  const cellsOf = (at: FilePlace): Cell[] => {
    if ('columns' in at) {
      const columns = at.columns.flatMap(columnOf)
      return columns.length > 0 ? [{ height: at.height, columns }] : []
    }
    const panels = 'tabs' in at ? at.tabs : [at]
    const ids = panels.flatMap(({ id }) => slotOf(id)?.id ?? [])
    return ids.length > 0 ? [{ height: at.height, ids }] : []
  }
  const columnOf = ({ width, panels }: FileColumn): Column[] => {
    const cells = panels.flatMap(cellsOf)
    return cells.length > 0 ? [column(width, cells)] : []
  }
  return { columns: layout.flatMap(columnOf), column, inside }
}

/** The cells with panels, also those in columns within a column. */
const leaves = (cell: Cell): Extract<Cell, { ids: number[] }>[] =>
  'ids' in cell ? [cell] : cell.columns.flatMap((one) => one.cells.flatMap(leaves))

/** In a window as narrow as this, the lists of Work give way to what one looks at. */
const cramped = new MediaQuery('width < 1200px')
/**
 * What isn't seen now: the lists, once somebody opened something beside the conversation, and until
 * then what came there by itself, such as the first work item, which its list selects. It stays in
 * the page.
 */
const givesWay = $derived.by(() => {
  const sides = board.sides()
  if (!sides || phone || isArranging || !cramped.current) return []
  if (sides.lists.length === 0 || sides.beside.length === 0) return []
  if (!sides.beside.some(({ id, panel }) => !panel || raised.includes(id))) return sides.beside
  // A list that somebody brought back stays while they go through it, until they open something else.
  const last = raised.findLast((one) =>
    [...sides.lists, ...sides.beside].some(({ id }) => id === one),
  )
  return sides.lists.some(({ id }) => id === last) ? [] : sides.lists
})
/** The one that has what stands beside the title elsewhere: the list, or the conversation without one. */
const headed = $derived(
  [list, edge].find((slot) => slot && !givesWay.includes(slot)) ??
    talker ??
    panels.find(({ web }) => web === undefined),
)

// Whoever was in what gives way goes on in what came instead, or in the conversation.
let wasInIt = false
$effect.pre(() => {
  wasInIt = givesWay.some(({ id }) =>
    document.getElementById(`slot-${id}`)?.contains(document.activeElement),
  )
})
$effect(() => {
  if (givesWay.length === 0 || !wasInIt) return
  wasInIt = false
  const next = untrack(() => {
    const sides = board.sides()
    const beside = sides?.beside.filter((slot) => !givesWay.includes(slot)) ?? []
    return frontOf(beside.map(({ id }) => id)) ?? sides?.talks?.id
  })
  document.getElementById(`slot-${next}`)?.focus({ preventScroll: true })
})

/** A conversation isn't read in less than this, if something can give way. */
const readable = 480
/** How much room the panels have. */
let room = $state(0)
/**
 * Whether the conversation would be too narrow with one more column after this one. Then what is
 * opened beside it shares the column of another panel, and the one whose cell it gets is said.
 */
function sharesWith(columns: Column[], from: number, added: Column, slotsIn: (cell: Cell) => Opened[]) {
  // Another one on the side is opened beside it, as anything else.
  const main = board.talking()
  const talks = columns.findIndex(({ cells }) => cells.flatMap(slotsIn).some((slot) => slot === main))
  if (talks < 0 || room === 0) return
  const all = columns.toSpliced(from + 1, 0, added)
  if (wideAt(all, all.indexOf(columns[talks] as Column), room, gap) >= readable) return
  const isOther = (slot: Opened) => slot !== main && slot.tool.name !== 'flab/conversations'
  // The nearest after the conversation, or else before it.
  return [...columns.slice(talks + 1), ...columns.slice(0, talks).reverse()]
    .flatMap(({ cells }) => cells.flatMap(leaves))
    .find((cell) => slotsIn(cell).some(isOther))
}

const grid = $derived.by(() => {
  const { layout, file } = workspace
  if (!layout || phone) return
  const sides = board.sides()
  if (sides) {
    const at = (id: string) => sides.ids.lists.includes(id)
    const lists = layout.columns.filter((column) => panelsIn([column]).some(({ id }) => at(id)))
    const areListsSeen = !sides.lists.some((slot) => givesWay.includes(slot))
    const { columns, column } = columnsOf(areListsSeen ? lists : [])
    const ids = sides.beside.filter((slot) => !givesWay.includes(slot)).map(({ id }) => id)
    if (sides.talks) columns.push(column(undefined, [{ height: 1, ids: [sides.talks.id] }]))
    // The queue is a list, and not something that one opened.
    const needs = ids.every((id) => id === edge?.id) ? 'queue' : 'beside'
    if (ids.length > 0) columns.push({ needs, cells: [{ height: 1, ids }] })
    return place(columns)
  }
  // One of Flab's own with its panels side by side needs no grid.
  const isRow = layout.columns.every(
    ({ panels }) => panels.length < 2 && panels.every((one) => 'id' in one),
  )
  // Nor if their order in the page isn't the one that one sees, or one has another in its place.
  const isAsWritten = board.ordered().every((slot, at) => slot === board.slots[at])
  const isOver = board.slots.some(({ over }) => over !== undefined)
  const isAsBefore = !file && !workspace.yours?.columns
  if (isAsBefore && isRow && !flows && isAsWritten && !isOver) return
  const { columns, column, inside } = columnsOf(layout.columns)
  const placed = new Set(columns.flatMap(({ cells }) => cells.flatMap(inside)).map(({ id }) => id))
  for (const slot of board.slots.filter(({ id }) => !placed.has(id))) {
    const host = columns.flatMap(({ cells }) => cells.flatMap(leaves)).find(
      ({ ids }) => ids.includes(slot.over ?? 0),
    )
    if (host) {
      host.ids.push(slot.id)
      continue
    }
    const cell: Cell = { height: 1, ids: [slot.id] }
    if (flows) {
      // One after the other, into the column with the fewest.
      const few = Math.min(...columns.map(({ cells }) => cells.length))
      const into = columns.find(({ cells }) => cells.length === few)
      if (into) into.cells.push(cell)
      else columns.push(column(undefined, [cell]))
      continue
    }
    // After the one that asked for it, if it did.
    const from = columns.findIndex((one) =>
      one.cells.flatMap(inside).some(({ id }) => id === slot.from),
    )
    const added = column(undefined, [cell])
    const shared = sharesWith(columns, from < 0 ? columns.length - 1 : from, added, inside)
    if (shared) shared.ids.push(slot.id)
    else columns.splice(from < 0 ? columns.length : from + 1, 0, added)
  }
  if (after && flows) {
    const cell: Cell = { height: 1, ids: [afterId] }
    const isAnchor = (one: Cell) => anchor !== undefined && 'ids' in one && one.ids.includes(anchor.id)
    const into = columns.find(({ cells }) => cells.some(isAnchor)) ?? columns[0]
    if (into) into.cells.splice(into.cells.findIndex(isAnchor) + 1, 0, cell)
    else columns.push(column(undefined, [cell]))
  }
  const height = (ids: number[]) =>
    (heights[frontOf(ids) as number] ?? 0) + (ids.length > 1 ? bar : 0)
  return flows ? stack(columns, height, gap) : place(columns)
})
const cells = $derived(new Map(grid?.cells.flatMap((cell) => cell.ids.map((id) => [id, cell]))))
// What one arranges or keeps is what one sees.
$effect(() => {
  for (const slot of board.slots) {
    const ids = slot.panel || slot.over !== undefined ? [] : (cells.get(slot.id)?.ids ?? [])
    slot.shares = ids.find((id) => id !== slot.id && board.slots.some((one) => one.id === id && one.panel))
  }
})
const tabbed = $derived(grid?.cells.filter(({ ids }) => ids.length > 1) ?? [])
/**
 * When `Tab` comes to a panel: in what you arranged, when you see it. Otherwise in the order of
 * a phone, which on a page that flows is the order of the page.
 */
const turnOf = (slot: Opened) => {
  const at = workspace.yours?.columns && !flows ? grid?.cells.findIndex(({ ids }) => ids.includes(slot.id)) : -1
  return at === undefined || at < 0 ? panels.indexOf(slot) : at
}
const slotsOf = (ids: number[]) => ids.flatMap((id) => board.slots.find((one) => one.id === id) ?? [])

const settingsFor = (slot: Opened) =>
  valuesOf(
    settingsOf(
      slot.tool.settings,
      slot.panel?.settings,
      workspace.settings?.[slot.panel?.id ?? ''],
    ).rows,
  )
const wiredOf = (slot: Opened): Wired => ({
  inputs: Object.fromEntries(
    Object.entries(slot.inputs).map(([name, source]) => [name, board.resolve(source)]),
  ),
  selections: board.selected(slot),
  settings: settingsFor(slot),
  onSelect: (name, ref) => board.select(slot, name, ref),
  onSelectByUser: (name) => showFollower(slot, name),
})

// What just changed is marked for a moment, also for those who want no movement. On a phone it comes to
// the front, unless somebody looks at another one: then the button of it says so.
let marked = $state.raw<readonly string[]>([])
let unread = $state.raw<readonly string[]>([])
$effect(() => {
  const touched = draft?.touched ?? []
  if (touched.length === 0) return
  marked = touched
  untrack(() => {
    const last = panels.findLast((slot) => touched.includes(idOf(slot) ?? ''))
    if (phone && last && !row?.checkVisibility({ visibilityProperty: true })) front = last.id
    unread = [...unread, ...touched]
  })
  const timer = setTimeout(() => (marked = []), 2_500)
  return () => clearTimeout(timer)
})
// The one that somebody looks at stays when another one comes before it.
$effect(() => {
  if (draft && phone && shown) front = shown.id
})
$effect(() => {
  const id = shown && idOf(shown)
  if (id && unread.includes(id)) unread = unread.filter((one) => one !== id)
})

/** What a tab says about a panel that isn't seen. */
const markOf = (slot: Opened) => {
  const drafted = draft?.markOf(slot)
  if (drafted) return `is ${drafted}`
  if (!slot.missing && waits(slot, board.wiring)) return 'asks'
  const isWrong = slot.missing || slot.gone || slot.mistakes?.length || slot.tool.problems?.length
  return isWrong ? 'has a mistake' : undefined
}

const needOf = (slots: Opened[]): Column['needs'] => {
  const needs = slots.map((slot) => (slot.tool.talks ? 'talks' : widthOf(slot) || 'normal'))
  return (
    (['talks', 'wide', 'normal'] as const).find((need) => needs.includes(need)) ?? 'narrow'
  )
}

/** While arranging: goes to this panel and says so, or else does nothing. */
export async function showArranged(id: number, wasOpen: boolean) {
  if (!isArranging) return false
  // One that is new gets its id when it is taken into the layout.
  await tick()
  const slot = board.slots.find((one) => one.id === id)
  if (!slot) return false
  if (wasOpen && arranger) arranger.said = `${quoted(titleOf(slot))} is open already.`
  await arranging?.focus(idOf(slot))
  return true
}

export function show(id: number) {
  front = id
  raised = [...raised.filter((one) => one !== id), id]
}

/** The file that the person wants to see in a panel, for each of them, or else all of the change. */
let leads = $state.raw<Record<number, { path: string | undefined }>>({})
export function lead(id: number, path?: string) {
  leads = { ...leads, [id]: { path } }
}

/** The button where nothing is open. */
let nothing = $state<HTMLButtonElement>()

/** The list in Work that a panel follows, or followed before what it shows was pinned. */
const listOf = (lists: Opened[], { inputs }: Opened) =>
  lists.find(({ id }) =>
    Object.values(inputs).some((source) => {
      const follows = 'pin' in source ? source.before : source
      return follows && 'follow' in follows && follows.follow.startsWith(`${id}/`)
    }),
  )

/**
 * Brings the button that a key went to into sight with its whole ring. The browser leaves one where it
 * is that is seen in part. Nothing moves under a press.
 */
function wholeInRow({ target }: FocusEvent) {
  if (target instanceof HTMLElement && target.matches(':focus-visible'))
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}

/** The list again, for those who read in the conversation that somebody else waits. */
async function bringBack(id: number) {
  show(id)
  await tick()
  document.getElementById(`slot-${id}`)?.focus({ preventScroll: true })
}

/** The conversation that a page is beside, if it has begun. */
function besides(): string | undefined {
  const talking = board.talking()
  const talk = talking && board.talk(talking)
  return talk?.id
}

/** The page of a server on this computer is beside a conversation, and what one writes on it goes there. */
function commentsOnPage(): Comments | undefined {
  const talking = board.talking()
  const talk = talking && board.talk(talking)
  if (!talk) return
  return {
    waiting: services.talk.drafts.commentsOf(talk.id, pointing),
    add: (mark, page) => services.talk.commentOnPage(talk, mark, page),
  }
}

/**
 * A panel that was opened from another one gives the person back to that one. Otherwise the
 * keyboard goes to one that is seen, and never gets lost: to what is in front in its place, then to
 * the list that it was chosen from, then to the conversation.
 */
async function close(slot: Opened) {
  const { id, from, over } = slot
  const sides = board.sides()
  // In Work, what was opened over another panel leaves all as it was before. The person may never
  // have opened that other one.
  const isAsBefore = sides !== undefined && over !== undefined
  const back = isAsBefore ? undefined : board.slots.find((one) => one.id === from)
  const at = board.slots.findIndex((one) => one.id === id)
  const place = (cells.get(id)?.ids ?? []).filter((one) => one !== id)
  const origin = sides && listOf(sides.lists, slot)
  const isList = sides?.lists.includes(slot)
  raised = raised.filter((one) => one !== id)
  board.close(id)
  draft?.onChanged()
  if (back) show(back.id)
  else if (isAsBefore) front = raised.at(-1)
  await tick()
  const beside = board.slots[Math.min(at, board.slots.length - 1)]?.id
  const talks = sides?.talks?.id
  const next = [
    back?.id,
    frontOf(place),
    ...(sides && !isList ? [origin?.id, talks, beside] : [beside, talks]),
    ...board.slots.map((one) => one.id),
  ].find((one) => one !== undefined && document.getElementById(`slot-${one}`)?.checkVisibility())
  if (next === undefined) return nothing?.focus()
  const panel = document.getElementById(`slot-${next}`)
  panel?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const tool = back || isAsBefore ? frameIn(panel) : undefined
  if (tool) bringTo(tool)
  else panel?.focus({ preventScroll: true })
}

/**
 * One that selects something and follows no other tool is like a list, unless it says that it needs
 * room. A drawing that follows a list and selects a part of what it shows isn't one.
 */
const widthOf = ({ tool: { wide, selects }, inputs }: Opened) => {
  if (wide) return 'wide'
  const follows = Object.values(inputs).some(
    (source) => 'follow' in source || ('before' in source && 'follow' in (source.before ?? {})),
  )
  return Object.keys(selects).length > 0 && !follows && 'narrow'
}

/** On a phone, selecting something opens the panel that shows it. */
function showFollower(slot: Opened, name: string) {
  const follower = board.followerOf(slot, name)
  if (follower) show(follower.id)
}

// In a workspace that an agent changes, the panels glide to their new places, so that the eye can
// follow. Somebody who arranges by hand looks there already.
let row = $state<HTMLElement>()
const boxes = () =>
  new Map(
    [...(row?.querySelectorAll<HTMLElement>(':scope > .slot') ?? [])].map((slot) => [
      slot,
      slot.getBoundingClientRect(),
    ]),
  )
let before = new Map<HTMLElement, DOMRect>()
$effect.pre(() => {
  void grid
  if (draft && !isArranging) before = untrack(boxes)
})
$effect(() => {
  void grid
  if (!draft || untrack(() => isArranging) || before.size === 0) return
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
  for (const [slot, now] of untrack(boxes)) {
    const old = before.get(slot)
    if (!old) slot.animate([{ opacity: 0 }, { opacity: 1 }], 300)
    else if (old.width > 0 && now.width > 0 && (old.left !== now.left || old.top !== now.top)) {
      const from = `translate(${old.left - now.left}px, ${old.top - now.top}px)`
      const easing = 'cubic-bezier(0.2, 0.8, 0.2, 1)'
      slot.animate([{ transform: from }, { transform: 'none' }], { duration: 450, easing })
    }
  }
})
</script>

{#snippet afterPanel()}
  <div
    class={['after', isAfterUnseen && 'unseen']}
    inert={isAfterUnseen}
    style:grid-area={cells.get(afterId)?.area}
    style:reading-order={grid ? (anchor ? 2 * turnOf(anchor) + 2 : 0) : undefined}
    style:order={phone ? (anchor ? panels.indexOf(anchor) : -1) : undefined}
    {@attach measured(afterId)}
  >
    {@render after?.content()}
  </div>
{/snippet}

{#snippet yoursButton()}
  {#if isYours}
    <div class="yours" bind:this={yours}>
      <YoursButton {workspace} {onSave} {onBack} {onDifference} onPutBack={onPutBackYours} />
    </div>
  {/if}
{/snippet}

{#if ownHeading}
  <div class="own" bind:this={heading}>
    {@render ownHeading(canArrange && !isArranging ? arrange : undefined)}
  </div>
{:else if joined}
  <header class="read" bind:this={heading}>
    <h1>{workspace.title}</h1>
    {#if note ?? workspace.note}<p>{note ?? workspace.note}</p>{/if}
  </header>
{:else}
<header class={[isTalking && 'talking', phone && 'on-phone']} bind:this={heading}>
  {#if crumb}
    <div class="beside">
      <h1 class="page-title"><a href="#{workspace.id}">{workspace.title}</a></h1>
      <p class="quiet">{crumb}</p>
    </div>
  {:else}
    <div class="named">
      <h1 class="page-title">{workspace.title}</h1>
      {#if about}<p class="quiet">{about}</p>{/if}
    </div>
  {/if}
  {#if phone && !talksAmongOthers}
    <button aria-label="New work item" onclick={onNewWork}>
      <Icon path="M12 5v14M5 12h14" />
    </button>
  {/if}
  {#if phone}
    <button aria-label={elsewhere.commands} onclick={onCommands}>
      <Icon path="M11 5a6 6 0 100 12 6 6 0 000-12M15.500 15.500L20 20" />
      <Elsewhere />
    </button>
  {/if}
  <!-- They stand after the title, so one that came late would push those after it. They are seen
       once it's known which of them there are. -->
  <div class={['actions', !isHeadingRead && !isLate && 'unseen']}>
    {@render controls?.()}
    {#if shareAt && !isArranging}
      <a class="share" href={shareAt} aria-label="Share {workspace.title}">Share</a>
    {/if}
    {#if canArrange && !isArranging && !hasTabs}
      <button class="arrange" bind:this={arrangeButton} onclick={arrange}>Arrange</button>
    {/if}
    {#if !hasTabs}{@render yoursButton()}{/if}
  </div>
  <!-- Last, because it comes while a person is here. -->
  {#if board.changed}
    <ForNow {onKeep} {onPutBack} />
  {/if}
</header>
{/if}

{#if workspace.gone || problems.length > 0}
  <div class="mistakes" role="status">
    {#if workspace.gone}
      <p><code>workspaces/{workspace.id}.yaml</code> is gone. You see it as it was.</p>
    {:else}
      {#if workspace.file && board.slots.some(({ panel }) => panel)}
        <p>You see what worked the last time, apart from this.</p>
      {/if}
      <ProblemList {problems} />
    {/if}
  </div>
{/if}

{#if isMaking && onMake}
  <div class="said" role="status">
    <p>You were making a panel for here, and it isn’t saved yet.</p>
    <button onclick={() => onMake(undefined)}>Go on with it</button>
  </div>
{/if}

{#if !isArranging && !draft}
  <YoursLine
    {workspace}
    {isPutAway}
    {onSave}
    {onUndo}
    onPutBack={onPutBackYours}
  />
{/if}

{#if arranger}
  <Arrange
    bind:this={arranging}
    {arranger}
    {here}
    {tools}
    {adds}
    {phone}
    root={view}
    {show}
    {onMake}
    onDone={async () => {
      await tick()
      focusArrange()
    }}
  />
{/if}

{#if workspace.offered && !workspace.offered.off}
  <div class="said" role="status">
    <p>
      Your Flab repository has <code>workspaces/{workspace.id}.yaml</code>. You see Flab’s own.
    </p>
    <button onclick={() => onUse(true)}>Use the file</button>
  </div>
{:else if workspace.file && isFlabs(workspace.id)}
  <div class="said" role="status">
    <p>This is <code>workspaces/{workspace.id}.yaml</code> of your Flab repository.</p>
    <button onclick={() => onUse(false)}>Show Flab’s own</button>
  </div>
{/if}

{#if workspace.file?.off || workspace.offered?.off}
  <div class="mistakes" role="status">
    <p>This workspace is off on this computer.</p>
    <button onclick={() => openRecovery({ do: 'extension', kind: 'workspace', name: workspace.id })}>
      Turn it on
    </button>
  </div>
{/if}

{const isAboveUnseen = $derived(flows && !isRead && !isLate)}
<div class={['above', isAboveUnseen && 'unseen']} inert={isAboveUnseen}>{@render above?.()}</div>

{#if instead}
  {@render instead()}
{:else}
  {#if hasTabs && !isArranging}
    <fieldset aria-label="Panels" onfocusin={wholeInRow}>
      {#each inTabs as slot (slot.id)}
        <button
          aria-pressed={slot.id === shown?.id}
          onclick={() => show(slot.id)}
          {@attach (tab) => {
            if (slot.id === shown?.id) tab.scrollIntoView({ block: 'nearest', inline: 'nearest' })
          }}
        >
          {titleOf(slot)}{#if unread.includes(idOf(slot) ?? '')}<span class="news"></span><span class="words"> has something new</span>{/if}
        </button>
      {/each}
      <!-- At the end of this row, where it takes no height from the panel. -->
      {#if canArrange}
        <button class="arrange" bind:this={arrangeButton} onclick={arrange}>Arrange</button>
      {/if}
      {@render yoursButton()}
    </fieldset>
  {/if}
  <div
    class={['slots', joined && 'joined', flows && 'flows', grid && (flows ? 'stacked' : 'placed')]}
    style:display={isArranging && phone && panels.length > 0 ? 'none' : undefined}
    style:grid-template-columns={grid?.columns}
    style:grid-template-rows={grid?.rows}
    bind:this={row}
    bind:clientWidth={room}
    {@attach (slots) => {
      gap = Number.parseFloat(getComputedStyle(slots).columnGap) || 0
    }}
  >
    {#if after && flows && !anchor}{@render afterPanel()}{/if}
    {#each board.slots as slot (slot.id)}
      <!-- It keeps its place in the page, and CSS says where one sees it and when `Tab` comes. -->
      {const cell = $derived(cells.get(slot.id))}
      <div
        class={[
          'slot',
          !flows && (slot.tool.talks ? 'talks' : widthOf(slot)),
          (cell?.ids.length ?? 0) > 1 && 'tabbed',
          isArranging && 'arranged',
          marked.includes(idOf(slot) ?? '') && 'marked',
          isUnseen(slot.id) && 'unseen',
        ]}
        data-panel={isArranging ? idOf(slot) : undefined}
        inert={isUnseen(slot.id)}
        style:grid-area={cell?.area}
        style:reading-order={grid ? 2 * turnOf(slot) + 1 : undefined}
        style:order={phone && flows ? panels.indexOf(slot) : undefined}
        hidden={(phone && !flows && slot !== shown) || (cell && frontOf(cell.ids) !== slot.id) || givesWay.includes(slot)}
        {@attach measured(slot.id)}
      >
        <!-- Always there, so that a tool stays where it is in the page. -->
        <div class="inside" inert={isArranging}>
        {#if draft?.isMade(slot)}
          <!-- Anew for another tool, and not for a newer version of it. -->
          {#key slot.panel?.tool}{@render draft.panel(slot, wiredOf(slot))}{/key}
        {:else if slot.web !== undefined}
          {#key slot.load}
            <LocalPage
              id={slot.id}
              address={slot.web}
              api={services.api}
              conversation={besides()}
              comments={commentsOnPage()}
              mark={slot.mark}
              onMarked={() => (slot.mark = undefined)}
              {flows}
              onSettled={() => settle(slot.id)}
              onGreedy={() => (slot.returns = false)}
              onClose={() => close(slot)}
            />
          {/key}
        {:else if slot.missing || waits(slot, board.wiring)}
          <Held
            {slot}
            inputs={board.givenTo(slot)}
            onOpen={async () => {
              if (slot.panel) await onOpenIt(slot.panel.key)
              else slot.yes = board.wiring
            }}
            onClose={() => close(slot)}
          />
        {:else}
        {#key slot.load}
          <Slot
            id={slot.id}
            tool={slot.panel?.title ? { ...slot.tool, title: titleOf(slot) } : slot.tool}
            mistakes={slot.mistakes}
            gone={slot.gone}
            {services}
            {theme}
            {flows}
            onSettled={() => settle(slot.id)}
            selections={board.selected(slot)}
            settings={settingsFor(slot)}
            tag={{ new: 'New', changed: 'Changed', none: undefined }[draft?.markOf(slot) ?? 'none']}
            inputs={Object.entries(slot.inputs).map(([name, source]) => ({
              name,
              isQuiet: board.isQuiet(slot, name),
              ref: board.resolve(source),
              isPinned: 'pin' in source,
              canFollow:
                'follow' in source ||
                ('pin' in source &&
                  board.findSelection(slot.tool.inputs[name], slot) !== undefined),
            }))}
            onSelect={(name, ref) => board.select(slot, name, ref)}
            onChoose={(input, ref) => {
              const isDone = board.chooseFor(slot, input, ref)
              if (isDone) onTalked?.(slot.tool.from === 'flab' ? 'chosen' : 'in a tool')
              return isDone
            }}
            onSelectByUser={(name) => {
              showFollower(slot, name)
              onTalked?.(slot.tool.from === 'flab' ? 'chosen' : 'in a tool')
            }}
            onTogglePin={(name) => board.togglePin(slot, name)}
            newAsked={board.fresh[slot.id]}
            onTalk={(ref, isBegun) => {
              board.setTalk(slot, ref)
              onTalked?.(isBegun ? 'begun' : 'chosen')
            }}
            onChange={() => void services.onChange(slot.id)}
            onAside={() => services.onAside(slot.id)}
            lead={leads[slot.id]}
            picked={slot.tool.talks ? board.picked() : []}
            onList={isTalking && slot === shown && list ? () => show(list.id) : undefined}
            hasList={!phone && [list, edge].some((slot) => slot && !givesWay.includes(slot))}
            queue={slot === talker ? queue : undefined}
            stands={joined && slot === edge ? about : undefined}
            onQueue={slot === edge ? (one) => (queue = one) : undefined}
            onOthers={list && givesWay.includes(list) ? () => void bringBack(list.id) : undefined}
            isBare={(joined && slot === headed && slot !== talker) ||
              (isFlabs(workspace.id) &&
                !workspace.file &&
                (slot === list ? talksAmongOthers : slot === edge && talker !== undefined))}
            onMenu={() => onMenu(slot, acts)}
            {acts}
            head={joined && slot === headed ? controls : undefined}
            onReload={() => slot.load++}
            onClose={() => close(slot)}
          />
        {/key}
        {/if}
        </div>
        {#if isArranging && !phone && arranger}
          <Cover
            {board}
            {slot}
            settling={arranger.settling}
            onKey={(event) => void arranging?.key(event, slot)}
            onPlace={() => arranging?.place(slot)}
            onRemove={() => arranging?.remove(idOf(slot) ?? '')}
            onDrag={(event) => overlay?.drag(event, idOf(slot) ?? '')}
          />
        {/if}
      </div>
      {#if after && flows && slot === anchor}{@render afterPanel()}{/if}
    {:else}
      <div class="none">
        {#if canArrange && workspace.file && workspace.layout?.columns.length === 0}
          <p class="quiet">Nothing is here yet. Add a panel: one of your tools, or a new one.</p>
          <button type="button" bind:this={nothing} onclick={addFirst}>Add a panel</button>
        {:else}
          <p class="quiet">Nothing is open. The tools that you open are here.</p>
          <button type="button" bind:this={nothing} onclick={onCommands}>Open a tool</button>
        {/if}
      </div>
    {/each}
    <!-- Not before the panels in the page, so that none of them moves when tabs come. -->
    {#each tabbed as cell (cell.ids[0])}
      <fieldset
        class={['tabs', isUnseen(frontOf(cell.ids) as number) && 'unseen']}
        inert={isUnseen(frontOf(cell.ids) as number)}
        aria-label="Panels here"
        style:grid-area={cell.area}
        style:reading-order={flows
          ? undefined
          : 2 * Math.min(...slotsOf(cell.ids).map(turnOf))}
      >
        {#each slotsOf(cell.ids) as slot (slot.id)}
          {const mark = $derived(markOf(slot))}
          <button aria-pressed={frontOf(cell.ids) === slot.id} onclick={() => show(slot.id)}>
            {titleOf(slot)}{#if mark}<span class="mark" title={mark}>!<span class="words"
                > {mark}</span
              ></span>{/if}
          </button>
        {/each}
      </fieldset>
    {/each}
    {#if isArranging && !phone && arranger}
      <Overlay
        bind:this={overlay}
        {arranger}
        {here}
        sizesAt={(edge, columns) => arranging?.sizesAt(edge, columns) ?? []}
      />
    {/if}
  </div>
{/if}

{@render below?.()}

<style>
  .above {
    display: contents;
  }

  /* It keeps its place, and is inert. Not `visibility`, which stops a frame from being drawn, and so
     from measuring itself. */
  .unseen:not(.above),
  .above.unseen > :global(*) {
    opacity: 0;
  }

  .none {
    display: grid;
    gap: 8px;
    justify-items: center;
  }

  header {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px min(12px, var(--flab-space-gap));
  }

  .named {
    flex: 1 1 140px;
  }

  /* What Flab says after a press lies over these words, and has two lines on a phone. See
     `said-place.ts`. */
  @media (width < 760px) {
    .named:has(p) {
      padding-bottom: 12px;
    }
  }

  /* The conversation has the whole screen. */
  header.talking {
    display: none;
  }

  .beside {
    display: flex;
    flex: 1 1 160px;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0 14px;
    min-height: 36px;
  }

  /* One line for both, so that what is below has the room. */
  .beside h1 {
    align-self: center;
    margin: 0;
    font-size: 24px;
    letter-spacing: -0.015em;
  }

  .beside a {
    color: inherit;
    text-decoration: none;
  }

  .actions,
  .own {
    display: contents;
  }

  /* In a draft: what just changed. */
  .slot > .inside > :global(section) {
    transition: box-shadow 0.4s;
  }

  .slot.marked > .inside > :global(section) {
    box-shadow: 0 0 0 3px var(--flab-selected-fill);
  }

  .actions.unseen > :global(*) {
    visibility: hidden;
  }

  /* A phone has two buttons after the title. What comes after them comes and grows as Flab answers,
     so it has a row of its own, and can't push them. */
  header.on-phone .actions:has(> :global(*)) {
    display: flex;
    flex-basis: 100%;
    flex-wrap: wrap;
    align-items: center;
    gap: inherit;
  }

  header p {
    margin-top: 5px;
  }

  header .beside p {
    flex: 0 1 auto;
    align-self: center;
    margin: 0;
  }

  header > button,
  header .arrange {
    display: grid;
    flex: none;
    place-items: center;
    align-self: start;
    width: 44px;
    padding: 0;
  }

  fieldset {
    display: flex;
    flex: none;
    gap: 6px;
    min-width: 0;
    /* Room for the outline of the button that has the keyboard, which this would cut off. */
    margin: -5px;
    padding: 5px;
    overflow-x: auto;
    border: 0;
  }

  /* Also for the last one, which another component draws. On the row, `scroll-padding` does nothing. */
  fieldset :global(button) {
    scroll-margin: 5px;
  }

  fieldset button {
    flex: 1 0 auto;
    max-width: 200px;
    /* Less than a button has, so that the three of Work are all in sight at 390 px. */
    padding: 0 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .slots > .tabs {
    align-self: start;
  }

  /* Below the tabs of its place. */
  .slot.tabbed {
    margin-top: 50px;
  }

  .mark {
    margin-left: 6px;
    color: var(--flab-attention-text);
    background: var(--flab-attention-fill);
    border-radius: 999px;
    padding: 0 6px;
  }

  .news {
    display: inline-block;
    width: 8px;
    height: 8px;
    margin-left: 7px;
    border-radius: 50%;
    background: var(--flab-accent-fill);
  }

  .words {
    position: absolute;
    overflow: hidden;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    white-space: nowrap;
  }

  fieldset button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .slots {
    /* What is hidden from the eye in a panel is placed here, and so is cut off with the panel that
       holds it. Placed on the page, it makes the page wider than the window. */
    position: relative;
    display: flex;
    flex: 1;
    gap: var(--flab-space-gap);
    min-width: 0;
    min-height: 0;
  }

  /* Panels that don't fit scroll by themselves, and the heading stays where it is. */
  .slots:not(.flows) {
    overflow-x: auto;
    /* Room for the outline of the panel that has the keyboard. */
    margin: -4px;
    padding: 4px;
  }

  /* One page: nothing around it, and a line where two panels meet. */
  .slots.joined {
    gap: 1px;
    margin: 0;
    padding: 0;
    background: var(--flab-panel);
  }

  /* What is said above them has its place in the page, which has none around it. */
  :is(:global(.said), .mistakes):has(~ .slots.joined) {
    padding: 8px var(--flab-space-panel);
    border-bottom: 1px solid var(--flab-line);
    border-radius: 0;
  }

  .joined > .slot {
    --flab-shape-panel: 0px;
    --flab-shape-border: 0px;
    --flab-shape-shadow: 0 0 0 1px var(--flab-line);
  }

  .joined > .slot.tabbed {
    margin-top: 49px;
  }

  .slots.joined > .tabs {
    z-index: 1;
    align-items: center;
    height: 48px;
    margin: 0;
    padding: 0 10px;
    background: var(--flab-panel);
    box-shadow: 0 0 0 1px var(--flab-line);
  }

  .joined > .tabs button {
    flex: 0 1 auto;
    min-height: 32px;
  }

  /* The panel with the keyboard has its ring inside, because its neighbour begins there. */
  .joined > .slot > .inside > :global(section:focus-visible) {
    outline-offset: -3px;
  }

  header.read {
    position: absolute;
    overflow: hidden;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
  }

  .slots > .none {
    margin: auto;
  }

  .slot {
    display: grid;
    flex: 1 0 min(420px, 100%);
    /* Never higher than the page: what is in it scrolls. */
    grid-template-rows: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  .slot.narrow {
    flex: 0 0 300px;
  }

  /* Three columns of a board, and more if there is room. */
  .slot.wide {
    flex: 2 0 min(700px, 100%);
  }

  /* A conversation gets most of the room, and what is next to it needs less. */
  .slot.talks {
    flex: 3 0 min(380px, 100%);
  }

  .slots:has(> .talks) > .slot:not(.narrow, .wide, .talks) {
    flex-basis: 340px;
  }

  /* The three of Factories next to each other on a small laptop: they give way before they scroll. */
  .slots:not(.flows, .placed, :has(> .talks)) > .slot:not(.narrow, .wide) {
    flex-shrink: 1;
    min-width: min(320px, 100%);
  }

  /* The three of Work next to each other on a small laptop. */
  @media (760px <= width < 1400px) {
    .slots:has(> .talks) > .slot.narrow {
      flex-basis: 240px;
    }

    .slots:has(> .talks) > .slot:not(.narrow, .wide, .talks) {
      flex-basis: 320px;
    }
  }

  .slots.flows {
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
    padding-bottom: var(--flab-space-gap);
  }

  .after {
    min-width: 0;
  }

  /* As wide as the panels above and below it. */
  .after > :global(section) {
    max-width: none;
  }

  /* Nothing, so also no gap. */
  .after:not(:has(*)) {
    display: none;
  }

  .slots.placed {
    display: grid;
    overflow: auto;
    reading-flow: source-order;
  }

  /* Each column fills up on its own: a row is one pixel, and a panel spans as many as it is high. */
  .slots.flows.stacked {
    grid-auto-rows: 1px;
    align-items: start;
    row-gap: 0;
    reading-flow: source-order;
  }

  .inside {
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* Its bar over it has room also where it is low. */
  .slot.arranged {
    position: relative;
    min-height: 120px;
  }

  /* A word, and not one of the round buttons of a phone. */
  header .share {
    display: inline-flex;
    flex: none;
    align-items: center;
    align-self: start;
    min-height: 44px;
    padding: 0 19px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-quiet);
    color: var(--flab-text);
    font-weight: 600;
    text-decoration: none;
  }

  /* For now and then, so it doesn't look like what a page is for. */
  header .arrange {
    width: auto;
    padding: 0 12px;
    background: none;
    color: var(--flab-text-quiet);
    font-weight: 500;
  }

  /* In words that are cut off before the row of a phone gets longer than the screen. */
  .yours {
    position: relative;
    flex: none;
    align-self: start;
    max-width: 100%;
  }

  header .arrange:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  /* With room, the buttons follow the title, and what the workspace says is below both. Without,
     they are in the corner, where the edge is near. */
  @media (width >= 760px) {
    .named {
      display: contents;
    }

    h1 {
      min-width: 0;
      margin-right: 2px;
    }

    header p {
      order: 1;
      flex: 0 0 100%;
      margin-top: -7px;
    }

    header .share,
    header .arrange,
    header .yours {
      align-self: center;
    }
  }

  @media (width >= 760px) and (pointer: fine) {
    header :global(button),
    header .share {
      min-height: 36px;
    }

    .actions > :global(button) {
      padding: 0 14px;
    }
  }

  .slot[hidden] {
    display: none;
  }

  .said {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  .mistakes {
    flex: 0 1 auto;
    max-height: 30%;
    padding: 8px var(--flab-space-panel);
    overflow: auto;
    border-radius: var(--flab-shape-panel);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  @media (width < 1000px) {
    .slot {
      flex-basis: 340px;
    }

    .slot.narrow {
      flex-basis: 240px;
    }
  }

  @media (width < 760px) {
    .beside a {
      display: inline-flex;
      align-items: center;
      min-height: 44px;
    }

    .slot,
    .slot.narrow,
    .slot.wide,
    .slot.talks,
    .slots:has(> .talks) > .slot:not(.narrow, .wide, .talks) {
      flex: 1 1 100%;
    }

    .slots.flows {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
