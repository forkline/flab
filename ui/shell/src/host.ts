import type {
  AddedActionResult,
  Agent,
  Asker,
  AutomationSource,
  CommandResult,
  ConnectionAgents,
  Conversation,
  EntryPart,
  KindDescription,
  Published,
  Query,
  QueryAnswer,
  Ref,
  Sending,
  WaitingComment,
} from '@forkline/flab-tool'
import {
  type ActionValues,
  type Bound,
  type FromShell,
  type FromTool,
  type Manifest,
  noInput,
  type Part,
  pressed,
  type Request,
  type Settings,
  type Start,
  type Theme,
} from '@forkline/flab-tool/protocol'
import { type ActionAsks, type FlabApi, type Reader, Refusal } from './api.ts'
import { withKeyboard } from './frames.ts'
import { createGate } from './gate.ts'
import { parseMessage } from './messages.ts'
import { createPresses } from './press.ts'
import { copyOf } from './preview-copy.ts'
import { isActivated, isNewPress, isPressedIn, notePresses, takePress } from './preview-keyboard.ts'
import { needsPress } from './rights.ts'
import { inOrder } from './shared.ts'
import { isDecided, isIn } from './talk/keyboard.ts'
import { isThere } from './talk/there.ts'
import { act as askFlab } from './tool-commands.svelte.ts'

/** `stuck` can recover by itself. `stopped` can't: the frame has to go. */
export type Status = 'starting' | 'ready' | 'stuck' | 'stopped'

const heartbeat = 1_000
/** How long a tool has to show that it is still there, after its frame loaded again. */
const longestAnswer = 2_000
const beatsUntilStuck = 3
const maxMessagesPerBeat = 5_000
/**
 * What a tool reads is asked for again each time that something changes, so there is an end to it,
 * over all its inputs together. The tools of this repository that read most have about 100, one for
 * each run.
 */
const mostReads = 500
/** Each of them asks again at every word that a conversation gets. */
const mostFollowed = 20
/** Also with older bindings. The browser has few connections, and the rest of the page needs them too. */
const mostUnanswered = 1_000
/**
 * Of those, so many are with Flab at a time, and the others wait for their turn. So whatever a tool
 * asks for, and however often, the rest of the page gets its own answers in between.
 */
const mostAsked = 20
/** Each of them is kept on the disk. */
const maxWritesPerMinute = 1_000
/** Of addresses. Then it begins anew, with what the tool reads next. */
const mostGiven = 20_000
/** The fields of a ticket that are notes of the person, so they're of `flab/work`. */
const ofWork = [
  'work',
  'next_step',
  'waiting_for',
  'look_again',
  'agents',
  'worked_by',
  'checked_here',
  'checked_here_run',
]

/**
 * What the page has a part in, whichever tool wants it: a question about what can't be undone, a form
 * of Flab's in which only the person can say yes, or a look at whether it is what it says.
 */
const goesThroughPage = [
  'flab/branch.check',
  'flab/conversation.aside',
  'flab/conversation.back',
  'flab/conversation.comment',
  'flab/conversation.draft',
  'flab/conversation.start',
  'flab/conversation.stop_agent',
  'flab/factory.save',
  'flab/note.confirm',
  'flab/note.edit',
  'flab/panel.make',
  'flab/run.cancel',
  'flab/run.start',
  'flab/work.attach',
  'flab/work.create',
  'flab/work.link',
  'flab/work.notes',
]
/** These put something at the field of a conversation, or go to another place in it. */
const ofField = [
  'flab/conversation.aside',
  'flab/conversation.back',
  'flab/conversation.comment',
  'flab/conversation.draft',
]
/** These are about a conversation, which the tool has to read. */
const needsConversation = [...ofField, 'flab/conversation.stop_agent']
/** The one thing that Flab asks about, for every tool: nothing brings back the work that ends. */
export const asksFirst = 'flab/run.cancel'

/**
 * What each thing that a tool can ask for does in a preview, where code runs that nobody has read:
 *
 * - `happens`: as in any panel. It reads, or it is about the frame itself.
 * - `inside`: in a copy that only this preview sees, and that goes with it.
 * - `press`: only right after the person pressed something in the preview. Otherwise nothing comes
 *   of it.
 * - `line`: not at all. A line of Flab's says what it would do, with a button that does it.
 *
 * Whatever isn't here is refused. See
 * `docs/decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything`.
 */
export const inPreview = {
  // About the frame
  alive: 'happens',
  failed: 'happens',
  finds: 'happens',
  got: 'happens',
  height: 'happens',
  pointed: 'happens',
  stop: 'happens',
  // Reading, with the rights of its file
  changes: 'happens',
  describe: 'happens',
  entries: 'happens',
  events: 'happens',
  follow: 'happens',
  history: 'happens',
  list: 'happens',
  load: 'happens',
  notes: 'happens',
  // `perform` has the rest: only Flab's own tool gets one, and that is never in a preview.
  picture: 'happens',
  query: 'happens',
  read: 'happens',
  // It waits for a yes, once for all that the conversation or the run of the preview makes.
  run: 'happens',
  // Writing
  change: 'inside',
  create: 'inside',
  publish: 'inside',
  remove: 'inside',
  save: 'inside',
  // Going somewhere in Flab, and other panels
  choose: 'press',
  commands: 'press',
  'goes-on': 'press',
  'new-work': 'press',
  terminal: 'press',
  select: 'press',
  show: 'press',
  // What can't be taken back, or leaves Flab
  act: 'line',
  open: 'line',
} as const satisfies Record<FromTool['type'], 'happens' | 'inside' | 'press' | 'line'>

/**
 * What a tool hears about something elsewhere that it can't point at. The same words for each
 * reason, also in the page, which looks up a ticket.
 */
export const outOfReach = (right: string) =>
  `Either no look at a connection has listed this, or “reads” in extension.yaml doesn’t have ${right}.`

/** What a tool hears when it asks to have something checked here that Flab doesn't check for it. */
export const notCheckedHere =
  'Flab can’t check this here. Either it isn’t an open pull request, or “reads” in extension.yaml doesn’t have flab/ticket.'

/** Missing for what has no rule. */
export const ruleOf = (type: string) =>
  Object.hasOwn(inPreview, type) ? inPreview[type as keyof typeof inPreview] : undefined

/** What goes with a question, below words of Flab's. */
export interface More {
  label: string
  /** Shown in full and as it is. */
  text?: string
  /** Each has a box of its own, so that none can look like two. */
  values?: { name?: string; value: string }[]
}

