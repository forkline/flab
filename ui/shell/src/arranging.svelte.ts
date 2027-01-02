/**
 * Arranging a workspace: what is kept while a person does it, and each operation in words. Every
 * step is kept as yours, and the functions in `layout.ts` are the only ones that change a layout.
 * See `docs/decisions/0099-a-workspace-is-a-file.md`.
 */
import { type Arranging, type FileColumn, type FilePanel, Refusal, type Yours } from './api.ts'
import { forCore } from './arranged.ts'
import { type Board, type Opened, type Tool, titleOf } from './board.svelte.ts'
import {
  add,
  change,
  connect,
  type Direction,
  type Edge,
  edgeOf,
  followersOf,
  move,
  panelsIn,
  remove,
  resize,
  type Spot,
  sharesAt,
  shift,
  step,
  swap,
  whereIs,
} from './layout.ts'
import { nameIn } from './tools.ts'
import { quoted } from './visibly.ts'
import type { Workspace } from './workspaces.ts'

interface Snapshot {
  columns: FileColumn[]
  phone: string[]
  /** It is what the workspace is without anything of yours. */
  none: boolean
}

interface Session {
  base: string
  /** How it was before the person began. */
  before: Snapshot
  /** What this tab last made of it. Missing until something changed. */
  now?: Snapshot
  undo: Snapshot[]
  redo: Snapshot[]
  /** The turn that yours has when everything that was sent has arrived. */
  seen: number
  /** Panels, each with its tool, that a person said yes to. Undo doesn't take that back. */
  allowed: Set<string>
}

/** What a panel is called in the layout. */
export const idOf = (slot: Opened) => slot.panel?.id ?? slot.keptAs

export const slotOf = (board: Board, id: string) => board.slots.find((slot) => idOf(slot) === id)

export const nameOf = (board: Board, id: string) => {
  const slot = slotOf(board, id)
  return slot ? titleOf(slot) : id
}

/** The name of a panel in a sentence of Flab's. Its tool chose it, so it mustn't read as Flab's. */
const named = (board: Board, id: string) => quoted(nameOf(board, id))

/** What a panel follows, in words. */
export function followsWords(board: Board, slot: Opened): string {
  const all = Object.entries(slot.inputs)
    .filter(([name]) => !board.isQuiet(slot, name))
    .map(([, source]) => {
      if ('about' in source) return `follows the ${source.about} at the top`
      if ('pin' in source) return source.pin ? 'always shows the same' : 'shows nothing'
      const id = Number.parseInt(source.follow, 10)
      const on = board.slots.find((one) => one.id === id)
      return on ? `follows ${quoted(titleOf(on))}` : 'shows nothing'
    })
  return all.length > 0 ? [...new Set(all)].join(', ') : 'follows nothing'
}

const howFor = (board: Board, workspace: Workspace) => ({
  flat: workspace.layout?.flows === true,
  /** A panel that stays out while empty isn't there to go past. */
  seen: (id: string) => slotOf(board, id) !== undefined,
})

/** The parts of an operation: the board that shows it, and the workspace that it is. */
export interface Here {
  board: Board
  workspace: Workspace
}

export const stepsOfUndo = 50
/** Nothing counts so long after it moved, so that a second press doesn't meet another button. */
const settles = 500

export class Arranger {
  /** The workspace that is being arranged. */
  on = $state<string>()
  /** What happened last, for the eye and for a screen reader. */
  said = $state('')
  /** Whether the lines from who selects to who follows are drawn. */
  lines = $state(false)
  /** Something moved a moment ago. */
  settling = $state(false)
  #sessions = $state.raw<Record<string, Session>>({})
  #timer: ReturnType<typeof setTimeout> | undefined
  /**
   * What Flab hasn't taken yet of each workspace, in the order in which it was made. It stays until
   * Flab has it, so that nothing is lost while Flab doesn't answer.
   */
  #unsent: Record<string, Arranging[]> = {}
  /** The workspaces whose steps are on their way, one after the other. */
  #sending = new Set<string>()
  readonly #send: (workspace: string, change: Arranging) => Promise<void>
  /** Shows the workspaces again, with what this tab has of yours. */
  readonly #show: () => void
  readonly #tell: (text: string) => void

