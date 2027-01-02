/**
 * The terminals of a conversation, as this page knows them. All of it stays on Flab's page, and no
 * tool is told any of it. See `docs/decisions/0110-a-terminal-is-a-part-of-flab.md`.
 */
import type { StillRunning, Talks, Terminal, TerminalPiece, TerminalSize } from './source.ts'
import { whyNot } from './terminal-line.ts'

/** In which conversations they are open. A reload of this window keeps it, and another one begins anew. */
const openKey = 'terminals'
const mostKept = 50

function openIn(): string[] {
  try {
    const kept: unknown = JSON.parse(sessionStorage.getItem(openKey) ?? '[]')
    return Array.isArray(kept) ? kept.filter((id) => typeof id === 'string') : []
  } catch {
    return []
  }
}

export class Terminals {
  /** The oldest first. */
  list = $state.raw<Terminal[]>([])
  most = $state(8)
  /** The one of the list that is in front. */
  shown = $state<string>()
  isOpen = $state(false)
  /** Until a new one has its screen, its place in the list brings it no other one. */
  isOpening = $state(false)
  /** How often somebody asked for the terminal. Each time it gets the keyboard. */
  calls = $state(0)
  /** How often somebody put it away. Then the keyboard goes back to the message. */
  leaves = $state(0)
  problem = $state<string>()
  /** What goes on after its terminal was closed, until the person has read it. */
  still = $state.raw<StillRunning[]>([])
  readonly conversation: string
  readonly #talks: Talks
  #turn = 0
  #first: Promise<void> | undefined

  constructor(talks: Talks, conversation: string) {
    this.#talks = talks
    this.conversation = conversation
    this.isOpen = openIn().includes(conversation)
  }

  /** Another window can have opened or closed one. */
  async read() {
    const mine = ++this.#turn
    const here = await this.#talks.terminals(this.conversation).catch(() => undefined)
    // Without an answer, what is known stays.
    if (!here || mine !== this.#turn) return
    this.most = here.most
    const isNone = this.list.length === 0 && this.calls > 0
    this.#set(here.terminals)
    // All were closed somewhere else, or Flab was started again. If there was none, one is coming.
    if (this.isOpen && here.terminals.length === 0 && !isNone) this.#open(false)
  }

  /** Once for the page. */
  ready() {
    this.#first ??= this.read()
    return this.#first
  }

  #set(list: Terminal[]) {
    this.list = list
    if (!list.some(({ id }) => id === this.shown)) this.shown = list.at(-1)?.id
  }

  #open(isOpen: boolean) {
    this.isOpen = isOpen
    const others = openIn().filter((id) => id !== this.conversation)
    const kept = isOpen ? [...others, this.conversation] : others
    sessionStorage.setItem(openKey, JSON.stringify(kept.slice(-mostKept)))
  }

  /** Brings it up, with a shell in it, or puts it out of sight, where the shell goes on. */
  toggle() {
    if (this.isOpen) return this.hide()
    this.problem = undefined
    this.still = []
    this.#open(true)
    this.calls++
  }

  hide() {
    this.#open(false)
    this.leaves++
  }

  /** `size` says how many letters there is room for. */
  async add(size: TerminalSize) {
    const done = await this.#talks.openTerminal(this.conversation, size)
    this.problem = whyNot(done)
    // Nobody knows whether it is there, so the list says it.
    if (done.result === 'unknown') void this.read()
    if (done.result !== 'done') return
    // What was asked for before this doesn't know of it.
    this.#turn++
    this.#set([...this.list.filter(({ id }) => id !== done.value.id), done.value])
    this.shown = done.value.id
    return done.value
  }

  /** As its program or another window changed it. */
  heard(id: string, { title, columns, rows, ended }: TerminalPiece) {
    const one = this.list.find((terminal) => terminal.id === id)
    if (!one) return
    const same = one.title === title && one.columns === columns && one.rows === rows
    if (same && Boolean(one.ended) === Boolean(ended)) return
    const now = { ...one, title, columns, rows, ...(ended && { ended }) }
    this.list = this.list.map((terminal) => (terminal.id === id ? now : terminal))
  }

  /** It is closed. The next one comes to the front, and without any, all of it goes out of sight. */
  drop(id: string) {
    this.#turn++
    const at = this.list.findIndex((terminal) => terminal.id === id)
    if (at === -1) return
    const list = this.list.toSpliced(at, 1)
    if (this.shown === id) this.shown = (list[at] ?? list.at(-1))?.id
    this.list = list
    if (list.length === 0) this.#open(false)
  }

  /** Ends its shell. What it left running goes on, and the person reads what that is. */
  async close(id: string) {
    const done = await this.#talks.closeTerminal(id)
    if (done.result === 'done') {
      this.problem = undefined
      this.still = done.value.running
      this.drop(id)
      return
    }
    // It may be closed already, which the list says.
    this.problem = whyNot(done)
    await this.read()
    if (!this.list.some((terminal) => terminal.id === id)) this.problem = undefined
  }
}

const all = new WeakMap<Talks, Map<string, Terminals>>()

/** The same for every panel of the page that shows this conversation. */
export function terminalsOf(talks: Talks, conversation: string) {
  const known = all.get(talks) ?? new Map<string, Terminals>()
  all.set(talks, known)
  const here = known.get(conversation) ?? new Terminals(talks, conversation)
  known.set(conversation, here)
  return here
}