/** What a tool gives to a command or an action. */
export function valuesOf(values: ActionValues = {}): More | undefined {
  const all = Object.entries(values).map(([name, value]) => ({ name, value: String(value) }))
  return all.length ? { label: 'With these values:', values: all } : undefined
}

/** What a preview would do, for the line that asks whether it may. */
export interface Would {
  /** Goes on after "It would". */
  would: string
  /** What the person has to know first. */
  text?: string | undefined
  /** Shown in full and as it is, such as a question or an address. */
  exactly?: string | undefined
  more?: More | undefined
  /** The words on the button that does it. Without them, there is only a way back. */
  yes?: string | undefined
  /** Done in the press on that button itself, such as opening a window. */
  press?: (() => void) | undefined
  no?: string | undefined
}

/** True if the person pressed the button that does it. */
export type Hold = (what: Would) => Promise<boolean>

interface Options {
  manifest: Manifest
  api: FlabApi
  theme: Theme
  inputs: Record<string, Ref | null>
  /** The values of its settings. Without them, what the tool itself says. */
  settings?: Settings | undefined
  /** What is selected in the name of this tool when it opens. */
  selections?: Record<string, Ref | null>
  /** The panel gets as high as what the tool shows. */
  onHeight?: ((height: number) => void) | undefined
  /** The preview is of a tool that nobody has yet. */
  isNew?: boolean
  /** It is a preview, and {@link inPreview} says what it can do. The line is in its panel. */
  hold?: ((what: Would, wasPressed: boolean | 'perhaps') => Promise<boolean>) | undefined
  onStatus(status: Status, reason?: string): void
  onSelect(name: string, ref: Ref | null): void
  /** Selects in the tool that this input follows. False if it follows none. */
  onChoose?(input: string, ref: Ref | null): boolean
  /** The user pressed the keys for the command palette inside the tool. */
  onCommands(): void
  /** The same for a new work item. */
  onNewWork(below?: Ref): void
  /** Missing for a tool that may not ask for it, which is every one that isn't Flab's own. */
  onTerminal?: (() => void) | undefined
  /** The keys for a new conversation, pressed in the tool. */
  onNewTalk?: (() => void) | undefined
  /** The tool wants to go to where Flab shows this. True if it did. */
  onShow(ref: Ref): Promise<boolean>
  /**
   * Asks the person if that's needed. Gives back why it doesn't happen, or how it can go on. `isSure`:
   * they pressed something in the tool for it.
   */
  onConfirm(
    action: string,
    target: Ref,
    values: ActionValues | undefined,
    hold: Hold | undefined,
    isSure: boolean,
  ): Promise<Consent>
  /** The command of an action isn't allowed yet. True if the person allows it now. */
  onAllow(asks: ActionAsks, agreed: boolean): Promise<boolean>
  /** How some tool describes a kind. */
  describe(kind: string): KindDescription | undefined
  /** Nothing in the tool caught this error. The words are the tool's. */
  onFailed(message: string, stack: string): void
  /**
   * Runs a command that the tool names, after asking the person if needed. The signal ends it. With
   * `onText`, that gets what the command prints, and the command waits until the tool took it.
   */
  onRun(
    command: string,
    values: ActionValues,
    signal: AbortSignal,
    onText?: (text: string) => Promise<void>,
  ): Promise<CommandResult>
  /** The person chose a part of the tool, or changed their mind. */
  onPointed?(part: Part | null): void
  /** It can find words in what it shows. */
  onFinds?(): void
  /** The person is done with what takes keys in it. Only from a tool of Flab's own. */
  onGoesOn?(): void
  /** The user pressed the keys for finding words inside the tool. */
  onFind?(): void
  /** Opens an address, or shows it to the person first. True if it was opened. */
  onOpen(address: string, link: Link): Promise<boolean>
}

/** How an address can be opened. */
export interface Link {
  /** It is in a ticket that Flab gave the tool, exactly like this. */
  isGiven(href: string): boolean
  /**
   * Opens it with the press in the tool, in a window or by `go`. False if it's too late for that.
   */
  open(href: string, go?: (href: string) => void): boolean
  /** They pressed something in the tool for it. Otherwise it may have been a press on Flab's page. */
  isSure: boolean
  hold?: Hold | undefined
}

/** `agreed` is whether a person was asked. `after` hears how it ended. */
export type Consent =
  AddedActionResult | { agreed: boolean; after?: (result: AddedActionResult) => void }

export interface Host {
  setInput(name: string, ref: Ref | null): void
  /** Tells the tool about a selection that it didn't make itself. */
  setSelection(name: string, ref: Ref | null): void
  /** Tells the tool which of its comments on this conversation wait at the field. */
  setComments(name: string, comments: WaitingComment[]): void
  setTheme(theme: Theme): void
  /** Tells the tool if a value is another one. It gets only those that it declares. */
  setSettings(values: Settings | undefined): void
  /** The keys of Flab's actions for the tool's frame, which only Flab's script there hears. */
  setKeys(keys: string[]): void
  /** Lets the person choose a part of the tool. `onPointed` says which. */
  point(on: boolean): void
  /** The person wants to find words in it. Only after `onFinds`. */
  find(): void
  /** The person wants to see this entry of the conversation that it shows. */
  go(at: number): void
  /** The person just began the conversation with this id, and waits for what comes. */
  sent(conversation: string): void
  /** This message of the person is on its way, or none is any more. */
  sending(message: Sending | null): boolean
  /** The person wants to see what changed in this file. */
  goToFile(path: string): void
  /** The person wants to see all that the conversation changed. */
  goToAll(): void
  /** `why` is what the person reads, if Flab stopped it. */
  close(why?: string): void
}

/**
 * Connects one frame to Flab. The frame's identity is the port we gave it, and what it may do is
 * its manifest. Nothing a message says about itself changes either.
 */