  constructor(
    send: (workspace: string, change: Arranging) => Promise<void>,
    show: () => void,
    tell: (text: string) => void,
  ) {
    this.#send = send
    this.#show = show
    this.#tell = tell
  }

  /**
   * What is yours, as this tab has it while it arranges, or until the core has said what it was
   * sent. What another tab arranged comes first, and this one stops.
   */
  yoursFor(name: string, server: Yours | undefined): Yours | undefined {
    const session = this.#sessions[name]
    if (!session) return server
    const turn = server?.turn ?? 0
    if (turn > session.seen) {
      if (this.on === name) this.#tell(anotherTab)
      this.#drop(name)
      return server
    }
    const { now } = session
    if (!now || (this.on !== name && turn === session.seen)) return server
    return {
      name,
      // What the core will have once it has all, so that "Keep" and the rest name it too.
      turn: session.seen,
      base: session.base,
      before: true,
      ...(!now.none && { columns: now.columns, phone: now.phone }),
    }
  }

  start({ board, workspace }: Here) {
    const base = workspace.yours?.columns ? workspace.yours.base : workspace.base?.revision
    if (base === undefined) return
    board.closeWeb()
    const { columns, phone, opened } = board.arrangement()
    const isKept = board.changed
    const before = { columns, phone, none: !workspace.yours?.columns && !isKept }
    const tools = new Map(panelsIn(columns).map((panel) => [panel.id, panel.tool]))
    const session: Session = {
      base,
      before,
      undo: [],
      redo: [],
      seen: workspace.yours?.turn ?? 0,
      allowed: new Set(opened.map((id) => `${id} ${tools.get(id)}`)),
    }
    // Flab may not have said yet what the last time of arranging sent it. Until it has, this tab goes
    // on with that, and not with what Flab said before.
    const last = this.#sessions[workspace.id]
    if (last?.now && last.seen === session.seen) session.now = last.now
    this.#sessions = { ...this.#sessions, [workspace.id]: session }
    this.on = workspace.id
    this.said = 'Arranging.'
    // What is there for now is kept, so that what you see is what you arrange.
    if (isKept) this.#commit(workspace.id, session, before)
  }

