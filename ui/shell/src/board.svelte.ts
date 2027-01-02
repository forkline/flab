import type { Ref } from '@forkline/flab-tool'
import type { Manifest } from '@forkline/flab-tool/protocol'
import { SvelteSet } from 'svelte/reactivity'
import type {
  FileColumn,
  FilePanel,
  FilePlace,
  FileSource,
  FileWorkspace,
  LocalTool,
} from './api.ts'
import { panelsIn } from './layout.ts'
import type { OnPage } from './point/spot.ts'
import { isSameRef } from './shared.ts'
import { nameIn } from './tools.ts'
import { quoted, visibly } from './visibly.ts'

/**
 * An input follows another slot's selection or what the workspace is about, or it is pinned to one
 * thing. `before` is what it followed until then.
 */
export type Source = { follow: string } | { about: 'product' | 'repository' } | Pinned
type Pinned = { pin: Ref | null; before?: Source; left?: Left }

/**
 * What it followed was closed, and nobody pinned it: the selection, its tool, and the newest panel
 * then. It follows that tool again once somebody opens it.
 */
interface Left {
  tool: string
  name: string
  newest: number
}

/** Something that an input can follow. */
export interface Choice {
  source: Source
  /** Such as the title of the tool that selects it. */
  from: string
  /** Its own selection, or one that depends on it. Then both would wait for each other. */
  isCircle: boolean
}

/** One that comes with Flab has no version, and is always there. */
export type Tool = Manifest & Partial<LocalTool>

export interface Opened {
  id: number
  tool: Tool
  /** Its folder was there when it was opened, and isn't any more. */
  gone: boolean
  /** Goes up on every reload, which gives the tool a new frame. */
  load: number
  inputs: Record<string, Source>
  /** Flab's own tool that belongs here. A copy that the person made can take its place. */
  original?: Tool
  /** The panel that asked for this one. Closing this one leads back to it. */
  from?: number
  /** The folded line opened it, and the person hasn't set it since. Only such a map is moved. */
  moves?: boolean
  /** The place in the workspace's file that this is. What the person opened has none. */
  panel?: FilePanel
  /** Its file names a tool that isn't there, or none. */
  missing?: boolean
  /** What keeps an input of its file from showing something. */
  mistakes?: string[]
  /** What the inputs were made from. While it's the same, what the person changed stays. */
  wiring?: string
  /** The wiring of the file when the person opened it, or said yes again. */
  yes?: string | undefined
  /** The one whose place it is shown in, with a tab for each. */
  over?: number | undefined
  /** The one whose column it shares as long as the conversation would be too narrow beside both. */
  shares?: number | undefined
  /** What the inputs that the person set showed before. */
  was?: Record<string, string> | undefined
  /** The id that it has in what is being kept. */
  keptAs?: string | undefined
  /**
   * The address of a server on this computer whose page is here, and no tool. It is never in a layout.
   */
  web?: string | undefined
  /** Whether that page comes back when Flab's page is loaded again. `soon`: once it did no harm. */
  returns?: boolean | 'soon'
  /** The place in it that somebody wants to see again. */
  mark?: OnPage | undefined
}

/** What stands where in Flab's own Work. */
export interface Sides {
  lists: Opened[]
  talks: Opened | undefined
  beside: Opened[]
  /** What is in the place of each list that the file has, by the id of its panel there. */
  places: ReadonlyMap<string, Opened>
  /** The panels that the file has at both sides, also those that stay out while they are empty. */
  ids: { lists: string[]; beside: string[] }
}

/** A panel that the person opened, as it is written down. */
interface OpenedForNow {
  key: string
  tool: string
  inputs: Record<string, FileSource>
  moves?: boolean | undefined
  from?: string | undefined
  over?: string | undefined
  yes?: string | undefined
}

/** What the person changed without arranging, which stays in the tab and isn't a layout. */
export interface ForNow {
  /** That of the layout, whose closed panels come back when it says something else. */
  revision: string
  closed: string[]
  opened: OpenedForNow[]
  inputs: { panel: string; name: string; source: FileSource }[]
  /** What is open beside the conversations that aren't shown now. */
  beside?: { talk: Ref; opened: OpenedForNow[] }[]
}

/** What was open beside a conversation when the person went to another one. */
interface Beside {
  talk: Ref
  /** The panel that it was talked in. */
  by: number
  slots: Opened[]
}

/**
 * A tool that runs commands doesn't start by itself in a workspace from a file, which someone else
 * may have written. And what the person opened there waits again when the file changes what is
 * connected to what, before it gets another value.
 */
export const waits = ({ tool, panel, yes }: Opened, wiring: string | undefined) => {
  if (Object.keys(tool.commands ?? {}).length === 0) return false
  return panel ? !panel.opened : yes !== wiring
}

/** What the panel is called: what its file says, or what its tool does. */
export const titleOf = ({ tool, panel }: Opened) =>
  panel?.title ? visibly(panel.title) : tool.title

/** In the place of a tool that isn't there. */
const nothing = (name: string, title: string): Tool => ({
  name,
  title,
  from: 'repository',
  wide: false,
  talks: null,
  inputs: {},
  selects: {},
  reads: [],
  writes: [],
  requests: [],
  events: [],
  listens: [],
  commands: {},
})

/** The tools that show one chosen thing, and have nothing to show before. */
const ofOne = ['flab/work-item']

/** For how many conversations a board knows what was open beside them. */
const mostBeside = 50

const placeOf = ({ connection, id }: Ref) => `${connection} ${id}`

/** The panel in whose place this one is, with a tab for each. */
const hostOf = ({ over, shares }: Opened) => over ?? shares

/** After the id of a slot: the conversation that a person talks in there. */
const talked = '/@talk'

/** For all boards together: what is in one stays in the page while another one is in front. */
let lastId = 0

/**
 * A map of agents follows a work item only when somebody asks for that. Otherwise a selection in a
 * list would take it away from the conversation that it is opened for.
 */
/** What an input of this kind shows by itself: what the workspace is about. */
const chosenAtTheTop = (kind: string): Source | undefined =>
  kind === 'flab/product'
    ? { about: 'product' }
    : kind === 'flab/repository'
      ? { about: 'repository' }
      : undefined

const onlyWhenAsked = ({ inputs }: Tool, kind: string) =>
  kind === 'flab/work' && Object.values(inputs).includes('flab/connection')

/** The tools open in one workspace, and what each one shows. */
export class Board {
  slots = $state<Opened[]>([])
  #selections = $state.raw<Record<string, Ref | null>>({})
  /** The panels of the file that the person closed, until the file says something else. */
  #closed = new SvelteSet<string>()
  /** The columns of the layout as it was applied, and whether it flows. */
  #layout: FileColumn[] = []
  #flows = false
  #revision?: string
  /** The tools of the file's panels without code. They aren't in any list of tools. */
  #own: LocalTool[] = []
  /** The ids of the file's panels, in the order that a phone and `Tab` go. */
  #order: string[] = []
  /** The panels of the file, and the tools that its panels are made of. */
  #panels = $state.raw<FilePanel[]>([])
  #column: FilePanel[][] = []
  #tools: readonly Tool[] = []
  /** Flab's own file. Its panels are as free as those that a person opens. */
  #isFlab = false
  /** One of Flab's own, also as you arranged it. */
  #isQuiet = false
  /** The panels that stay out while empty, and have something to show now. */
  #filled = new Set<string>()
  /** What comes back with each conversation, by its place. The last one that was left is last. */
  #beside = $state.raw<ReadonlyMap<string, Beside>>(new Map())
  /** That of the file's panels. Missing for a board that no file makes. */
  wiring = $state.raw<string>()
  /** What the workspace is about, such as a product. `null` is all of them. */
  about = $state.raw<Ref | null>(null)
  /** The ids that have settings of yours. No other panel gets one, so it never gets those. */
  setIds: readonly string[] = []
  /** The repository that it is about. `null` is all of them. */
  repository = $state.raw<Ref | null>(null)