export function hostTool(frame: HTMLIFrameElement, options: Options): Host {
  const { manifest, onStatus, onSelect } = options
  const isOwn = manifest.from === 'flab'
  const isPreview = options.hold !== undefined
  const api = isPreview ? copyOf(options.api, manifest.name, options.isNew) : options.api
  const inputs: Record<string, Bound> = {}
  /** One for each input. It knows what the tool has read since its last binding. */
  const readers: Record<string, Reader> = {}
  /** The binding with which each input began to point at the same thing as now. */
  const begins: Record<string, number> = {}
  /** The commands that aren't finished and what the tool follows, by the id of their request. */
  const ongoing = new Map<number, Ongoing>()
  /** They can change before the frame has loaded, and then it starts with the last ones. */
  const selections = { ...options.selections }
  const comments: Record<string, WaitingComment[]> = {}
  let isPointing = false
  let theme = options.theme
  const own = (values: Settings | undefined): Settings =>
    Object.fromEntries(
      (manifest.settings ?? []).map(({ name, choices }) => [
        name,
        (values && Object.hasOwn(values, name) ? values[name] : choices?.[0]) ?? '',
      ]),
    )
  let settings = own(options.settings)
  let status: Status = 'starting'
  let port: MessagePort | undefined
  let bindings = 0
  let silentBeats = 0
  let messages = 0
  /** When it wrote something in the last minute. */
  let writes: number[] = []
  /** The requests that it waits for. */
  let unanswered = 0
  let followed = 0
  const limited = createLimit()
  const asked = createGate(mostAsked)
  /** For where the person goes with a press, which doesn't wait until all is read. */
  const goes = createGate(mostAsked)
  const presses = createPresses()
  // The tool can't say these: they come from Flab's own script in its page, for keys that a person
  // pressed there.
  const noted = notePresses(frame, (action) => {
    if (action === 'commands') void openForm({ type: 'commands' })
    else if (action === 'new_work') void openForm({ type: 'new-work' })
    else if (action === 'new_conversation') void newTalk()
    else if (action === 'terminal') void showTerminal()
    else if (action === 'find') options.onFind?.()
  })
  /** The addresses in the tickets that the tool got. */
  const given = new Set<string>()
  /** Whether it sent anything since it was last asked whether it is still there. */
  let heard = false
  let check: ReturnType<typeof setTimeout> | undefined

  const send = (message: FromShell) => port?.postMessage(message)
  /** What `sent` was called with before the tool was there. */
  let began: string | undefined
  /** The message that is on its way. */
  let onItsWay: Sending | null = null

  /** Gives an input a new binding, so everything that was read with the old one is over. */
  function bind(name: string, ref: Ref | null) {
    readers[name]?.close()
    const before = inputs[name]
    const isSame = before !== undefined && sameRef(before.ref, ref)
    for (const { end, binding, input } of ongoing.values()) {
      if (binding !== undefined && binding === before?.binding) end.abort()
      if (input === name && !isSame) end.abort()
    }
    // The tool only hears that something it has read is different now, and not what.
    readers[name] = limited(
      api.reader(
        manifest.reads,
        () => bind(name, inputs[name]?.ref ?? null),
        // Another workspace takes the frame off the screen.
        () => frame.checkVisibility(),
      ),
    )
    const bound = { binding: ++bindings, ref }
    inputs[name] = bound
    if (!isSame) begins[name] = bound.binding
    send({ type: 'input', name, bound })
  }

  for (const name of [noInput, ...Object.keys(manifest.inputs)]) {
    bind(name, options.inputs[name] ?? null)
  }
  const deaf = manifest.listens.length
    ? api.listen(manifest.listens, (event) => send({ type: 'event', event }))
    : () => {}

  function setStatus(next: Status, reason?: string) {
    if (status === next || status === 'stopped') return
    status = next
    onStatus(next, reason)
  }

  function start() {
    if (port) return stillThere()
    const channel = new MessageChannel()
    port = channel.port1
    port.onmessage = receive
    // A sandboxed page has no origin to name here. The shell's frame-src policy makes sure that
    // only files served by Flab can be in this frame.
    const flows = options.onHeight !== undefined
    const message: Start = { theme, inputs, selections, flows, settings }
    frame.contentWindow?.postMessage(message, '*', [channel.port2])
    for (const [name, waiting] of Object.entries(comments))
      send({ type: 'comments', name, comments: waiting })
    if (began !== undefined) send({ type: 'sent', conversation: began })
    if (onItsWay) send({ type: 'sending', message: onItsWay })
  }

  /**
   * The frame says once more that it loaded. It may be on another page, or WebKit says so too after
   * a tool went to a place in its own page, such as with a link to a heading. Only the page that has
   * the port can answer, so ask it.
   */
  function stillThere() {
    clearTimeout(check)
    // What the old page sent before it went away arrives first.
    check = setTimeout(() => {
      heard = false
      send({ type: 'ping' })
      check = setTimeout(() => heard || stop('It navigated away from its own page.'), longestAnswer)
    }, 100)
  }

  function receive(event: MessageEvent) {
    heard = true
    if (++messages > maxMessagesPerBeat) return stop('It sent too many messages.')
    const message = parseMessage(event.data)
    if (!message) return stop('It sent a message that Flab does not understand.')
    silentBeats = 0
    if (isPreview && ruleOf(message.type) === undefined) return refuse(message)
    // This can come from a tool that never gets any further.
    if (message.type === 'failed') return options.onFailed(message.message, message.stack)
    setStatus('ready')
    if (message.type === 'alive') return
    if (message.type === 'finds') return options.onFinds?.()
    if (message.type === 'goes-on') {
      if (isOwn && !isPreview) options.onGoesOn?.()
      return
    }
    if (message.type === 'stop') return ongoing.get(message.id)?.end.abort()
    if (message.type === 'got') return took(message.id)
    if (message.type === 'pointed') {
      // Nobody asked for the others.
      if (isPointing) options.onPointed?.(message.part)
      isPointing = false
      return
    }
    if (message.type === 'height') return options.onHeight?.(message.height)
    if (message.type === 'terminal') return void showTerminal()
    if (message.type !== 'commands' && message.type !== 'new-work') return void answer(message)
    void openForm(message)
  }

  function refuse(message: FromTool) {
    if (!('id' in message)) return
    const why = `Refused: Flab has no rule for “${message.type}” in a preview.`
    send({ type: 'error', id: message.id, message: why })
  }

  async function openForm(message: FromTool & { type: 'commands' | 'new-work' }) {
    // Otherwise a tool could take the keyboard away while you type somewhere else.
    if (!(await mayGo(message.type)) || status === 'stopped') return
    if (message.type === 'commands') options.onCommands()
    // The id is only looked up, and the person sees the title before they make anything.
    else options.onNewWork(message.below?.kind === 'flab/work' ? message.below : undefined)
  }

  async function showTerminal() {
    if (!options.onTerminal || !(await mayGo('terminal')) || status === 'stopped') return
    options.onTerminal()
  }

  async function newTalk() {
    if (!options.onNewTalk || !(await mayGo('new-work')) || status === 'stopped') return
    options.onNewTalk()
  }

  function took(id: number) {
    const one = ongoing.get(id)
    if (!one?.got) return
    // The shell asked for this one, and whatever says a lot has many of them.
    messages--
    one.got()
    one.got = undefined
  }

  async function answer(request: Request) {
    const { id } = request
    const binding = 'binding' in request ? request.binding : undefined
    const outdated = () => {
      // It goes on when only something about the same thing changed.
      const lasts =
        request.type === 'follow' ||
        request.type === 'entries' ||
        request.type === 'picture' ||
        request.type === 'changes' ||
        (request.type === 'read' && request.ref.kind === 'flab/evidence')
      if (lasts && request.input !== undefined)
        return !((begins[request.input] ?? Infinity) <= request.binding)
      return binding !== undefined && readerOf(binding) === undefined
    }
    const isOver = () => status === 'stopped' || outdated()
    if (outdated()) return
    if (unanswered >= mostUnanswered) {
      const message = `Refused: ${inNumbers(mostUnanswered)} requests of this tool have no answer yet. Wait for them before you ask for more.`
      return send({ type: 'error', id, message })
    }
    unanswered++
    try {
      // One that waited can be for something that isn't there any more.
      const work = async () => (isOver() ? undefined : perform(request))
      const gate = lasting.includes(request.type)
        ? undefined
        : going.includes(request.type)
          ? goes
          : asked
      const value = await (gate ? gate(work) : work())
      if (!outdated()) send({ type: 'reply', id, value })
    } catch (error) {
      if (outdated()) return
      const ref = 'ref' in request ? request.ref : null
      const isElsewhere =
        ('kind' in request && request.kind === 'flab/automation') ||
        ref?.kind === 'flab/connection' ||
        (ref?.kind === 'flab/conversation' && isThere(ref))
      // What the core says about a connection can name its server.
      const isHidden = isElsewhere && !isOwn && error instanceof Refusal
      const message = isHidden ? 'It can’t be read.' : messageOf(error)
      send({ type: 'error', id, message })
    } finally {
      unanswered--
    }
  }

  function readerOf(binding: number) {
    const name = Object.keys(inputs).find((name) => inputs[name]?.binding === binding)
    return name === undefined ? undefined : readers[name]
  }

  /** Evidence can come with an old binding, and nobody hears of a change in it. */
  const readerFor = ({ binding, input }: Request & { type: 'read' }) =>
    readerOf(binding) ??
    (input !== undefined && Object.hasOwn(readers, input) ? readers[input] : undefined)

  /**
   * What of a connection reaches a tool. One that isn't Flab's own learns how it is and what its
   * agents are called and ask, and no words of an error and no address. Of a conversation there, no
   * tool gets more than what it says above the messages: the rest is for Flab's own part of the page.
   */
  function told(kind: string, value: unknown): unknown {
    if (!value) return value
    if (kind === 'flab/ticket') {
      return Array.isArray(value) ? value.map(ticketFor) : ticketFor(value)
    }
    // No address and no words of another side for a tool that isn't Flab's own.
    if (kind === 'flab/automation' && !isOwn && Array.isArray(value)) {
      return (value as AutomationSource[]).map(plainAutomations)
    }
    // The text and the notes of a work item, as the workers of the run got them.
    if (kind === 'flab/run' && !readsWork() && !Array.isArray(value)) {
      const { goal, ...run } = value as { goal?: unknown }
      return run
    }
    if (kind === 'flab/conversation') {
      if (Array.isArray(value)) return isOwn ? value : value.map(plainInList)
      const one = isOwn ? (value as Conversation) : plainConversation(value as Conversation)
      const { there } = one
      if (!there) return one
      const { service, container, seen, word, can } = there
      return { ...one, there: { service, container, seen, word, can } }
    }
    if (kind !== 'flab/connection' || isOwn) return value
    const plain = ({
      ref,
      title,
      agents,
      state,
      asking,
      at,
      wait_until,
      back_days,
      more,
    }: ConnectionAgents) => ({
      ref,
      title,
      state,
      asking,
      at,
      wait_until,
      back_days,
      more,
      agents: agents?.map((agent) => plainAgent(agent, manifest.reads)),
    })
    return Array.isArray(value) ? value.map(plain) : plain(value as ConnectionAgents)
  }

  /** The notes of the person on the work item made from a ticket are for who reads work items. */
  const readsWork = () => manifest.reads.includes('flab/work')

  function withoutNotes(ticket: object) {
    if (readsWork()) return ticket
    const all = Object.entries(ticket)
    return Object.fromEntries(all.filter(([name]) => !ofWork.includes(name)))
  }

  /** The tool can open the addresses in it from now on. */
  function ticketFor(ticket: object) {
    if (given.size > mostGiven) given.clear()
    for (const [name, value] of Object.entries(ticket)) {
      // What a tool can write itself opens nothing.
      if (!ofWork.includes(name)) for (const one of addressesIn(value)) given.add(one)
    }
    return withoutNotes(ticket)
  }

  /** Also what only filters or sorts would tell what a note says. */
  async function queryTickets(query: Query, ask: () => Promise<QueryAnswer> | undefined) {
    const { where, group, measure, sort } = query
    const words = [group, measure].flatMap((part) =>
      typeof part === 'string' ? [part] : Object.entries(Object(part)).flat(),
    )
    const named = [...Object.keys(Object(where)), ...words, String(sort ?? '').replace(/^-/, '')]
    const note = named.map(String).find((field) => ofWork.includes(field.split('.')[0] as string))
    if (note !== undefined && !readsWork()) {
      throw new Error(
        `Refused: “${note}” is from your work item. Add flab/work to “reads” in extension.yaml, as in \`reads: [flab/ticket, flab/work]\`.`,
      )
    }
    const found = await ask()
    return (
      found && {
        ...found,
        rows: found.rows.map((row) => ({ ...row, data: ticketFor(row.data) })),
      }
    )
  }

  /**
   * A conversation of a connection has its titles, words and questions, so it needs that right too.
   * And an id that no look has listed is never asked for because of a tool.
   */
  async function mayThere(ref: Ref) {
    if (ref.kind !== 'flab/conversation' || !isThere(ref)) return
    declared(manifest.reads.includes('flab/connection'), 'reads', 'flab/connection')
    if (!isShown(ref) && !(await isListed(ref)))
      throw new Error('No look at this connection has listed it.')
  }

  /** The agent too, whose id a connection would ask its service for. */
  async function mayAsk(ref: Ref, agent: string | undefined) {
    await mayThere(ref)
    if (agent === undefined || agent === ref.id || !isThere(ref)) return
    if (!(await isListed({ ...ref, id: agent })))
      throw new Error('No look at this connection has listed this agent.')
  }

  const isShown = (ref: Ref) => Object.values(inputs).some((one) => sameRef(one.ref, ref))
  const isListed = async (ref: Ref) => (await api.connections?.listed(ref)) ?? true

  /**
   * Why a tool can't point at this, whether to show, choose or select it or to ask for something
   * about it. A text for a field needs the right to read conversations. A check, and a work item
   * from a ticket, need the one to read tickets. A conversation elsewhere needs the right to read
   * connections, unless the tool shows it, and a look has to have listed it. Without the right,
   * nothing is looked up. A press comes first, where one is needed.
   */
  async function notReached(ref: Ref | null, action?: string) {
    const reads = (kind: string) => manifest.reads.includes(kind)
    if (action === 'flab/branch.check' && !reads('flab/ticket')) return notCheckedHere
    if (action === 'flab/work.create' && ref?.kind === 'flab/ticket' && !reads(ref.kind))
      return outOfReach(ref.kind)
    if (needsConversation.includes(action ?? '') && !reads('flab/conversation'))
      return '“reads” in extension.yaml doesn’t have flab/conversation.'
    if (ref?.kind !== 'flab/conversation' || !isThere(ref)) return
    const may = isShown(ref) || reads('flab/connection')
    return may && (await isListed(ref)) ? undefined : outOfReach('flab/connection')
  }

  async function perform(request: Request): Promise<unknown> {
    switch (request.type) {
      case 'read':
        declared(manifest.reads.includes(request.ref.kind), 'reads', request.ref.kind)
        await mayThere(request.ref)
        return told(request.ref.kind, await readerFor(request)?.read(request.ref, request.offset))
      case 'entries': {
        const { ref, before, limit, agent } = request
        declared(manifest.reads.includes(ref.kind), 'reads', ref.kind)
        await mayAsk(ref, agent)
        const mine: Ongoing = { end: new AbortController(), input: request.input }
        const read = () => api.entries(ref, { before, limit, agent }, mine.end.signal)
        return keep(request.id, mine, read)
      }
      case 'follow':
        declared(manifest.reads.includes(request.ref.kind), 'reads', request.ref.kind)
        if (followed >= mostFollowed)
          throw new Error(
            `Refused: a tool can follow ${mostFollowed} at once, and end one with its \`signal\`.`,
          )
        followed++
        try {
          await mayAsk(request.ref, request.agent)
          return await follow(request)
        } finally {
          followed--
        }
      case 'picture': {
        const { ref, picture } = request
        declared(manifest.reads.includes(ref.kind), 'reads', ref.kind)
        // Whoever lets a tool read conversations thinks of words, and a picture can show anything.
        if (!isOwn || isPreview)
          throw new Error('Refused: only Flab’s own tool gets the pictures of a message.')
        if (ref.kind !== 'flab/conversation' || isThere(ref))
          throw new Error('Only a conversation on this computer has pictures.')
        return api.picture(ref, picture)
      }
      case 'changes': {
        const { ref, turn } = request
        declared(manifest.reads.includes(ref.kind), 'reads', ref.kind)
        // It has the lines of files, which is what evidence is for.
        declared(manifest.reads.includes('flab/evidence'), 'reads', 'flab/evidence')
        if (ref.kind !== 'flab/conversation' || isThere(ref))
          throw new Error('Only a conversation on this computer has changes.')
        return api.changes(ref, turn)
      }
      case 'list':
        declared(manifest.reads.includes(request.kind), 'reads', request.kind)
        // The kind is in `reads` because of an input. That is the one that is chosen, and not all.
        if (request.kind === 'flab/repository' && !isOwn)
          throw new Error(
            'Refused: a tool gets the repository that is chosen, and no list of them.',
          )
        // What belongs to a conversation is a part of it.
        if (request.of?.kind === 'flab/conversation')
          declared(manifest.reads.includes(request.of.kind), 'reads', request.of.kind)
        return told(request.kind, await readerOf(request.binding)?.list(request.kind, request.of))
      case 'history':
        declared(manifest.reads.includes(request.ref.kind), 'reads', request.ref.kind)
        if (request.ref.kind !== 'flab/work')
          throw new Error('Only work items have a history here.')
        return readerOf(request.binding)?.history(request.ref)
      case 'notes':
        declared(manifest.reads.includes('flab/work'), 'reads', 'flab/work')
        if (request.ref.kind !== 'flab/work') throw new Error('Only work items have notes.')
        return readerOf(request.binding)?.notes(request.ref, request.before)
      case 'show':
        return (
          (await mayGo(request.type)) &&
          !(await notReached(request.ref)) &&
          options.onShow(request.ref)
        )
      case 'query': {
        // The core checks the rest, and explains what is wrong.
        const query = objectIn(request.json) as Query
        declared(manifest.reads.includes(query.from), 'reads', String(query.from))
        if (query.from !== 'flab/ticket') return readerOf(request.binding)?.query(query)
        return queryTickets(query, () => readerOf(request.binding)?.query(query))
      }
      case 'select': {
        const { name, ref } = request
        declared(Object.hasOwn(manifest.selects, name), 'selects', name)
        if (ref) declared(manifest.selects[name] === ref.kind, 'selects', `${name}: ${ref.kind}`)
        // The tool goes on with its own selection, and nothing around a preview hears of it.
        if (isPreview && !(await mayGo(request.type))) return
        const why = await notReached(ref)
        if (why) throw new Error(why)
        return onSelect(name, ref)
      }
      case 'choose': {
        const { input, ref } = request
        declared(Object.hasOwn(manifest.inputs, input), 'inputs', input)
        if (ref) declared(manifest.inputs[input] === ref.kind, 'inputs', `${input}: ${ref.kind}`)
        // Otherwise a tool could change what you look at in another one while you do something else.
        if (!(await mayGo(request.type)) || (await notReached(ref))) return false
        return options.onChoose?.(input, ref) ?? false
      }
      case 'act':
        declared(manifest.requests.includes(request.action), 'requests', request.action)
        return act(request.action, request.target, request.values)
      case 'run':
        declared(Object.hasOwn(manifest.commands, request.command), 'commands', request.command)
        return run(request)
      case 'open':
        return open(request.address)
      case 'create': {
        const { kind, json, as } = request
        declared(manifest.writes.includes(kind), 'writes', kind)
        countWrite()
        return api.write(manifest.name, { type: 'create', kind, data: objectIn(json), as })
      }
      case 'change': {
        const { ref, revision, json } = request
        declared(manifest.writes.includes(ref.kind), 'writes', ref.kind)
        countWrite()
        return api.write(manifest.name, { type: 'change', ref, revision, data: objectIn(json) })
      }
      case 'remove': {
        const { ref, revision } = request
        declared(manifest.writes.includes(ref.kind), 'writes', ref.kind)
        countWrite()
        return api.write(manifest.name, { type: 'remove', ref, revision })
      }
      case 'publish': {
        const { event, about, json } = request
        declared(manifest.events.includes(event), 'events', event)
        countWrite()
        return api.publish(manifest.name, { event, about, data: objectIn(json) })
      }
      case 'events':
        return eventsBefore(request.name)
      case 'describe':
        return options.describe(request.kind)
      case 'load':
        return api.load(manifest.name, request.key)
      case 'save':
        countWrite()
        return api.save(manifest.name, request.key, request.json)
    }
  }

  async function eventsBefore(name: string | null) {
    if (name !== null) declared(manifest.listens.includes(name), 'listens', name)
    const names = name === null ? manifest.listens : [name]
    const events: Published[] = []
    for (const one of names) events.push(...(await api.events(one)))
    return inOrder(events)
  }

  /** A tool that writes in a loop would fill the disk. */
  function countWrite() {
    const now = performance.now()
    writes = writes.filter((time) => now - time < 60_000)
    if (writes.length >= maxWritesPerMinute) {
      throw new Error(`Refused: this is more than ${maxWritesPerMinute} changes in a minute.`)
    }
    writes.push(now)
  }

  /** Sends something to the tool, and waits until it was taken or nobody wants it any more. */
  const handOver = (one: Ongoing, message: FromShell) =>
    new Promise<void>((resolve) => {
      if (one.end.signal.aborted) return resolve()
      one.got = resolve
      send(message)
    })

  async function keep<T>(id: number, one: Ongoing, work: () => Promise<T>) {
    ongoing.set(id, one)
    one.end.signal.addEventListener('abort', () => one.got?.())
    try {
      return await work()
    } finally {
      ongoing.delete(id)
    }
  }

  function run({ id, command, values, binding, follow }: Request & { type: 'run' }) {
    const mine: Ongoing = { end: new AbortController(), binding }
    const onText = (text: string) => handOver(mine, { type: 'text', id, text })
    return keep(id, mine, () =>
      options.onRun(command, values, mine.end.signal, follow ? onText : undefined),
    )
  }

  function follow({ id, input, ref, after, agent }: Request & { type: 'follow' }) {
    const mine: Ongoing = { end: new AbortController(), input }
    const onParts = (parts: EntryPart[]) => handOver(mine, { type: 'parts', id, parts })
    return keep(id, mine, () => api.follow(ref, { after, agent }, mine.end.signal, onParts))
  }

  /** Only right after a press, and once for each. */
  async function open(address: string) {
    const link = { isGiven: (href: string) => given.has(href), open: presses.open }
    if (isPreview) {
      const hold = holdFor(await pressedNow())
      return options.onOpen(address, { ...link, open: () => false, isSure: false, hold })
    }
    if (!(await wasPressed()) || !(await isActivated(frame))) return false
    const isSure = isOwn || (isPressedIn(frame) === true && (await isNewPress(frame)))
    // What says so comes by another way than the address, sometimes after it.
    await presses.arrived()
    const openOnce: Link['open'] = (href, go) =>
      (isOwn || takePress(frame)) && presses.open(href, go)
    return options.onOpen(address, { ...link, open: openOnce, isSure })
  }

  async function act(
    action: string,
    target: Ref,
    values?: ActionValues,
  ): Promise<AddedActionResult> {
    const asksPage =
      (!isOwn && needsPress(action)) ||
      goesThroughPage.includes(action) ||
      // Those that a tool added have rules of their own.
      !action.startsWith('flab/')
    const pressed =
      (isPreview || asksPage) && (await (isOwn && !isPreview ? hasKeyboard() : pressedNow()))
    // Not right after somebody typed in Flab's own part, and then the tool can say why.
    if (!isPreview && asksPage && !pressed) {
      return {
        result: 'refused',
        reason:
          'Flab only does this after a click in the tool. Right after you typed or sent something, that takes a few seconds.',
      }
    }
    // Whoever asks the person looks up what this is about, with no right that the tool declared.
    const why = await notReached(target, action)
    if (why) return { result: 'refused', reason: why }
    let consent: Consent = { agreed: false }
    if (isPreview) {
      consent = await whileLookedUp(pressed === true ? goes : asked, holdFor(pressed), (hold) =>
        options.onConfirm(action, target, values, hold, false),
      )
    } else if (asksPage) {
      consent = await options.onConfirm(action, target, values, undefined, pressed === true)
    }
    if ('result' in consent) return consent
    const { agreed, after } = consent
    const wanted = { name: action, target, values, agreed }
    const allow = (asks: ActionAsks) => options.onAllow(asks, agreed)
    const result = await askFlab(api, manifest.name, wanted, allow)
    after?.(result)
    return result
  }

  /**
   * Whether the person is in this tool. Otherwise a tool could open dialogs while you do something
   * else. The focus comes from the tool's process by another way, sometimes after the message.
   */
  async function hasKeyboard(isHere = () => withKeyboard() === frame) {
    const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))
    if (!isHere()) await wait(150)
    // Flab takes the keyboard back one task after a tool got it, or when it heard of no press for a
    // moment (`talk/keyboard.ts`). The message can come before that.
    await wait(0)
    await isDecided()
    return isHere()
  }

  /** The same for what a tool asks for without a reason coming back, also right after Flab did that. */
  const wasPressed = () => hasKeyboard(() => isIn(frame))

  /**
   * The same for a preview, which opens by itself, and for what happens at once. That the keyboard is
   * in it isn't enough there, since it stays for as long as nobody goes elsewhere: a key or a click has
   * to be a few seconds old at most.
   */
  const pressedNow = async () =>
    (await hasKeyboard()) && (await isActivated(frame)) && isPressedIn(frame)

  /** For what the person sees at once, and doesn't have to agree to. */
  const mayGo = async (type: FromTool['type']) =>
    !isPreview ? wasPressed() : ruleOf(type) === 'press' && (await pressedNow()) === true

  /**
   * A preview can ask for an action at any time, and Flab looks up what it is about before there is a
   * line. So that takes its turn like what the tool reads, until the person is asked.
   */
  const whileLookedUp = <T>(
    gate: ReturnType<typeof createGate>,
    hold: Hold,
    work: (hold: Hold) => Promise<T>,
  ) =>
    new Promise<T>((resolve, reject) => {
      void gate(
        () =>
          new Promise<void>((free) => {
            const asks: Hold = (what) => {
              free()
              return hold(what)
            }
            work(asks)
              .then(resolve, reject)
              .finally(() => free())
          }),
      )
    })

  const holdFor =
    (pressed: boolean | 'perhaps'): Hold =>
    async (what) =>
      status !== 'stopped' && (await options.hold?.(what, pressed)) === true

  // Tools have no reason to post to the shell's window, and could flood it that way.
  function rejectWindowMessage(event: MessageEvent) {
    if (event.source !== frame.contentWindow) return
    if (noted.told(event.data)) return
    const [first] = event.ports
    const [name, secret] = Array.isArray(event.data) ? event.data : []
    if (name === 'flab:presses' && first && ++messages <= maxMessagesPerBeat)
      return noted.hear(first, secret)
    if (event.data !== pressed) return stop('It sent a message outside its channel.')
    if (++messages > maxMessagesPerBeat) return stop('It sent too many messages.')
    // It lets this page use the press, and says nothing.
    if (!isPreview) presses.came()
  }

  // Counts beats instead of time, so a sleeping laptop doesn't make every tool look stuck.
  const timer = setInterval(() => {
    messages = 0
    if (++silentBeats > beatsUntilStuck) setStatus('stuck')
    if (silentBeats === 1) send({ type: 'ping' })
  }, heartbeat)

  function stop(reason?: string) {
    clearInterval(timer)
    clearTimeout(check)
    removeEventListener('message', rejectWindowMessage)
    presses.close()
    noted.forget()
    frame.removeEventListener('load', start)
    port?.close()
    deaf()
    for (const reader of Object.values(readers)) reader.close()
    for (const { end } of ongoing.values()) end.abort()
    setStatus('stopped', reason)
  }

  addEventListener('message', rejectWindowMessage)
  frame.addEventListener('load', start)

  return {
    setInput(name, ref) {
      if (sameRef(inputs[name]?.ref ?? null, ref)) return
      bind(name, ref)
    },
    setSelection(name, ref) {
      selections[name] = ref
      send({ type: 'selected', name, ref })
    },
    setComments(name, next) {
      if (JSON.stringify(next) === JSON.stringify(comments[name] ?? [])) return
      comments[name] = next
      send({ type: 'comments', name, comments: next })
    },
    setKeys: (keys) => noted.keys(keys),
    setSettings(values) {
      const next = own(values)
      if (JSON.stringify(next) === JSON.stringify(settings)) return
      settings = next
      send({ type: 'settings', settings })
    },
    setTheme(next) {
      if (next === theme) return
      theme = next
      send({ type: 'theme', theme })
    },
    point(on) {
      isPointing = on
      send({ type: 'point', on })
    },
    find: () => send({ type: 'find' }),
    go: (at) => send({ type: 'go', at }),
    sent(conversation) {
      // A tool that is still loading hears it once it is there.
      if (port) send({ type: 'sent', conversation })
      else began = conversation
    },
    sending(message) {
      // It is an entry of the conversation in a moment, so only who reads those gets it.
      if (isPreview || !manifest.reads.includes('flab/conversation')) return false
      if (!message && !onItsWay) return false
      onItsWay = message && { ...message }
      // As with `picture`.
      if (onItsWay && !isOwn) delete onItsWay.pictures
      send({ type: 'sending', message: onItsWay })
      return isOwn
    },
    goToFile: (path) => send({ type: 'file', path }),
    goToAll: () => send({ type: 'all' }),
    close: stop,
  }
}

