/**
 * Connections: what Flab tells the person about them, and the looking that makes Flab ask them. See
 * `docs/decisions/0070-providers-and-connections.md`.
 */
import type { ActionResult, Ref, TicketConnection } from '@forkline/flab-tool'
import type { CommandQuestion, EditPlan, Problem } from './api.ts'

/** How one connection is now. See `About` in the core. */
export interface About extends TicketConnection {
  /** Its command runs now. */
  asking: boolean
  /** When its last whole answer came. */
  at?: string
  left_out: number
  /** The first of those that were left out, and why. */
  wrong?: { line: number; id?: string; message: string }[]
  notes?: string[]
  /** Something is needed that nobody has said. */
  set_up?: boolean
  problem?: string
  todo?: string
}

/** What is asked before a connection gets ids of tasks. See `IdsAsk` in the core. */
export interface IdsAsk {
  content: string
  count: number
  servers: string[]
  program: boolean
}

export interface Look {
  /** Another text whenever anything of this is different. */
  stamp: string
  connections: About[]
  /** The shared ones that the person turned off for themselves. */
  off?: { name: string; title: string }[]
}

export interface Setting {
  name: string
  title: string
  hint: string | null
  /** What to choose and why, in a sentence or two. */
  advice?: string
  optional: boolean
  /** Few need it, so the form has it behind “More options”. */
  more?: boolean
  /** The only values. The first is the usual one. */
  choices: string[]
  /** It is about the person, so it is never written into the shared file. */
  yours: boolean
  /** The setting names a file with a token. */
  secret?: { looking?: boolean }
}

/** What one file of a connection says. */
export interface Side {
  uses: string
  title: string | null
  off: boolean
  settings: Record<string, string>
}

export interface Connector {
  name: string
  title: string
  /** Missing for one that comes with Flab. */
  folder: string | null
  settings: Setting[]
  /** What most people want from it: values that go together, under a title. */
  offers?: { title: string; settings: Record<string, string> }[]
  /** What it can give, such as `flab/ticket`. */
  kinds: string[]
  /** Those that it starts. */
  programs: Program[]
  problems: Problem[]
}

/** A program that a connector starts, as `runs` in its `extension.yaml` names it. */
export interface Program {
  name: string
  /** Where it is. `null` if it isn't on this computer. */
  path: string | null
  /** The connector's words on how to get it and sign in. */
  install: string
}

/** A connection, with both of its files. */
export interface Known {
  name: string
  /** The shared file, or else the person's own. */
  file: string
  /** Stands for the text of both files. */
  base: string | null
  /** Something of the person's could go into the shared file. */
  can_share?: boolean
  /** There is a shared file, readable or not. */
  in_file: boolean
  title: string
  uses?: string
  /** What counts: theirs, otherwise the file's, otherwise the usual one. */
  settings?: Record<string, string>
  /** What the shared file says, if there is one. */
  shared: Side | null
  /** What the person's own file says, if there is one. */
  mine: Side | null
  /** What is needed and nobody has said. */
  lacks?: string[]
  /** The person turned the shared one off. */
  off?: boolean
  /** The shared file that theirs was laid over is gone. */
  gone?: boolean
  /** Theirs is for another connector than the file uses, so it isn't laid over. */
  other?: boolean
  allowed: boolean
  /** Whether a person has to allow it at all. */
  asks?: boolean
  /** It may get the ids of tasks: of every conversation, or of so many. */
  ids?: 'always' | number
  /** What the person should know although it works, such as that a token is short. */
  warnings?: string[]
  problems: Problem[]
}

/** What a person can set up, and what is there already. */
export interface SetUp {
  connections: Known[]
  connectors: Connector[]
  /** Whether there is a Flab repository, so that there is a shared file. */
  has_file: boolean
  /** Why nothing can be written into it right now. */
  blocked: string | null
}