  constructor(tools: Tool[]) {
    for (const tool of tools) {
      this.open(tool)
      const slot = this.slots.at(-1)
      if (slot) slot.original = tool
    }
  }

  resolve(source: Source): Ref | null {
    if ('pin' in source) return $state.snapshot(source.pin)
    if ('follow' in source && source.follow.endsWith(talked)) {
      const slot = this.#slotOf(source.follow)
      return slot ? this.talk(slot) : null
    }
    if (!('about' in source)) return this.#selections[source.follow] ?? null
    return source.about === 'product' ? this.about : this.repository
  }

  /** What a slot has selected, by the name of the selection. */
  selected(slot: Opened): Record<string, Ref | null> {
    const own = Object.keys(slot.tool.selects).map((name) => [
      name,
      this.#selections[`${slot.id}/${name}`] ?? null,
    ])
    return Object.fromEntries(own)
  }

  /**
   * What the slots have selected, each thing once, for a message. Conversations aren't among them:
   * the one that is talked in is one of them.
   */
  picked(): Ref[] {
    const all = this.slots.flatMap((slot) => Object.values(this.selected(slot)))
    const known = all.filter((ref) => ref !== null && ref.kind !== 'flab/conversation')
    const places = known.map((ref) => `${ref?.connection} ${ref?.kind} ${ref?.id}`)
    return known.filter((_, at) => places.indexOf(places[at] as string) === at) as Ref[]
  }

  /** Whether something here selects this kind, and a panel shows what was selected. */
  canShow(kind: string) {
    if (this.#selecting(kind).some(({ slot, name }) => this.followerOf(slot, name))) return true
    // One that stays out while empty comes with the thing.
    const kept = this.#panels.filter(
      (panel) => panel.hidden_when_empty && !this.#closed.has(panel.id),
    )
    const tools = kept.flatMap(({ tool }) => this.#tools.find(({ name }) => name === tool) ?? [])
    return (
      tools.some((tool) => Object.values(tool.inputs).includes(kind)) &&
      (this.#selecting(kind).length > 0 ||
        tools.some((tool) => Object.values(tool.selects).includes(kind)))
    )
  }

  #selecting(kind: string) {
    return this.ordered().flatMap((slot) =>
      Object.entries(slot.tool.selects).flatMap(([name, selected]) =>
        selected === kind ? [{ slot, name }] : [],
      ),
    )
  }

  /** Selects something in the first slot that can, such as a run that was just started. */
  choose(ref: Ref) {
    // Its list stays out as long as Flab knows of no such thing, and now there is one.
    for (const { tool, hidden_when_empty } of this.#panels) {
      const known = hidden_when_empty && this.#tools.find(({ name }) => name === tool)
      if (known && Object.values(known.selects).includes(ref.kind)) this.fill(known.name, true)
    }
    const all = this.#selecting(ref.kind)
    // One that a panel shows, if there is one.
    const found = all.find(({ slot, name }) => this.followerOf(slot, name)) ?? all[0]
    if (!found) return
    this.select(found.slot, found.name, ref)
    return this.followerOf(found.slot, found.name)
  }