const inNumbers = (count: number) => count.toLocaleString('en')

/** These last until the person or the tool ends them, or wait for an answer of the person. */
const lasting: Request['type'][] = ['act', 'follow', 'open', 'run']
const going: Request['type'][] = ['choose', 'select', 'show']

/**
 * Counts what is kept for all the bindings of a tool together, or one with many inputs could read as
 * often as much. A piece of evidence isn't counted: nobody reads it again.
 */
function createLimit() {
  let all = 0
  return (reader: Reader): Reader => {
    const known = new Set<string>()
    let isOpen = true
    function count(...what: unknown[]) {
      const key = JSON.stringify(what)
      if (known.has(key) || !isOpen) return
      if (all >= mostReads)
        throw new Error(
          `Refused: this is more than ${inNumbers(mostReads)} different things to read at once. A list or a query has many in one.`,
        )
      known.add(key)
      all++
    }
    return {
      ...reader,
      read(ref, offset) {
        if (ref.kind !== 'flab/evidence') count('read', ref)
        return reader.read(ref, offset)
      },
      list(kind, of) {
        count('list', kind, of)
        return reader.list(kind, of)
      },
      history(ref) {
        count('history', ref)
        return reader.history(ref)
      },
      notes(ref, before) {
        count('notes', ref, before)
        return reader.notes(ref, before)
      },
      query(query) {
        count('query', query)
        return reader.query(query)
      },
      close() {
        if (isOpen) all -= known.size
        isOpen = false
        reader.close()
      },
    }
  }
}