  /** Whether Flab hasn't taken something yet. Leaving the page now would lose it. */
  isUnsent = () => Object.keys(this.#unsent).length > 0

  /** Sends again what Flab hasn't taken yet. */
  again() {
    for (const name of Object.keys(this.#unsent)) void this.#pass(name)
  }

  done() {
    this.again()
    this.on = undefined
    this.lines = false
    this.said = ''
    this.#show()
  }

  canUndo = (id: string) => (this.#sessions[id]?.undo.length ?? 0) > 0
  canRedo = (id: string) => (this.#sessions[id]?.redo.length ?? 0) > 0

  /** Whether it is still as this tab arranged it, and was otherwise before. */
  canPutBack(workspace: Workspace) {
    const session = this.#sessions[workspace.id]
    if (!session?.now || (this.on !== workspace.id && workspace.yours?.turn !== session.seen)) {
      return false
    }
    return !isSame(session.now, session.before)
  }

  #current(here: Here, session: Session): Snapshot {
    const { columns, phone } = here.board.arrangement()
    return { columns, phone, none: session.now?.none ?? session.before.none }
  }

  /** One step: what `make` gives is kept, and the one before it can be had back. */
  #act(here: Here, make: (now: Snapshot) => Partial<Snapshot> | undefined, words: () => string) {
    const session = this.#sessions[here.workspace.id]
    if (!session) return false
    const now = this.#current(here, session)
    const made = make(now)
    if (!made) return false
    const next = { ...now, none: false, ...made }
    if (isSame(next, { ...now, none: next.none })) return false
    session.undo = [...session.undo, now].slice(-stepsOfUndo)
    session.redo = []
    this.#commit(here.workspace.id, session, next)
    this.said = words()
    return true
  }

  #commit(name: string, session: Session, next: Snapshot) {
    const opened: string[] = []
    const marked = (panel: FilePanel) => {
      const isAllowed = session.allowed.has(`${panel.id} ${panel.tool}`)
      if (isAllowed) opened.push(panel.id)
      panel.opened = isAllowed
    }
    const columns = JSON.parse(JSON.stringify(next.columns)) as FileColumn[]
    for (const panel of panelsIn(columns)) marked(panel)
    session.now = { ...next, columns }
    const change: Arranging = {
      seen: session.seen,
      opened,
      ...(!next.none && {
        to: { base: session.base, columns: forCore(columns), phone: next.phone },
      }),
    }
    session.seen++
    this.#unsent[name] ??= []
    this.#unsent[name].push(change)
    void this.#pass(name)
    this.#sessions = { ...this.#sessions }
    this.settling = true
    clearTimeout(this.#timer)
    this.#timer = setTimeout(() => {
      this.settling = false
    }, settles)
    this.#show()
  }

  async #pass(name: string) {
    if (this.#sending.has(name)) return
    this.#sending.add(name)
    for (;;) {
      const queue = this.#unsent[name]
      const [change] = queue ?? []
      if (!queue || !change) break
      try {
        await this.#send(name, change)
      } catch (error) {
        // It was given up while it was on its way.
        if (this.#unsent[name] !== queue) continue
        const status = error instanceof Refusal ? error.status : undefined
        const why = error instanceof Error ? error.message : ''
        // Flab never takes these: another tab was first, the workspace is gone, or this is more than
        // one keeps.
        if (status === 409 || status === 404 || status === 400) {
          this.#tell(status === 409 ? anotherTab : `Flab couldn’t keep your arrangement. ${why}`)
          this.#drop(name)
          this.#show()
          continue
        }
        this.#tell(`Flab couldn’t keep your arrangement yet. ${why} ${stillHere}`)
        break
      }
      queue.shift()
      if (queue.length === 0 && this.#unsent[name] === queue) delete this.#unsent[name]
    }
    this.#sending.delete(name)
  }

  #drop(name: string) {
    delete this.#unsent[name]
    const { [name]: _, ...others } = this.#sessions
    this.#sessions = others
    if (this.on === name) {
      this.on = undefined
      this.lines = false
    }
  }

  undo(here: Here) {
    this.#turn(here, 'undo', 'redo', 'Undone.', 'There is nothing to undo.')
  }

  redo(here: Here) {
    this.#turn(here, 'redo', 'undo', 'Done again.', 'There is nothing to redo.')
  }

  #turn(here: Here, from: 'undo' | 'redo', to: 'undo' | 'redo', words: string, none: string) {
    const session = this.#sessions[here.workspace.id]
    const next = session?.[from].at(-1)
    if (!session || !next) {
      this.said = none
      return
    }
    session[to] = [...session[to], this.#current(here, session)].slice(-stepsOfUndo)
    session[from] = session[from].slice(0, -1)
    this.#commit(here.workspace.id, session, next)
    this.said = words
  }

  /** Back to how it was before the person began, which is a step like any other. */
  putBack(here: Here) {
    const session = this.#sessions[here.workspace.id]
    if (!session?.now || isSame(session.now, session.before)) return
    session.undo = [...session.undo, this.#current(here, session)].slice(-stepsOfUndo)
    session.redo = []
    this.#commit(here.workspace.id, session, session.before)
    this.said = 'Put back as it was before you began.'
  }

  #where(here: Here, id: string) {
    const { board, workspace } = here
    const { columns } = board.arrangement()
    return whereIs(columns, id, (other) => named(board, other), howFor(board, workspace))
  }

  #moved(here: Here, id: string) {
    return () => `${named(here.board, id)} is now in ${this.#where(here, id)}.`
  }

  step(here: Here, id: string, direction: Direction) {
    const how = howFor(here.board, here.workspace)
    const done = this.#act(
      here,
      ({ columns }) => ({ columns: step(columns, id, direction, how) }),
      this.#moved(here, id),
    )
    if (!done) this.said = `${named(here.board, id)} can’t go further ${direction}.`
  }