  /**
   * Flab's own panels follow the repository only where the workspace is about one. Elsewhere that
   * input isn't a thing to look at or change, so nothing on the screen says it.
   */
  isQuiet(slot: Opened, input: string) {
    return (this.#isQuiet || !slot.panel) && slot.tool.inputs[input] === 'flab/repository'
  }

  /** Whether something here shows what is chosen at the top, a product or a repository. */
  follows(about: 'product' | 'repository') {
    return this.slots.some(({ inputs }) =>
      Object.values(inputs).some((source) => 'about' in source && source.about === about),
    )
  }

  /** The first slot below which a person can talk. */
  talking() {
    return this.ordered().find(({ tool }) => tool.talks)
  }

  /**
   * Flab's own Work as one sees it, as long as nobody arranged it: the lists, the conversation, and
   * at its other side one place for all that somebody chooses or opens.
   */
  sides(): Sides | undefined {
    const at = this.#layout.findIndex((column) =>
      panelsIn([column]).some(({ tool }) => tool === 'flab/conversation'),
    )
    if (!this.#isFlab || this.#flows || at < 0) return
    const idsOf = (columns: FileColumn[]) => panelsIn(columns).map(({ id }) => id)
    const ids = {
      lists: idsOf(this.#layout.slice(0, at)),
      beside: idsOf(this.#layout.slice(at + 1)),
    }
    const isIn = (some: string[]) => (slot: Opened) => !!slot.panel && some.includes(slot.panel.id)
    // Without the panel of the conversation, the first one that is opened takes its place.
    const talks =
      this.slots.find(isIn(idsOf(this.#layout.slice(at, at + 1)))) ??
      this.slots.find(({ panel, tool }) => !panel && tool.talks)
    const lists: Opened[] = []
    const places = new Map<string, Opened>()
    for (const { id, tool } of panelsIn(this.#layout.slice(0, at))) {
      // One that the person closed, or that stays out while empty, is a new one when they open it.
      const slot =
        this.slots.find(({ panel }) => panel?.id === id) ??
        this.slots.find(
          (one) =>
            !one.panel &&
            !one.over &&
            one.tool.name === tool &&
            one !== talks &&
            !lists.includes(one),
        )
      if (!slot) continue
      lists.push(slot)
      places.set(id, slot)
    }
    const beside = this.slots.filter((slot) => slot !== talks && !lists.includes(slot))
    return { lists, talks, beside, places, ids }
  }

  /** The panels in the order that one sees them. In the page they keep the order of opening. */
  ordered(): Opened[] {
    const places = [...(this.sides()?.places ?? [])]
    const at = (slot: Opened) => {
      const id = slot.panel?.id ?? places.find(([, one]) => one === slot)?.[0]
      const index = id === undefined ? -1 : this.#order.indexOf(id)
      return index < 0 ? this.#order.length : index
    }
    return [...this.slots].sort((a, b) => at(a) - at(b))
  }

  /**
   * Makes this board what the file of a workspace says. A panel that stays keeps its tool, its
   * frame and its place in the page, whatever else changes.
   */
  apply(file: FileWorkspace, tools: readonly Tool[], { flab = false, quiet = false } = {}) {
    const talking = this.talking()
    const talked = talking && this.talk(talking)
    const had = new Set(this.slots.map(({ id }) => id))
    if (file.revision !== this.#revision) {
      this.#closed.clear()
      for (const slot of this.slots) delete slot.was
    }
    this.#revision = file.revision
    this.#layout = file.columns
    this.#flows = file.flows === true
    this.#isFlab = flab
    this.#isQuiet = quiet || flab
    this.wiring = flab ? undefined : file.wiring
    const written = panelsIn(file.columns)
    const first = (file.phone ?? []).flatMap((id) => written.find((one) => one.id === id) ?? [])
    const panels = [...new Set([...first, ...written])]
    this.#panels = panels
    this.#column = file.columns.map((column) => panelsIn([column]))
    this.#tools = tools
    this.#order = panels.map(({ id }) => id)
    for (const { id, panel } of [...this.slots]) {
      if (panel && !this.#order.includes(panel.id)) this.#remove(id)
    }
    this.#own = panels.flatMap((panel) => panel.own ?? [])
    // One of them can have been built again.
    this.update(tools.filter((tool): tool is LocalTool => tool.version !== undefined))
    for (const panel of panels) this.#place(panel)
    for (const slot of this.slots) this.#wire(slot)
    // What the file doesn't name, after what it does, so that it can't go round in a circle.
    this.#connectTheRest()
    // The panel that a person talks in can have another name here, and then it is a new one. The
    // conversation goes with them. One that was there already keeps what it shows.
    const next = this.talking()
    const replaced = talking && !this.slots.some(({ id }) => id === talking.id)
    if (replaced && talked && next && !had.has(next.id) && !this.talk(next))
      this.setTalk(next, talked)
  }

  /**
   * A panel that would go gives its place to a new one with the same tool, such as when the one tool
   * of a conversation becomes a part of a workspace. So what comes next finds it, and it isn't loaded
   * again.
   */
  rename(next: readonly FilePanel[]) {
    const had = new Set(this.slots.map(({ panel }) => panel?.id))
    for (const { id, tool } of next) {
      if (!tool || had.has(id)) continue
      const goes = ({ panel }: Opened) =>
        panel?.tool === tool && next.every((one) => one.id !== panel.id)
      const slot = this.slots.find(goes)
      if (slot?.panel) slot.panel = { ...slot.panel, id }
    }
  }

  /** Whether the tool of a panel that stays out while empty has something to show. */
  fill(tool: string, has: boolean) {
    const panels = this.#panels.filter((one) => one.hidden_when_empty && one.tool === tool)
    for (const panel of panels) {
      if (has === this.#filled.has(panel.id)) continue
      if (has) {
        this.#filled.add(panel.id)
        this.#place(panel)
        for (const slot of this.slots) this.#wire(slot)
        this.#connectTheRest()
      } else {
        this.#filled.delete(panel.id)
        const slot = this.slots.find((one) => one.panel?.id === panel.id)
        if (slot) this.#remove(slot.id)
      }
    }
  }

  /** What shows a chosen thing, such as a work item, stays out until there is one. */
  #fillChosen() {
    for (const { tool, hidden_when_empty } of this.#panels) {
      if (!tool || !hidden_when_empty || !ofOne.includes(tool)) continue
      const kinds = Object.values(this.#tools.find(({ name }) => name === tool)?.inputs ?? {})
      const chosen = kinds.some((kind) =>
        this.#selecting(kind).some(({ slot, name }) => this.#selections[`${slot.id}/${name}`]),
      )
      if (chosen) this.fill(tool, true)
    }
  }

  /** Whether the file has a panel of this tool that stays out while empty. */
  has(tool: string) {
    return this.#panels.some((one) => one.hidden_when_empty && one.tool === tool)
  }

  /** The slots in the column that such a panel is in, or would come into. */
  neighbours(tool: string) {
    const here = this.#column.find((panels) =>
      panels.some((one) => one.hidden_when_empty && one.tool === tool),
    )
    return this.slots.filter(({ panel }) => here?.some(({ id }) => id === panel?.id))
  }

  /** The panel of this tool that stays out while empty, if the person didn't close it. */
  lateSlot(tool: string) {
    return this.slots.find(({ panel }) => panel?.hidden_when_empty && panel.tool === tool)
  }

  #place(panel: FilePanel) {
    if (this.#closed.has(panel.id)) return
    const tools = [...this.#tools, ...this.#own]
    // One that the person opened by themselves is there already.
    const isOpen = () => this.slots.some((one) => !one.panel && one.tool.name === panel.tool)
    if (panel.hidden_when_empty && (!this.#filled.has(panel.id) || isOpen())) return
    const known = tools.find(({ name }) => name === panel.tool)
    const slot = this.slots.find((one) => one.panel?.id === panel.id) ?? this.#adopt(panel)
    const original = known && known.version === undefined ? known : undefined
    const tool = original ? (copyOf(original, tools) ?? original) : known
    // One of Flab's own shows only what there is.
    if (this.#isFlab && !tool) return
    const title = panel.title ?? (panel.tool ? nameIn(panel.tool) : panel.id)
    const fresh = {
      tool: tool ?? nothing(panel.tool ?? `#${panel.id}`, title),
      missing: !tool,
      ...(original && { original }),
    }
    if (!slot) {
      const id = ++lastId
      this.slots.push({ id, gone: false, load: 0, inputs: {}, panel, ...fresh })
      return
    }
    const another = slot.panel?.tool !== panel.tool || (slot.missing && tool)
    slot.panel = panel
    if (!another) return
    this.#stopFollowing((follow) => follow.startsWith(`${slot.id}/`))
    delete slot.original
    Object.assign(slot, fresh, { gone: false, load: slot.load + 1, inputs: {}, wiring: undefined })
  }

  /** One that the person opened and then kept is this panel now, and isn't loaded again. */
  #adopt(panel: FilePanel) {
    const slot = this.slots.find((one) => !one.panel && one.keptAs === panel.id)
    if (!slot) return
    for (const field of ['keptAs', 'over', 'from', 'moves', 'wiring'] as const) delete slot[field]
    slot.panel = panel
    return slot
  }

  /** Connects the inputs as the file says, unless that was done and nothing changed since. */
  #wire(slot: Opened) {
    const { panel, tool } = slot
    if (!panel) return
    const sources = Object.entries(panel.inputs)
    const wiring = this.#madeFrom(slot)
    if (wiring === slot.wiring) return
    slot.wiring = wiring
    const mistakes = panel.mistake && !slot.missing ? [panel.mistake] : []
    const known = !slot.missing && tool.version !== null
    for (const [name, source] of sources) {
      if (source.from === 'broken') mistakes.push(source.why)
      else if (known && !Object.hasOwn(tool.inputs, name)) {
        mistakes.push(`\`${name}\` isn’t an input of this tool.`)
      }
    }
    const inputs: [string, Source][] = Object.entries(tool.inputs).map(([name, kind]) => {
      const said = saidFor(slot, name)
      // Which conversation is talked in is chosen there, and isn't a part of a layout.
      const talking = name === tool.talks ? slot.inputs[name] : undefined
      if (!said) return [name, talking ?? chosenAtTheTop(kind) ?? { pin: null }]
      const source = this.#sourceSaid(said, kind)
      if (source) return [name, source]
      if (said.from === 'follow' && this.#closed.has(said.panel)) {
        mistakes.push(whyClosed(name, said.panel))
      } else if (said.from !== 'broken') mistakes.push(whyNothing(name, said, kind))
      return [name, nothingToShow()]
    })
    slot.inputs = Object.fromEntries(inputs)
    slot.mistakes = mistakes.map(visibly)
  }

  /** Everything that the inputs of a panel of the file are made from. */
  #madeFrom({ panel, tool }: Opened) {
    const followed = Object.values(panel?.inputs ?? {}).map((source) => {
      if (source.from !== 'follow') return null
      if (this.#closed.has(source.panel)) return 'closed'
      const on = this.slots.find((one) => one.panel?.id === source.panel)
      return on ? [on.id, on.tool.name, on.tool.selects, on.tool.talks] : null
    })
    return JSON.stringify([panel?.inputs, tool.inputs, followed, panel?.mistake])
  }

  /** Nothing if it can't be connected like that. */
  #sourceSaid(
    said: FileSource,
    kind: string,
    find = (id: string) => this.slots.find((one) => one.panel?.id === id),
  ): Source | undefined {
    if (said.from === 'product' || said.from === 'repository')
      return kind === `flab/${said.from}` ? { about: said.from } : undefined
    if (said.from === 'none') return nothingToShow()
    if (said.from === 'pin') {
      const { connection = 'local', id } = said
      return { pin: { connection, kind, id } }
    }
    if (said.from !== 'follow') return
    const on = find(said.panel)
    if (!on) return
    if (on.tool.selects[said.name] === kind) return { follow: `${on.id}/${said.name}` }
    if (kind === 'flab/conversation' && on.tool.talks === said.name) {
      return { follow: `${on.id}${talked}` }
    }
  }

  /** The conversation that a person talks in below this slot. */
  talk(slot: Opened): Ref | null {
    const source = slot.tool.talks ? slot.inputs[slot.tool.talks] : undefined
    return source ? this.resolve(source) : null
  }

  /**
   * The person wants to talk in this one, or in a new one. If the input follows a selection, that
   * changes, so both go on showing the same. `from` is the panel that the person pressed in to get
   * there.
   */
  setTalk(slot: Opened, ref: Ref | null, from?: number) {
    if (!ref) this.#began(slot)
    this.#goingOn(() => this.#setTalk(slot, ref), from)
  }

  #setTalk(slot: Opened, ref: Ref | null) {
    const name = slot.tool.talks
    const source = name ? slot.inputs[name] : undefined
    if (!name || !source) return
    if ('follow' in source) return this.#put(source.follow, ref)
    const before = 'pin' in source ? source.before : undefined
    slot.inputs[name] = { pin: ref, ...(before && { before }) }
  }

  /** Changes what is followed: a selection, or the conversation that is talked in somewhere. */
  #put(follow: string, ref: Ref | null) {
    if (!follow.endsWith(talked)) {
      this.#selections = { ...this.#selections, [follow]: ref }
      this.#fillChosen()
      return
    }
    const slot = this.#slotOf(follow)
    if (slot) this.#setTalk(slot, ref)
  }

  /** How often the person asked for a new one there. The conversation can be none before and after. */
  fresh = $state.raw<Record<number, number | undefined>>({})

  #began(slot: Opened) {
    this.fresh = { ...this.fresh, [slot.id]: (this.fresh[slot.id] ?? 0) + 1 }
  }

  select(slot: Opened, name: string, ref: Ref | null) {
    if (!ref)
      for (const one of this.slots) {
        const source = one.tool.talks ? one.inputs[one.tool.talks] : undefined
        if (source && 'follow' in source && source.follow === `${slot.id}/${name}`) this.#began(one)
      }
    this.#goingOn(() => this.#put(`${slot.id}/${name}`, ref))
  }

  /**
   * Does something that can lead to another conversation. What was opened beside one belongs to it: it
   * goes with the conversation, and comes back with it. What the person pinned, put into the layout or
   * opened by itself isn't about one, and stays. So does the panel that the person pressed in, such as
   * the map of agents, which leads back.
   */
  #goingOn(change: () => void, pressed?: number) {
    const before = this.slots
      .filter(({ tool }) => tool.talks)
      .map((slot) => ({ slot, talk: this.talk(slot) }))
    change()
    const turned = before.flatMap(({ slot, talk }) => {
      const now = this.talk(slot)
      // A conversation that just began in the form keeps what is beside the form.
      return (talk ? !now || !isSameRef(talk, now) : now) ? [{ slot, talk, now }] : []
    })
    // All are known before the first one turns, which can put another conversation on the side.
    for (const { slot, talk, now } of turned) this.#turn(slot, talk, now, pressed)
  }

  /** What was opened from this panel for its conversation, also by way of others. */
  #openedFrom(id: number): Opened[] {
    const nearest = this.slots.filter(
      ({ from, panel, moves, web }) => from === id && !panel && (moves || web !== undefined),
    )
    return nearest.flatMap((slot) => [slot, ...this.#openedFrom(slot.id)])
  }

  #turn(by: Opened, was: Ref | null, to: Ref | null, pressed: number | undefined) {
    const open = this.#openedFrom(by.id)
    const kept = new Map(this.#beside)
    const back = to ? kept.get(placeOf(to)) : undefined
    if (was) {
      kept.delete(placeOf(was))
      // As they were, because one of them can go on with the next conversation.
      const slots = open.map((slot) => ({ ...slot, inputs: { ...slot.inputs } }))
      if (slots.length > 0) kept.set(placeOf(was), { talk: was, by: by.id, slots })
    } else if (open.length > 0) return
    if (to) kept.delete(placeOf(to))
    for (const place of [...kept.keys()].slice(0, -mostBeside)) kept.delete(place)
    this.#beside = kept
    const wanted = (back?.slots ?? []).flatMap((slot) => {
      const { tool } = slot
      // It can have another version now, or be gone.
      const now =
        tool.version === undefined ? tool : this.#tools.find(({ name }) => name === tool.name)
      if (!now) return []
      return [{ ...slot, tool: now }]
    })
    const stays = new Set<Opened>()
    // Which panel is now what another one was, such as the one of a conversation on the side.
    const ids = new Map<number, number>(back && [[back.by, by.id]])
    const opener = (next: Opened) => ids.get(next.from ?? 0) ?? next.from
    const inputsOf = (next: Opened) =>
      Object.fromEntries(
        Object.entries(next.inputs).map(([name, source]): [string, Source] => {
          const followed = 'follow' in source && source.follow.endsWith(talked)
          const id = followed && ids.get(Number(source.follow.slice(0, -talked.length)))
          return [name, id ? { follow: `${id}${talked}` } : source]
        }),
      )
    for (const next of wanted) {
      const same = open.find((slot) => slot.tool.name === next.tool.name && !stays.has(slot))
      if (!same) continue
      // It stays in the page, and only shows the other conversation.
      stays.add(same)
      ids.set(next.id, same.id)
      if (next.web !== same.web) same.load++
      const { tool, web, returns } = next
      Object.assign(same, { inputs: inputsOf(next), tool, web, returns })
      same.from = opener(next)
    }
    for (const slot of open) {
      if (stays.has(slot)) continue
      if (slot.id === pressed) slot.from = by.id
      else this.#remove(slot.id)
    }
    for (const next of wanted.toReversed()) {
      if (ids.has(next.id)) continue
      // The layout can have one for it by now.
      const inputs = inputsOf(next)
      const shown = this.#conversationIn({ ...next, inputs })
      const isThere = this.slots.some((slot) => {
        const ref = slot.tool.name === next.tool.name ? this.#conversationIn(slot) : null
        return ref !== null && shown !== null && isSameRef(ref, shown)
      })
      if (isThere) continue
      const at = this.slots.findIndex(({ id }) => id === by.id)
      this.slots.splice(at + 1, 0, { ...next, inputs, from: opener(next) })
    }
  }

  /** Selects in the slot that this input follows. Says no if it follows none. */
  chooseFor(slot: Opened, input: string, ref: Ref | null): boolean {
    const source = slot.inputs[input]
    if (!source || !('follow' in source)) return false
    this.#goingOn(() => this.#put(source.follow, ref))
    return true
  }

  /**
   * The panel that is this already, so that opening it again goes there. With `shows`, only one
   * that shows this thing.
   */
  openAlready({ name }: Tool, shows?: Ref): number | undefined {
    const isShown = (slot: Opened) =>
      !shows ||
      Object.entries(slot.tool.inputs).some(([input, kind]) => {
        const ref = kind === shows.kind ? this.#shownBy(slot, input) : null
        return ref !== null && isSameRef(ref, shows)
      })
    return this.ordered().find((slot) => slot.tool.name === name && isShown(slot))?.id
  }

  /** With `shows`, its first input of that kind is pinned to this thing. */
  open(tool: Tool, shows?: Ref): number {
    const id = ++lastId
    const shown = Object.entries(tool.inputs).find(([, kind]) => kind === shows?.kind)?.[0]
    const inputs = Object.entries(tool.inputs).map(([name, kind]) => {
      const source: Source = onlyWhenAsked(tool, kind)
        ? { pin: null }
        : this.#sourceFor(kind, undefined, tool.talks)
      return [name, shows && name === shown ? { pin: shows, before: source } : source]
    })
    const opened = { id, tool, gone: false, load: 0, inputs: Object.fromEntries(inputs) }
    this.slots.push({ ...opened, yes: this.wiring })
    this.#connectTheRest()
    return id
  }

  #shownBy({ inputs }: Opened, name: string) {
    const source = inputs[name]
    return source ? this.resolve(source) : null
  }

  /** The conversation that a panel shows: the one talked in there, or what its input points at. */
  #conversationIn(slot: Opened): Ref | null {
    const [name] =
      Object.entries(slot.tool.inputs).find(([, kind]) => kind === 'flab/conversation') ?? []
    const ref = this.talk(slot) ?? (name ? this.#shownBy(slot, name) : null)
    return ref?.kind === 'flab/conversation' ? ref : null
  }

  /**
   * A tool about the conversation that this panel shows, directly after it, such as the map of its
   * agents or its change. Each panel has one at most of each tool: the one that it opened before is
   * used again, or one that shows the same. Closing it leads back. `without` are inputs that have to
   * be empty: a map with a run shows that one, whatever its other input points at.
   */
  openBeside(tool: Tool, by: number, without: readonly string[] = []): number | undefined {
    const at = this.slots.findIndex(({ id }) => id === by)
    const asker = this.slots[at]
    const conversation = asker && this.#conversationIn(asker)
    const input = Object.entries(tool.inputs).find(([, kind]) => kind === 'flab/conversation')?.[0]
    if (!asker || !conversation || !input) return
    const shows = (slot: Opened) => {
      const ref = this.#shownBy(slot, input)
      const isEmpty = without.every((name) => !this.#shownBy(slot, name))
      return ref !== null && isSameRef(ref, conversation) && isEmpty
    }
    const talk = this.talk(asker)
    const source: Source =
      talk && isSameRef(talk, conversation) ? { follow: `${by}${talked}` } : { pin: conversation }
    // It shows this conversation, and nothing that is selected nearby.
    const nothing: Source = { pin: null, before: { pin: null } }
    const inputs = {
      [input]: source,
      ...Object.fromEntries(without.map((name) => [name, { ...nothing }])),
    }
    const same = this.slots.filter((slot) => slot.tool.name === tool.name)
    const open = same.find((slot) => slot.moves && slot.from === by) ?? same.find(shows)
    if (open) {
      if (open.moves) {
        if (!shows(open)) open.inputs = inputs
        open.from = by
      }
      return open.id
    }
    const id = ++lastId
    const added = { id, tool, gone: false, load: 0, inputs, from: by, moves: true }
    this.slots.splice(at + 1, 0, { ...added, yes: this.wiring })
    return id
  }

  /**
   * A second conversation, directly after the panel that it went on from, with a field of its own. It
   * is a panel like any other, and the next one from there takes its place.
   */
  openAside(tool: Tool, by: number, ref: Ref): Opened | undefined {
    const at = this.slots.findIndex(({ id }) => id === by)
    const name = tool.talks
    if (at < 0 || !name) return
    const open = this.slots.find((slot) => slot.moves && slot.from === by && slot.tool.talks)
    if (open) {
      this.setTalk(open, ref)
      return open
    }
    const inputs = Object.entries(tool.inputs).map(([input, kind]): [string, Source] => [
      input,
      // Nothing that is chosen nearby changes what it shows.
      input === name ? { pin: ref } : this.#sourceFor(kind, undefined, name),
    ])
    const added = { id: ++lastId, tool, gone: false, load: 0, inputs: Object.fromEntries(inputs) }
    this.slots.splice(at + 1, 0, { ...added, from: by, moves: true, yes: this.wiring })
    return this.slots[at + 1]
  }

  /**
   * The page of a server on this computer, directly after the panel that it was opened from. There is
   * one of it: another address takes its place.
   */
  openWeb(address: string, by: number, returns: Opened['returns'] = true): number {
    const open = this.slots.find(({ web }) => web !== undefined)
    const tool = { ...nothing('flab/local-page', new URL(address).host), from: 'flab' } as Tool
    if (open) {
      Object.assign(open, { web: address, returns, tool, from: by })
      open.load++
      return open.id
    }
    const id = ++lastId
    const at = this.slots.findIndex((slot) => slot.id === by)
    const added = { id, tool, gone: false, load: 0, inputs: {}, from: by, web: address, returns }
    this.slots.splice(at < 0 ? this.slots.length : at + 1, 0, added)
    return id
  }

  /** It has no place in a layout, so it goes when somebody arranges. */
  closeWeb() {
    for (const { id, web } of [...this.slots]) if (web !== undefined) this.close(id)
  }

  /** What found nothing to follow until now does it now, so the order of opening doesn't matter. */
  #connectTheRest() {
    for (const slot of this.slots) {
      for (const [name, source] of Object.entries(slot.inputs)) {
        // One that a person pinned knows what it followed before.
        if (!('pin' in source) || source.before) continue
        if (source.left && source.pin && name !== slot.tool.talks) {
          this.#followAgain(slot, name, source.left, $state.snapshot(source.pin))
          continue
        }
        // The conversation that is talked in goes along to a list that comes later.
        const talking = slot.panel && name === slot.tool.talks ? source.pin : null
        if (source.pin && !talking) continue
        // What the file names is only ever connected as it says.
        if (saidFor(slot, name) || onlyWhenAsked(slot.tool, slot.tool.inputs[name] ?? '')) continue
        const follow = this.findSelection(slot.tool.inputs[name], slot)
        if (!follow) continue
        slot.inputs[name] = { follow }
        if (talking) this.#put(follow, $state.snapshot(talking))
      }
    }
  }

  /**
   * Follows the tool again that was closed and is open again now. That one selects what is shown here,
   * so nothing changes by it.
   */
  #followAgain(slot: Opened, input: string, { tool, name, newest }: Left, shown: Ref) {
    const kind = slot.tool.inputs[input]
    const again = this.ordered().find((other) => {
      if (other.id <= newest || other.tool.name !== tool || other.tool.selects[name] !== kind)
        return false
      const selected = this.#selections[`${other.id}/${name}`]
      return (!selected || isSameRef(selected, shown)) && !this.#dependsOn(other, slot)
    })
    if (!again) return
    const follow = `${again.id}/${name}`
    slot.inputs[input] = { follow }
    if (!this.#selections[follow]) this.#put(follow, shown)
  }

  /** A new input follows the first open selection of the right kind. */
  #sourceFor(kind: string, slot?: Opened, talks = slot?.tool.talks): Source {
    const follow = this.findSelection(kind, slot, talks)
    if (follow) return { follow }
    return chosenAtTheTop(kind) ?? { pin: null }
  }

  /**
   * Takes over what changed in the tools of the Flab repository. A tool with a new version is loaded
   * again, and keeps its place, what it follows and what it selected.
   */
  update(others: LocalTool[]) {
    const tools = [...others, ...this.#own]
    this.#tools = [...this.#tools.filter((tool) => tool.version === undefined), ...others]
    for (const slot of this.slots) {
      if (slot.original) this.#takePlace(slot, copyOf(slot.original, tools) ?? slot.original)
      const { tool } = slot
      if (tool.version === undefined) continue
      const now = tools.find(({ name }) => name === tool.name)
      slot.gone = now === undefined
      if (!now || JSON.stringify(now) === JSON.stringify(tool)) continue
      if (now.version !== tool.version) {
        this.#adapt(slot, now)
        slot.load++
      }
      slot.tool = now
    }
  }

  /** Puts the person's copy in the place of Flab's own tool, or the original back. */
  #takePlace(slot: Opened, tool: Tool) {
    if (slot.tool.name === tool.name) return
    this.#adapt(slot, tool)
    slot.tool = tool
    slot.gone = false
    slot.load++
  }

  /** The new version can have other inputs and selections. */
  #adapt(slot: Opened, now: Tool) {
    const inputs = Object.entries(now.inputs).map(([name, kind]) => {
      const source = slot.tool.inputs[name] === kind ? slot.inputs[name] : undefined
      const open = (): Source => {
        if (saidFor(slot, name)) return nothingToShow()
        return onlyWhenAsked(now, kind) ? { pin: null } : this.#sourceFor(kind, slot, now.talks)
      }
      return [name, source ?? open()]
    })
    slot.inputs = Object.fromEntries(inputs)
    for (const [name, kind] of Object.entries(slot.tool.selects)) {
      if (now.selects[name] !== kind)
        this.#stopFollowing((follow) => follow === `${slot.id}/${name}`)
    }
  }

  /** The first selection of this kind that a slot can follow. */
  findSelection(kind: string | undefined, slot?: Opened, talks = slot?.tool.talks) {
    for (const other of this.ordered()) {
      if (slot && this.#dependsOn(other, slot)) continue
      for (const [name, selected] of Object.entries(other.tool.selects)) {
        // Two panels that are talked in don't share a list unasked, or they'd always show the same.
        if (selected === kind && !(talks && this.#isTalkedFrom(`${other.id}/${name}`, slot)))
          return `${other.id}/${name}`
      }
      // The conversation that a person talks in can be followed like a selection. One that they
      // can talk in itself doesn't do that unasked, or it could never show another one.
      if (kind === 'flab/conversation' && other.tool.talks && !talks) return `${other.id}${talked}`
    }
  }

  /** Whether another panel that is talked in shows what is selected there. */
  #isTalkedFrom(follow: string, but?: Opened) {
    return this.slots.some((slot) => {
      const source = slot !== but && slot.tool.talks ? slot.inputs[slot.tool.talks] : undefined
      return !!source && 'follow' in source && source.follow === follow
    })
  }

  /** Whether this is the same slot, or one that follows it, also by way of others. */
  #dependsOn(slot: Opened, on: Opened, seen: Opened[] = []): boolean {
    if (slot.id === on.id) return true
    if (seen.includes(slot)) return false
    return Object.values(slot.inputs).some((source) => {
      const next = 'follow' in source && this.#slotOf(source.follow)
      return next && this.#dependsOn(next, on, [...seen, slot])
    })
  }

  /** With its place, if there are others with the same title. */
  #titleOf(slot: Opened) {
    const title = titleOf(slot)
    const isOnly = this.slots.every((other) => other.id === slot.id || titleOf(other) !== title)
    return isOnly ? title : `${title} (panel ${this.ordered().indexOf(slot) + 1})`
  }

  #slotOf(follow: string, among: readonly Opened[] = this.slots) {
    return among.find(({ id }) => follow.startsWith(`${id}/`))
  }

  /** Everything of the right kind that an input could follow. */
  choices(slot: Opened, input: string): Choice[] {
    const kind = slot.tool.inputs[input]
    const selections = this.slots.flatMap((other) =>
      Object.entries(other.tool.selects)
        .filter(([, selected]) => selected === kind)
        .map(([name], index) => ({
          source: { follow: `${other.id}/${name}` },
          from: index === 0 ? this.#titleOf(other) : `${this.#titleOf(other)}, ${name}`,
          isCircle: this.#dependsOn(other, slot),
        })),
    )
    if (kind === 'flab/conversation') {
      const talks = this.slots.filter((other) => other.tool.talks)
      return [
        ...selections,
        ...talks.map((other) => ({
          source: { follow: `${other.id}${talked}` },
          from: this.#titleOf(other),
          isCircle: this.#dependsOn(other, slot),
        })),
      ]
    }
    const top = chosenAtTheTop(kind ?? '')
    if (!top) return selections
    return [{ source: top, from: 'this workspace', isCircle: false }, ...selections]
  }

  /** Follows something else. Says no if that would go round in a circle or isn't there any more. */
  follow(slot: Opened, input: string, source: Source): boolean {
    const known = this.choices(slot, input).find((choice) => isSameSource(choice.source, source))
    if (!known || known.isCircle) return false
    slot.moves = false
    this.#set(slot, input, known.source)
    return true
  }

  /** The first slot that shows what this one selected. */
  followerOf(slot: Opened, name: string) {
    return this.slots.find(({ inputs }) =>
      Object.values(inputs).some(
        (source) => 'follow' in source && source.follow === `${slot.id}/${name}`,
      ),
    )
  }

  close(id: number) {
    const panel = this.slots.find((slot) => slot.id === id)?.panel
    if (!panel) return this.#remove(id)
    // It comes back with the next thing that is chosen, so nothing is chosen now.
    if (panel.hidden_when_empty && panel.tool && ofOne.includes(panel.tool)) {
      for (const source of Object.values(this.slots.find((slot) => slot.id === id)?.inputs ?? {}))
        if ('follow' in source) this.#put(source.follow, null)
      return this.fill(panel.tool, false)
    }
    this.#closed.add(panel.id)
    // What the file connected to it shows nothing, and isn't given to another panel.
    const followers = this.slots.flatMap((slot) =>
      Object.entries(slot.inputs).flatMap(([name, source]) => {
        const said = saidFor(slot, name)
        const isSaid = said?.from === 'follow' && said.panel === panel.id
        return isSaid && 'follow' in source && source.follow.startsWith(`${id}/`)
          ? [{ slot, name }]
          : []
      }),
    )
    this.#remove(id)
    for (const { slot, name } of followers) {
      slot.inputs[name] = nothingToShow()
      slot.mistakes = [...(slot.mistakes ?? []), visibly(whyClosed(name, panel.id))]
      slot.wiring = this.#madeFrom(slot)
    }
  }

  #remove(id: number) {
    // Before it goes, so that who followed it still finds what it showed.
    this.#stopFollowing((follow) => follow.startsWith(`${id}/`))
    this.slots = this.slots.filter((slot) => slot.id !== id)
  }

  /**
   * Whatever followed one of these keeps showing what it shows now, until the same tool is opened
   * again. In a workspace from a file, one that showed nothing isn't connected to something else by
   * itself.
   */
  #stopFollowing(gone: (follow: string) => boolean) {
    const before = this.wiring === undefined ? undefined : { pin: null }
    for (const slot of this.slots) {
      for (const [name, source] of Object.entries(slot.inputs)) {
        if (!('follow' in source) || !gone(source.follow)) continue
        const tool = this.#slotOf(source.follow)?.tool.name
        const selection = source.follow.slice(source.follow.indexOf('/') + 1)
        const left = tool && { tool, name: selection, newest: lastId }
        slot.inputs[name] = {
          pin: this.resolve(source),
          ...(before ? { before } : left && { left }),
        }
      }
    }
  }