interface Ongoing {
  end: AbortController
  /** A command ends with this binding. */
  binding?: number | undefined
  /** What the tool follows ends when this input points at something else. */
  input?: string
  /** The tool took the last piece. */
  got?: (() => void) | undefined
}

function declared(allowed: boolean, field: string, what: string) {
  if (!allowed) throw new Error(`Refused: “${field}” in extension.yaml doesn’t have ${what}.`)
}

function objectIn(json: string): object {
  const value: unknown = JSON.parse(json)
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    throw new Error('Refused: this has to be an object with a name for each value.')
  }
  return value
}

/** A source of automations for a tool that isn't Flab's: names and times, and no words. */
const plainAutomations = ({
  ref,
  title,
  from,
  state,
  asking,
  at,
  wait_until,
  more,
  automations,
}: AutomationSource) => ({
  ref,
  title,
  from,
  state,
  asking,
  at,
  wait_until,
  more,
  automations: automations?.map(({ url, note, starts, ...one }) => ({
    ...one,
    starts: starts?.map(({ why, url, left, conversation, ...start }) => start),
  })),
})

type Keys<T> = T extends unknown ? keyof T : never
type FieldOf<T, K> = T extends unknown ? (K extends keyof T ? T[K] : never) : never
/**
 * The names of the fields that a tool gets, down to the last one. `true` is a text, a number or the
 * like, or a list of these, so an object needs the names of its own fields.
 */