/** What a connection should be. */
export interface NewConnection {
  /** Nothing removes it. */
  connection: {
    uses: string
    title?: string
    /** Those that aren't named stay as they are. */
    settings: Record<string, string>
    /** These go back to what the shared file says. */
    reset?: string[]
  } | null
  /** Stands for the files that the person saw. */
  base: string | null
  /** The `content` of the question that the form showed. Saving allows only that. */
  saw?: string
}

/** What saving a connection would allow. */
export interface WouldAllow {
  /** Nothing if it needs no yes, or if Flab asks after saving. */
  question: CommandQuestion | null
  /** Somebody else changed what the person had allowed. */
  asks_after: boolean
}

export type Saved =
  | { result: 'plan'; plan: EditPlan; warnings: string[] }
  | { result: 'done'; commit: string }
  | { result: 'kept' }

/** Turning a shared one off or on, or keeping theirs when it is gone. */
export interface Mine {
  do: 'off' | 'on' | 'keep'
  base: string | null
}

/** Which of their values go into the shared file too. */
export interface Share {
  ticks: string[]
  base: string | null
}

export interface Connections {
  /** With the stamp of an earlier look, it waits a little for news. `again` asks the trackers. */
  look(seen: string | undefined, again: boolean): Promise<Look>
  /** What the person has to see before Flab asks this one. Nothing if they allowed it. */
  question(name: string): Promise<CommandQuestion | null>
  allow(name: string, question: CommandQuestion): Promise<ActionResult>
  withdraw(name: string): Promise<ActionResult>
  /** Lets it have the ids of tasks of one conversation, or without one of all. */
  allowIds(name: string, content: string, conversation?: string): Promise<ActionResult>
  withdrawIds(name: string): Promise<ActionResult>
  all(): Promise<SetUp>
  /** Whether a look has listed this conversation, or somebody has opened it. It asks nothing there. */
  listed(ref: Ref): Promise<boolean>
  /** Writes nothing. Fails with why it can't be saved like this. */
  wouldAllow(name: string, wanted: NewConnection): Promise<WouldAllow>
  save(name: string, wanted: NewConnection, agree?: string): Promise<Saved>
  mine(name: string, what: Mine): Promise<void>
  share(name: string, share: Share, agree?: string): Promise<Saved>
}

/** What somebody who looks gets. `problem` is why there is nothing newer. */
type Show = (look: Look | undefined, problem?: unknown) => void

export interface Looking {
  /** Flab asks the connections until the returned function is called. */
  start(show: Show): () => void
  /** Something can be different. */
  soon(): void
  /** The person wants all of them asked again. */
  again(): void
}

/** Flab forgets the tickets two minutes after the last look. */
const pause = 20_000
/** The first tickets of a slow provider come in parts, and nobody needs every one of them. */
const atLeast = 300

/** One loop for the whole page, however many tools show tickets. */
export function createLooking(connections: Connections, onNews: () => void): Looking {
  const shows = new Set<Show>()
  let last: Look | undefined
  let isRunning = false
  let isSoon = false
  let isAgain = false
  let wake = () => {}

  const wait = (time: number) =>
    new Promise<void>((resolve) => {
      const timer = setTimeout(resolve, time)
      wake = () => {
        clearTimeout(timer)
        resolve()
      }
    })

  async function run() {
    isRunning = true
    while (shows.size > 0) {
      const again = isAgain
      isAgain = false
      isSoon = false
      let isWaiting = false
      try {
        const look = await connections.look(last?.stamp, again)
        isWaiting = look.connections.some(({ asking }) => asking)
        const isNew = look.stamp !== last?.stamp
        last = look
        if (isNew) onNews()
        for (const show of shows) show(look)
      } catch (problem) {
        for (const show of shows) show(last, problem)
      }
      if (isAgain || isSoon) continue
      await wait(isWaiting ? atLeast : pause)
    }
    isRunning = false
  }

  function soon() {
    isSoon = true
    wake()
  }

  return {
    start(show) {
      shows.add(show)
      if (last) show(last)
      if (isRunning) soon()
      else void run()
      return () => {
        shows.delete(show)
        if (shows.size === 0) wake()
      }
    },
    soon,
    again() {
      isAgain = true
      wake()
    },
  }
}