  /**
   * What the tool of a panel that waits would be given, in words: the whole way, by the names of
   * the tools and the values, and not only by titles, which whoever wrote the file chose.
   */
  givenTo(slot: Opened): { name: string; shows: string }[] {
    return Object.entries(slot.inputs).map(([name, source]) => ({
      name,
      shows: this.#way(source),
    }))
  }

  #way(first: Source): string {
    const nearest: number[] = []
    const further = new Set<number>()
    const words = (source: Source): string => {
      if ('about' in source) return `the ${source.about} chosen at the top`
      if ('pin' in source) {
        const { pin } = source
        if (!pin) return 'nothing, until you choose'
        const there = pin.connection === 'local' ? '' : ` of the connection ${pin.connection}`
        return `always ${pin.id}${there}`
      }
      const id = Number.parseInt(source.follow, 10)
      const on = this.slots.find((slot) => slot.id === id)
      if (!on) return 'nothing, until you choose'
      const what = source.follow.endsWith(talked)
        ? 'the conversation that is talked in'
        : 'what is selected in'
      const said = `${what} ${quoted(titleOf(on))} (${on.tool.name})`
      if (nearest.includes(id)) return said
      if (nearest.length === 3) {
        further.add(id)
        return said
      }
      nearest.push(id)
      const own = Object.values(on.inputs).map((next) => {
        if ('follow' in next) return `follows ${words(next)}`
        const shown = words(next)
        return shown.startsWith('always ')
          ? shown.replace('always', 'always shows')
          : `shows ${shown}`
      })
      return own.length > 0 ? `${said}, which ${own.join(', and ')}` : said
    }
    const way = words(first)
    // Those that were only named: how they get theirs isn't said.
    return further.size > 0 ? `${way} (and ${further.size} more, further up)` : way
  }

  /** Keeps showing the same thing, or follows again what it followed before. */
  togglePin(slot: Opened, name: string) {
    const source = slot.inputs[name]
    if (!source) return
    slot.moves = false
    if (!('pin' in source)) {
      this.#set(slot, name, { pin: this.resolve(source), before: source })
      return
    }
    if (source.before && this.follow(slot, name, source.before)) return
    const follow = this.findSelection(slot.tool.inputs[name], slot)
    if (follow) this.#set(slot, name, { follow })
  }

  /** The person sets what an input shows. What was there before is known, to see if it changed. */
  #set(slot: Opened, name: string, source: Source) {
    const key = (one: Opened) => one.panel?.id ?? `${one.id}`
    const said = (now: Source | undefined) => JSON.stringify(now && this.#said(now, key))
    const was = { ...slot.was }
    was[name] ??= said(slot.inputs[name])
    slot.inputs[name] = source
    if (was[name] === said(source)) delete was[name]
    slot.was = was
  }

  /** What an input shows, as a file says it. `key` names the panel that it follows. */
  #said(
    source: Source,
    key: (slot: Opened) => string | undefined,
    among: readonly Opened[] = this.slots,
  ): FileSource {
    if ('about' in source) return { from: source.about }
    if ('pin' in source) {
      const { pin } = source
      if (!pin) return { from: 'none' }
      const elsewhere = pin.connection !== 'local' && { connection: pin.connection }
      return { from: 'pin', id: pin.id, ...elsewhere }
    }
    const on = this.#slotOf(source.follow, among)
    const panel = on && key(on)
    if (!on || !panel) return { from: 'none' }
    const name = source.follow.slice(source.follow.indexOf('/') + 1)
    return { from: 'follow', panel, name: name === '@talk' ? (on.tool.talks ?? '') : name }
  }

  /** What an input shows, as a layout says it. */
  said(source: Source): FileSource {
    return this.#said(source, (slot) => slot.panel?.id ?? slot.keptAs)
  }

  /**
   * What a tool that the person puts into the layout is connected to, so that it is written down
   * like the rest. `replacing` is the slot whose place it takes.
   */
  saidWhenAdded(tool: Tool, replacing?: Opened): Record<string, FileSource> {
    const slot = replacing && { ...replacing, tool }
    return Object.fromEntries(
      Object.entries(tool.inputs).flatMap(([name, kind]) => {
        const source: Source = onlyWhenAsked(tool, kind)
          ? { pin: null }
          : this.#sourceFor(kind, slot, tool.talks)
        const isChosenThere = name === tool.talks && !('follow' in source)
        return isChosenThere ? [] : [[name, this.said(source)]]
      }),
    )
  }

  /** What the person changed without arranging. */
  forNow(): ForNow {
    const others = this.slots.filter(({ panel, web }) => !panel && web === undefined)
    const keys = new Map(others.map((slot, at) => [slot.id, `+${at}`]))
    const key = (slot: Opened) => slot.panel?.id ?? keys.get(slot.id)
    // What one left is connected to each other first. A panel that is open can have the same number.
    const write = (
      slot: Opened,
      as: string,
      left: readonly Opened[] = [],
      at = 0,
    ): OpenedForNow => {
      const among = [...left, ...this.slots]
      const keyIn = (one: Opened) => {
        const index = left.indexOf(one)
        return index < 0 ? key(one) : `${at}+${index}`
      }
      const keyOf = (id: number | undefined) => {
        const one = among.find((other) => other.id === id)
        return one && keyIn(one)
      }
      const inputs = Object.entries(slot.inputs).map(([name, source]) => [
        name,
        this.#said(source, keyIn, among),
      ])
      return {
        key: as,
        tool: slot.tool.name,
        inputs: Object.fromEntries(inputs),
        moves: slot.moves,
        from: keyOf(slot.from),
        over: keyOf(slot.over),
        yes: slot.yes,
      }
    }
    // The page of a server is there until a reload, also beside a conversation that one left.
    const beside = [...this.#beside.values()].flatMap(({ talk, slots }, at) => {
      const left = slots.filter(({ web }) => web === undefined)
      const opened = left.map((slot, index) => write(slot, `${at}+${index}`, left, at))
      return opened.length > 0 ? [{ talk, opened }] : []
    })
    return {
      revision: this.#revision ?? '',
      closed: [...this.#closed],
      opened: others.map((slot) => write(slot, key(slot) as string)),
      ...(beside.length > 0 && { beside }),
      inputs: this.slots.flatMap((slot) => {
        const { panel } = slot
        if (!panel) return []
        return Object.keys(slot.was ?? {}).flatMap((name) => {
          const source = slot.inputs[name]
          return source ? [{ panel: panel.id, name, source: this.#said(source, key) }] : []
        })
      }),
    }
  }

  /** Whether the person changed something that a reload would show. A map that Flab opened isn't. */
  get changed() {
    const { closed, opened, inputs } = this.forNow()
    return closed.length > 0 || inputs.length > 0 || opened.some(({ moves }) => !moves)
  }

  /** Makes the changes again after a reload, as far as what they are about is still there. */
  replay({ revision, closed, opened, inputs, beside = [] }: ForNow) {
    if (revision === this.#revision) {
      for (const id of closed) {
        const slot = this.slots.find((one) => one.panel?.id === id)
        if (slot) this.close(slot.id)
        else this.#closed.add(id)
      }
    }
    const byKey = new Map<string, number>()
    const made = (one: OpenedForNow): Opened[] => {
      const known = this.#tools.find(({ name }) => name === one.tool)
      if (!known) return []
      const original = known.version === undefined ? known : undefined
      const tool = original ? (copyOf(original, this.#tools) ?? original) : known
      const id = ++lastId
      byKey.set(one.key, id)
      return [{ id, tool, gone: false, load: 0, inputs: {}, ...(original && { original }) }]
    }
    this.slots.push(...opened.flatMap(made))
    const left: Opened[] = []
    const find = (key: string) => {
      const id = byKey.get(key)
      return [...this.slots, ...left].find((one) => (id ? one.id === id : one.panel?.id === key))
    }
    const connect = (slot: Opened, one: OpenedForNow) => {
      slot.inputs = Object.fromEntries(
        Object.entries(slot.tool.inputs).map(([name, kind]) => {
          const said = one.inputs[name]
          const source = said && this.#sourceSaid(said, kind, find)
          return [name, source ?? this.#sourceFor(kind, slot)]
        }),
      )
      slot.moves = one.moves
      slot.from = one.from ? find(one.from)?.id : undefined
      slot.over = one.over ? find(one.over)?.id : undefined
      slot.yes = one.yes
    }
    for (const one of opened) {
      const slot = byKey.has(one.key) ? find(one.key) : undefined
      if (slot) connect(slot, one)
    }
    const kept = new Map(this.#beside)
    const talker = this.talking()
    for (const { talk, opened } of talker ? beside : []) {
      const slots = opened.flatMap(made)
      left.push(...slots)
      for (const one of opened) {
        const slot = byKey.has(one.key) ? find(one.key) : undefined
        if (slot) connect(slot, one)
      }
      // What was opened from one of them that isn't there leads back to the conversation.
      for (const slot of slots) slot.from ??= (talker as Opened).id
      if (slots.length > 0) kept.set(placeOf(talk), { talk, by: (talker as Opened).id, slots })
    }
    this.#beside = kept
    for (const { panel, name, source: said } of inputs) {
      const slot = this.slots.find((one) => one.panel?.id === panel)
      const kind = slot?.tool.inputs[name]
      const source = slot && kind ? this.#sourceSaid(said, kind, find) : undefined
      if (!slot || !source) continue
      // What it showed before the pin, which "Pin" goes back to.
      const before = slot.inputs[name]
      const pinned = 'pin' in source && before ? { ...source, before } : source
      this.#set(slot, name, pinned)
    }
  }

  /** Takes back what was changed for now. The layout has to be applied again after it. */
  putBack() {
    this.#beside = new Map()
    this.#closed.clear()
    for (const { id, panel } of [...this.slots]) if (!panel) this.#remove(id)
    for (const slot of this.slots) {
      if (!slot.was) continue
      delete slot.was
      delete slot.wiring
    }
  }

  /**
   * What one sees, as a layout: what you closed is out, and what you opened is in. Each input says
   * what it follows, so that it doesn't change with the next panel.
   */
  arrangement() {
    const sides = this.sides()
    const others = this.slots.filter(({ panel, web }) => !panel && web === undefined)
    const ids = new Set([...this.#panels.map(({ id }) => id), ...this.setIds])
    for (const slot of others) {
      const name = nameIn(slot.tool.name)
      let id = name
      for (let n = 2; ids.has(id); n++) id = `${name}-${n}`
      ids.add(id)
      if (slot.keptAs !== id) slot.keptAs = id
    }
    const key = (slot: Opened) => slot.panel?.id ?? slot.keptAs
    const inputsOf = (slot: Opened) =>
      Object.fromEntries(
        Object.entries(slot.inputs).flatMap(([name, source]) => {
          const isChosen = name === slot.tool.talks && !('follow' in source) && !slot.was?.[name]
          return isChosen ? [] : [[name, this.#said(source, key)]]
        }),
      )
    const write = (slot: Opened, panel?: FilePanel): FilePanel => ({
      id: key(slot) as string,
      ...(panel?.tool ? { tool: panel.tool } : !panel && { tool: slot.tool.name }),
      ...(panel?.title && { title: panel.title }),
      ...(panel?.hidden_when_empty && { hidden_when_empty: true }),
      ...(panel?.own && { own: panel.own }),
      // What the file sets, so that a move shows it too. The core doesn’t keep it in what is yours.
      ...(panel?.settings && { settings: panel.settings }),
      ...(slot.missing && panel?.mistake && { mistake: panel.mistake }),
      height: panel?.height ?? 1,
      inputs: slot.missing && panel ? panel.inputs : inputsOf(slot),
      key: '',
      opened: false,
    })
    const written = (panel: FilePanel): FilePanel[] => {
      const slot =
        this.slots.find((one) => one.panel?.id === panel.id) ?? sides?.places.get(panel.id)
      if (slot && !slot.panel) return [write(slot)]
      if (this.#closed.has(panel.id)) return []
      // One that stays out while empty keeps its place.
      return [slot ? write(slot, panel) : panel]
    }
    const tabs = (panels: FilePanel[], height: number): FilePlace[] => {
      const all = panels.flatMap((panel) => [
        panel,
        ...others
          .filter(
            (one) => !sides && hostOf(one) !== undefined && this.#idOf(hostOf(one)) === panel.id,
          )
          .map((one) => write(one)),
      ])
      return all.length > 1 ? [{ tabs: all, height }] : all.map((one) => ({ ...one, height }))
    }
    const place = (at: FilePlace): FilePlace[] => {
      if ('columns' in at) {
        const inner = at.columns.flatMap(column)
        return inner.length > 0 ? [{ columns: inner, height: at.height }] : []
      }
      return tabs(('tabs' in at ? at.tabs : [at]).flatMap(written), at.height)
    }
    const column = ({ width, panels }: FileColumn): FileColumn[] => {
      const places = panels.flatMap(place)
      return places.length > 0 ? [{ ...(width && { width }), panels: places }] : []
    }
    // The columns, each with the slots that are in it, to put the others next to their places.
    const columns = this.#layout.flatMap((one) =>
      column(one).map((made) => ({ made, ids: new Set(panelsIn([made]).map(({ id }) => id)) })),
    )
    const placed = new Set(columns.flatMap(({ ids }) => [...ids]))
    let beside = sides && columns.find(({ ids }) => sides.ids.beside.some((id) => ids.has(id)))
    for (const slot of others) {
      if (placed.has(slot.keptAs as string)) continue
      const panel = write(slot)
      const own: (typeof columns)[number] = { made: { panels: [panel] }, ids: new Set([panel.id]) }
      if (sides && slot === sides.talks) {
        columns.splice(beside ? columns.indexOf(beside) : columns.length, 0, own)
        continue
      }
      if (sides) {
        if (beside) {
          const { panels } = beside.made
          const tabs = [...panelsIn([beside.made]), panel]
          beside.made.panels = [{ tabs, height: panels[0]?.height ?? 1 }]
          beside.ids.add(panel.id)
        } else {
          columns.push(own)
          beside = own
        }
        continue
      }
      if (this.#flows && columns.length > 0) {
        const few = Math.min(...columns.map(({ made }) => made.panels.length))
        const into = columns.find(({ made }) => made.panels.length === few) ?? own
        into.made.panels.push(panel)
        into.ids.add(panel.id)
        continue
      }
      const from = slot.from === undefined ? undefined : this.#idOf(slot.from)
      const at = columns.findIndex(({ ids }) => from !== undefined && ids.has(from))
      columns.splice(at < 0 ? columns.length : at + 1, 0, own)
    }
    // What was opened stays now, so the columns are written as wide as one sees them.
    if (sides && others.some((slot) => sides.beside.includes(slot))) {
      const lists = [...sides.ids.lists, ...sides.lists.map(key)]
      for (const { made, ids } of columns)
        made.width = lists.some((id) => id && ids.has(id)) ? 20 : 40
    }
    const opened = this.slots.flatMap((slot) => {
      const id = key(slot)
      const runs = Object.keys(slot.tool.commands ?? {}).length > 0
      return id && runs && !waits(slot, this.wiring) ? [id] : []
    })
    return {
      columns: columns.map(({ made }) => made),
      phone: this.ordered().flatMap((slot) => key(slot) ?? []),
      opened,
    }
  }

  #idOf(id: number | undefined) {
    const slot = this.slots.find((one) => one.id === id)
    return slot?.panel?.id ?? slot?.keptAs
  }

  /**
   * Shows the thing where the detail is, with a tab to go back, so that the list it was chosen in
   * stays in sight. One that was opened like this and not pinned shows the new one instead.
   */
  openOver(tool: Tool, shows?: Ref): number {
    const lists = this.sides()?.lists
    const host = this.ordered().findLast(
      (slot) =>
        slot.over === undefined &&
        !slot.tool.talks &&
        !lists?.includes(slot) &&
        Object.values(slot.inputs).some(
          (source) =>
            'follow' in source ||
            ('before' in source && !!source.before && 'follow' in source.before),
        ),
    )
    if (!host || this.#flows) return this.open(tool, shows)
    const known = this.slots.find(
      (slot) => slot.over === host.id && slot.moves && slot.tool.name === tool.name,
    )
    const name = Object.entries(tool.inputs).find(([, kind]) => kind === shows?.kind)?.[0]
    if (known) {
      const source = name ? known.inputs[name] : undefined
      if (name && shows && source) {
        known.inputs[name] = { pin: shows, before: 'pin' in source ? source.before : source }
      }
      return known.id
    }
    const id = this.open(tool, shows)
    const slot = this.slots.find((one) => one.id === id)
    if (slot) Object.assign(slot, { over: host.id, from: host.id, moves: true })
    return id
  }
}

const nothingToShow = (): Source => ({ pin: null, before: { pin: null } })

/** What the file says for an input. Its names are a stranger's, such as `constructor`. */
const saidFor = ({ panel }: Opened, name: string) =>
  panel && Object.hasOwn(panel.inputs, name) ? panel.inputs[name] : undefined

const whyClosed = (input: string, panel: string) =>
  `\`${input}\` follows \`${panel}\`, which you closed.`

/** Why an input shows nothing although its file names something. */
const whyNothing = (input: string, said: FileSource, kind: string) =>
  said.from === 'follow'
    ? `\`${input}\` follows \`${said.panel}.${said.name}\`, but \`${said.panel}\` selects no ${kind} with that name.`
    : `\`${input}\` is a ${kind}, and the product at the top isn’t one.`

/** The person's copy of a tool that comes with Flab, if it ever worked. */
export const copyOf = ({ name }: Tool, tools: readonly Tool[]) =>
  tools.find(
    (tool) =>
      tool.original && tool.version && tool.from !== 'flab' && nameIn(tool.name) === nameIn(name),
  )

export const isSameSource = (a: Source, b: Source) =>
  'follow' in a
    ? 'follow' in b && a.follow === b.follow
    : 'about' in a && 'about' in b && a.about === b.about