type Fields<T> =
  NonNullable<T> extends readonly (infer One)[]
    ? Fields<One>
    : NonNullable<T> extends object
      ? { [K in Keys<NonNullable<T>>]?: Fields<FieldOf<NonNullable<T>, K>> }
      : true
type AnyFields = true | { [name: string]: AnyFields | undefined }

/** Only what is named, so a new field reaches no tool before somebody adds it here. */
function only(value: unknown, fields: AnyFields): unknown {
  if (Array.isArray(value))
    return value.map((one) => only(one, fields)).filter((one) => one !== undefined)
  const isObject = typeof value === 'object' && value !== null
  if (fields === true) return isObject ? undefined : value
  if (!isObject) return value === null ? null : undefined
  const given = Object.entries(value).flatMap(([name, one]) => {
    const inside = Object.hasOwn(fields, name) && fields[name]
    const it = inside ? only(one, inside) : undefined
    return it === undefined ? [] : [[name, it]]
  })
  return Object.fromEntries(given)
}

const aRef = { connection: true, kind: true, id: true, revision: true, at: true } as const
const tokens = { input: true, output: true, total: true } as const
const cost = { amount: true, currency: true } as const
const anAsker = {
  who: true,
  through: true,
  claimed_name: true,
  run: true,
  stage: true,
  visit: true,
  attempt: true,
  conversation: true,
} as const satisfies Fields<Asker>