  move(here: Here, id: string, spot: Spot) {
    const how = howFor(here.board, here.workspace)
    const done = this.#act(
      here,
      ({ columns }) => ({ columns: move(columns, id, spot, how) }),
      this.#moved(here, id),
    )
    if (!done) this.said = `${named(here.board, id)} is there already.`
  }

  swap(here: Here, id: string, other: string) {
    const { board } = here
    this.#act(
      here,
      ({ columns }) => ({ columns: swap(columns, id, other) }),
      () => `${named(board, id)} and ${named(board, other)} have changed places.`,
    )
  }

  /** The line that this moves, or nothing where there is none. */
  edge(here: Here, id: string, axis: Edge['axis']) {
    return edgeOf(here.board.arrangement().columns, id, axis, howFor(here.board, here.workspace))
  }

  /** A panel grows or gets smaller by so many parts of 100. */
  grow(
    here: Here,
    id: string,
    axis: Edge['axis'],
    by: number,
    sizesAt: (edge: Edge, columns: FileColumn[]) => number[],
  ) {
    const { board, workspace } = here
    const name = named(board, id)
    if (axis === 'height' && workspace.layout?.flows) {
      this.said = 'On this page a panel is as high as what it shows.'
      return
    }
    const found = this.edge(here, id, axis)
    if (!found) {
      this.said = `There is nothing ${axis === 'width' ? 'beside' : 'above or below'} ${name} to share with.`
      return
    }
    const { edge, sign } = found
    const done = this.resize(here, edge, by * sign, sizesAt, () => {
      const { all, next } = sharesAt(board.arrangement().columns, edge)
      const share = all[sign === 1 ? edge.index : next] as number
      return `${name} has ${share}% of the ${axis} now.`
    })
    if (!done) this.said = `${name} can’t get ${by > 0 ? 'larger' : 'smaller'}.`
  }

  /** Moves a line between two panels or columns. */
  resize(
    here: Here,
    edge: Edge,
    by: number,
    sizesAt: (edge: Edge, columns: FileColumn[]) => number[],
    words: () => string = () => 'Resized.',
  ) {
    const how = howFor(here.board, here.workspace)
    return this.#act(
      here,
      ({ columns }) => ({
        columns: resize(columns, edge, by, { ...how, sizes: sizesAt(edge, columns) }),
      }),
      words,
    )
  }

  /**
   * An id that no panel had while arranging, so that undo never mistakes one for another. And none
   * that has settings of yours: they are of a panel that was removed, and wait for it to come back.
   */
  #idFor(here: Here, session: Session, now: Snapshot, tool: string) {
    const all = [now, session.before, ...session.undo, ...session.redo]
    const taken = new Set([
      ...all.flatMap(({ columns }) => panelsIn(columns).map(({ id }) => id)),
      ...Object.keys(here.workspace.settings ?? {}),
    ])
    const name = nameIn(tool)
    let id = name
    for (let n = 2; taken.has(id); n++) id = `${name}-${n}`
    return id
  }

  /** Puts a tool into the workspace. Gives back the id of its panel. */
  add(here: Here, tool: Tool, spot: Spot) {
    const session = this.#sessions[here.workspace.id]
    if (!session) return
    const how = howFor(here.board, here.workspace)
    let id = ''
    this.#act(
      here,
      (now) => {
        id = this.#idFor(here, session, now, tool.name)
        session.allowed.add(`${id} ${tool.name}`)
        const inputs = here.board.saidWhenAdded(tool)
        const panel = { id, tool: tool.name, height: 1, inputs, key: '', opened: true }
        return {
          columns: add(now.columns, panel, spot, how),
          phone: [...now.phone, id],
        }
      },
      () => `${quoted(tool.title)} was added, in ${this.#where(here, id)}.`,
    )
    return id
  }

  /** Puts another tool into the place of a panel. */
  change(here: Here, id: string, tool: Tool) {
    const session = this.#sessions[here.workspace.id]
    const slot = slotOf(here.board, id)
    if (!session || !slot) return
    const before = quoted(titleOf(slot))
    session.allowed.add(`${id} ${tool.name}`)
    const inputs = here.board.saidWhenAdded(tool, slot)
    const selects = Object.entries(tool.selects).flatMap(([name, kind]) =>
      slot.tool.selects[name] === kind ? [name] : [],
    )
    this.#act(
      here,
      ({ columns }) => ({ columns: change(columns, id, { tool: tool.name, inputs, selects }) }),
      () => `${quoted(tool.title)} is in the place of ${before} now.`,
    )
  }

  /** Who follows this panel, in words for the person who is about to leave it out. */
  followers(here: Here, id: string) {
    const all = followersOf(here.board.arrangement().columns, id)
    return [...new Set(all.map((one) => nameOf(here.board, one.id)))]
  }

  remove(here: Here, id: string) {
    const name = named(here.board, id)
    const followers = this.followers(here, id).map(quoted)
    this.#act(
      here,
      ({ columns, phone }) => ({
        columns: remove(columns, id),
        phone: phone.filter((one) => one !== id),
      }),
      () => {
        const also = followers.length > 0 ? ` ${followers.join(' and ')} shows nothing now.` : ''
        return `${name} was removed.${also} Undo brings it back.`
      },
    )
  }

  /** What an input of a panel shows. */
  connect(here: Here, id: string, input: string, source: Parameters<Board['said']>[0]) {
    const said = here.board.said(source)
    this.#act(
      here,
      ({ columns }) => ({ columns: connect(columns, id, input, said) }),
      () => `What ${named(here.board, id)} follows has changed.`,
    )
  }

  /** On a phone, one up or down in the list. The large screen stays as it is. */
  shift(here: Here, id: string, by: -1 | 1) {
    const how = howFor(here.board, here.workspace)
    const name = named(here.board, id)
    const done = this.#act(
      here,
      ({ phone }) => ({ phone: shift(phone, id, by, how) }),
      () => {
        const seen = this.#current(here, this.#sessions[here.workspace.id] as Session).phone
        const shown = seen.filter(how.seen)
        return `${name} is now ${shown.indexOf(id) + 1} of ${shown.length} on a phone.`
      },
    )
    if (!done) this.said = `${name} is at the ${by < 0 ? 'top' : 'end'} already.`
  }

  /** Takes in what was opened while arranging, as a part of the layout. */
  takeIn(here: Here) {
    const session = this.#sessions[here.workspace.id]
    const added = here.board.slots.filter((slot) => !idOf(slot))
    if (!session || added.length === 0) return
    const now = this.#current(here, session)
    session.undo = [...session.undo, session.now ?? session.before].slice(-stepsOfUndo)
    session.redo = []
    this.#commit(here.workspace.id, session, { ...now, none: false })
    this.said = added
      .map(
        (slot) => `${quoted(titleOf(slot))} was added, in ${this.#where(here, idOf(slot) ?? '')}.`,
      )
      .join(' ')
  }
}

const anotherTab = 'Another tab arranged this workspace first. You see its arrangement.'
const stillHere =
  'It is still in this tab, so leave it open. Flab gets it when it answers again, or with your next change.'

/** By what a person arranged, and not by what only Flab's page needs. */
const isSame = (a: Snapshot, b: Snapshot) => written(a) === written(b)
const written = ({ columns, phone, none }: Snapshot) =>
  JSON.stringify([none, phone, forCore(columns)], (key, value) =>
    key === 'key' || key === 'opened' ? undefined : value,
  )