/** What only a connection says of its agents. */
type OfAConnection = 'kind' | 'since' | 'seconds' | 'container' | 'asked' | 'folded'
/** What a tool that isn't Flab's own gets of an agent, of a conversation and of a connection. */
const ofAgent = {
  ref: aRef,
  parent: aRef,
  id: true,
  title: true,
  state: true,
  kind: true,
  started: true,
  ended: true,
  since: true,
  seconds: true,
  repository: true,
  container: true,
  place: true,
  role: true,
  stage: true,
  word: true,
  doing: true,
  asks: true,
  asked: true,
  waits_for: true,
  spans: { state: true, from: true, to: true },
  tokens,
  cost,
  folded: true,
  seen: true,
  can: true,
  stop: { state: true, why: true },
  cannot: { message: true, answer: true, stop: true, wake: true },
} as const satisfies Fields<Agent> & { [K in OfAConnection]: true }
/** With what belongs to a conversation, so it needs the right to read those too. */
const ofAgentAndItsConversation = { ...ofAgent, session: true, task: true } as const

const plainAgent = (agent: object, reads: string[]) =>
  only(agent, reads.includes('flab/conversation') ? ofAgentAndItsConversation : ofAgent)

/**
 * What `read` and a list give of a conversation. Of a message that waits and of an open request, it
 * is only that they are there. What an agent asks is in its `asks`, in one line, and all of it in
 * `entries`. Of where it works, no names of files.
 */
const ofConversation = {
  ref: aRef,
  title: true,
  state: true,
  product: true,
  repository: true,
  folder: true,
  engine: true,
  model: true,
  mode: { mode: true, name: true, asks: true, paid: true },
  started: true,
  started_by: anAsker,
  changed: true,
  since: true,
  failed: true,
  held: true,
  mark: true,
  answered: true,
  files: true,
  turns: true,
  runner: true,
  copy: true,
  closing: true,
  size: true,
  usage: { tokens, cost, without_agents: true },
  works_on: true,
  work: aRef,
  makes: { tool: true },
  workspace: { name: true, turn: true, set_by: true, kept: true },
  tools: {
    name: true,
    title: true,
    revision: true,
    new: true,
    at: true,
    decided: true,
    commit: true,
  },
  problems: true,
  turn: true,
  reason: true,
  opened: { at: true, mode: true },
  waiting: { id: true, at: true, by: anAsker },
  open: { id: true, at: true, agent: true, kind: true },
  place: { type: true, repository: true, commit: true, path: true, flab: true },
  branches: { id: true, name: true, commit: true, failed: true },
  unsure: true,
  unread: true,
  agents: ofAgentAndItsConversation,
  started_elsewhere: { agent: true, server: true, task: true },
  copy_removed: { at: true, files: true },
  aside_of: {
    conversation: true,
    before: true,
    turns: true,
    ready: true,
    failed: true,
    left: { path: true, why: true },
  },
  backs: {
    id: true,
    before: true,
    undoes: true,
    state: true,
    failed: true,
    left: { path: true, why: true },
    also: true,
    undone: true,
    can_undo: true,
  },
  limits: true,
  there: { service: true, container: true, seen: true, word: true, can: true },
} as const satisfies Fields<Omit<Conversation, 'agents'>> & { agents: AnyFields }

/** One conversation for a tool that isn't Flab's own. */
function plainConversation(of: Conversation): Partial<Conversation> {
  const given = only(of, ofConversation) as Partial<Conversation>
  return { ...given, ...(of.failed !== undefined && { failed: 'yes' }) }
}

/** The same in a list, and of `held` too only that it is there, as a query says it. */
function plainInList(of: Conversation): Partial<Conversation> {
  return { ...plainConversation(of), ...(of.held !== undefined && { held: 'yes' }) }
}

/** The web addresses that are all of a text in this, as the browser writes them. */
function addressesIn(value: unknown): string[] {
  if (typeof value === 'object' && value !== null)
    return Object.values(value).flatMap((one) => addressesIn(one))
  if (typeof value !== 'string' || !/^https?:/i.test(value) || !URL.canParse(value)) return []
  return [new URL(value).href]
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error))

export function sameRef(a: Ref | null, b: Ref | null) {
  return (
    a?.connection === b?.connection &&
    a?.kind === b?.kind &&
    a?.id === b?.id &&
    a?.revision === b?.revision &&
    a?.at === b?.at
  )
}
