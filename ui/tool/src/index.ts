import { fillIn } from './engine.ts'
import type {
  ActionResult,
  Actions,
  AddedActionResult,
  Changes,
  CommandResult,
  Entries,
  EntryPart,
  KindDescription,
  Listed,
  Notes,
  Published,
  Read,
  Ref,
  Sending,
  WaitingComment,
  WorkChange,
  WriteResult,
} from './model.ts'
import { point } from './point.ts'
import {
  type ActionValues,
  type Bound,
  type FromShell,
  type FromTool,
  mostOfAnError,
  noInput,
  type PictureData,
  pressed,
  type Request,
  type Settings,
  type Start,
  type WhichEntries,
} from './protocol.ts'
import type { Query, QueryAnswer } from './query.ts'
import { applyTheme } from './theme.ts'

export * from './attention.ts'
export {
  type AgentCounts,
  type AgentKind,
  type AgentRef,
  type AgentRow,
  type AgentRowState,
  type AgentSpan,
  type AgentsOptions,
  agents,
  countAgents,
  countWords,
  keyOf,
  lineage,
  saidOfStop,
} from './blocks/agents.ts'
export * from './blocks/bars.ts'
export type { Block, BlockOptions } from './blocks/block.ts'
export * from './blocks/board.ts'
export * from './blocks/conversations.ts'
export { type DiffBlock, type DiffOptions, diff, patchOf } from './blocks/diff.ts'
export { type Field, type FormOptions, form, type Problems, type Values } from './blocks/form.ts'
export { calm, type Format, format } from './blocks/format.ts'
export * from './blocks/line.ts'
export * from './blocks/list.ts'
export { type Log, type LogOptions, log, plain } from './blocks/log.ts'
export * from './blocks/number.ts'
export * from './blocks/stages.ts'
export * from './blocks/status.ts'
export * from './blocks/table.ts'
export * from './blocks/text.ts'
export * from './blocks/timeline.ts'
export type { Tone, Tones } from './blocks/tone.ts'
export * from './checked.ts'
export * from './made.ts'
export { madeBy } from './made-by.ts'
export type * from './model.ts'
export { sayOperation } from './operations.ts'
export { setPrinted } from './printed.ts'
export type { Measure, Query, QueryAnswer, QueryRow } from './query.ts'
export * from './queue.ts'
export * from './repository.ts'
export * from './since.ts'
export { visibly } from './visibly.ts'
export { asTimePasses, dateOf, readWhen, startOfDay, type When } from './when.ts'

/** What a tool declares in its `extension.yaml`, with the same words. */
export interface Contract {
  inputs?: Record<string, string>
  selects?: Record<string, string>
}

type RefTo<T> = Ref<Extract<T, string>>

/** What an input points at right now. */
export interface View {
  /**
   * Whether this is the same thing as last time, and something changed that you read with the last
   * view. Then keep what is on the screen until the new data is there.
   */
  isUpdate: boolean
  /**
   * Reads a reference. If the input moves on before the answer arrives, the answer is dropped and
   * the promise never settles, so old data can't overwrite new data.
   *
   * Evidence doesn't change, so it still arrives if only something about the same thing changed. It
   * can be large and comes in parts. `offset` is where to start, from the `next` of the
   * part before.
   */
  read<K extends string>(ref: Ref<K>, offset?: number): Promise<Read<K>>
  /**
   * What was said and done in a conversation: the last entries, or the last ones before the entry
   * with the number `before`. At most `limit`, which is 50 unless you say otherwise.
   *
   * The answer also arrives if only something about the same conversation changed meanwhile.
   *
   * They are those of the main agent, with one entry where another agent began. `agent` is the id of
   * another one, or `all`.
   */
  entries(
    conversation: Ref<'flab/conversation'>,
    options?: WhichEntries & { before?: number },
  ): Promise<Entries>
  /**
   * Gives `show` everything that is new after `after`, which is the `end` of some entries: in order,
   * nothing missing and nothing twice. While `show` works, what is new is put together, so a slow
   * tool gets more at once and not more often.
   *
   * It goes on when the view is only an update, so begin it once for each thing. It ends when the
   * input points at something else, or when `signal` aborts.
   */
  follow(
    conversation: Ref<'flab/conversation'>,
    options: { after: string; agent?: string; signal?: AbortSignal },
    show: (parts: EntryPart[]) => void | Promise<void>,
  ): Promise<void>
  /**
   * A picture of a message in a conversation, by its `id` there. Only Flab's own tool gets it, and
   * for any other it fails: a picture can show more than somebody meant to say.
   */
  picture(conversation: Ref<'flab/conversation'>, id: string): Promise<Blob>
  /**
   * What the turn with this number changed in the files, or without `turn` the whole conversation.
   * Needs `flab/evidence` in `reads` too, which the patch is. Only for a conversation on this
   * computer.
   *
   * The answer also arrives if only something about the same conversation changed meanwhile.
   */
  changes(conversation: Ref<'flab/conversation'>, options?: { turn?: number }): Promise<Changes>
  /** Everything of one kind, or what belongs to `of`, such as the runs of a product. */
  list<K extends string>(kind: K, of?: Ref): Promise<Listed<K>[]>
  /** Every change of a work item with the values before it, the oldest first. */
  history(work: Ref<'flab/work'>): Promise<WorkChange[]>
  /**
   * The notes of a goal with their last versions, the newest first. `before` gives those before that
   * revision. A tool that reads `flab/work` can read them, and none can change them.
   */
  notes(work: Ref<'flab/work'>, before?: number): Promise<Notes>
  /**
   * Asks about many things at once, such as what the runs of each factory cost, with the same words
   * as in a panel. `from` is a kind in `reads`. What isn't known is `null`, and never 0.
   */
  query(query: Query): Promise<QueryAnswer>
  /**
   * The same as `flab.run`, for what belongs to this input. If the input moves on, the command ends
   * and its answer is dropped.
   */
  run: Run
}

/** Runs a command from `commands` in `extension.yaml`, with a value for each `{name}` in it. */
type Run = (
  command: string,
  values?: Record<string, string | number>,
  options?: RunOptions,
) => Promise<CommandResult>

export interface RunOptions {
  /** Ends the command when it aborts. The result is `stopped`. */
  signal?: AbortSignal
  /**
   * Gets what the command prints, as it prints it. A piece can end in the middle of a line, as for
   * `log.add`. The command needs `follows: true` in `extension.yaml`, and then it needs this. It has
   * no limits, and `output` is empty in the end.
   */
  onText?: (text: string) => void
}

/** Whatever a tool saves has to survive as JSON. */
type Data = Record<string, unknown>

type ActionArguments<A extends keyof Actions> = Actions[A] extends { values: infer Values }
  ? [target: Ref<Actions[A]['target']>, values: Values]
  : [target: Ref<Actions[A]['target']>]

export interface Flab<C extends Contract> {
  /**
   * The values of the `settings` in `extension.yaml`, as they are now: what the person set, else
   * what the file of the workspace says, else the first choice. Empty without one. It changes in
   * place, and `onSettings` says when.
   */
  readonly settings: Readonly<Record<string, string>>
  /** Calls `hear` when a value of `settings` changed. */
  onSettings(hear: (settings: Readonly<Record<string, string>>) => void): void
  /**
   * Calls `show` now, whenever the input points at something else, and whenever something changed
   * that you read with the last view.
   */
  watch<N extends keyof C['inputs'] & string>(
    input: N,
    show: (ref: RefTo<NonNullable<C['inputs']>[N]> | null, view: View) => void,
  ): void
  /** The same for a tool that follows nothing, or for what doesn't depend on an input. */
  watch(show: (ref: null, view: View) => void): void
  /**
   * Calls `show` now, and whenever they change, with the comments that your tool put at the field of
   * this conversation with `flab/conversation.comment`, and that are still there. The person can
   * remove one there, and sending the message takes all of them.
   */
  watchComments<N extends keyof C['inputs'] & string>(
    input: N,
    show: (comments: readonly WaitingComment[]) => void,
  ): void
  /**
   * Calls `hear` when the person wants to find words in what your tool shows: with Flab's keys for
   * that, in your tool or beside it, or in the menu of its panel. They are Ctrl+F, or ⌘F on a Mac,
   * unless the person chose others. Your tool doesn't get to hear them as keys.
   */
  onFind(hear: () => void): void
  /**
   * Calls `hear` with the number of an entry that the person wants to see in the conversation that
   * your tool shows, such as the one that a passage at the field is from.
   */
  onGo(hear: (entry: number) => void): void
  /**
   * Says that the person is done with what takes keys in your tool, such as after a press that did
   * nothing. Flab then puts the keyboard into the field below, but only for tools of its own: what
   * somebody types into any other one never goes to an agent.
   */
  goOn(): void
  /**
   * Calls `hear` with the id of a conversation that the person just began from the field below your
   * tool, so they wait for what comes. It can come before or after your input points at it.
   */
  onSent(hear: (conversation: string) => void): void
  /**
   * Calls `hear` with a message that is on its way from the field below your tool, as soon as the
   * person sent it, and with `null` when none is any more: shortly after it arrived, or when it went
   * back into the field. Take yours away as soon as its entry is there. Only a tool that reads
   * `flab/conversation` hears it.
   */
  onSending(hear: (message: Sending | null) => void): void
  /**
   * Calls `hear` with the path of a file that the person wants to see in the change that your tool
   * shows, such as the one that they pressed in an answer. It can come before your inputs.
   */
  onFile(hear: (path: string) => void): void
  /**
   * Calls `hear` when the person pressed what counts all changes of the conversation, such as
   * "3 files changed". If your tool shows only a part of them then, show all.
   */
  onAll(hear: () => void): void
  /** Publishes a selection that other tools can follow. */
  select<N extends keyof C['selects'] & string>(
    selection: N,
    ref: RefTo<NonNullable<C['selects']>[N]> | null,
  ): Promise<void>
  /**
   * Selects something in the tool that this input follows, so that all who follow it show it too.
   * For what two tools show of the same thing, where only one of them can follow the other. Only
   * after a click or a key in your tool. True if it did: the input has to follow a selection.
   */
  choose<N extends keyof C['inputs'] & string>(
    input: N,
    ref: RefTo<NonNullable<C['inputs']>[N]> | null,
  ): Promise<boolean>
  /**
   * Calls `show` when Flab selects something itself, such as a run that was just started, or when a
   * tool that follows the selection chose it.
   */
  onSelected<N extends keyof C['selects'] & string>(
    selection: N,
    show: (ref: RefTo<NonNullable<C['selects']>[N]> | null) => void,
  ): void
  /**
   * Has Flab do something, which has to be in `requests` in `extension.yaml`. Call it right after a
   * click or a key in your tool: then it happens at once, and Flab says what was done.
   */
  request<A extends keyof Actions>(action: A, ...rest: ActionArguments<A>): Promise<ActionResult>
  /** An action that some tool added, such as `acme/note.send`. */
  request(
    action: `${string}/${string}.${string}`,
    target: Ref,
    values?: ActionValues,
  ): Promise<AddedActionResult>
  /**
   * Makes a thing that every tool can read. Its kind has to be in `writes`. Give an `id` if it has a
   * name already.
   */
  create(kind: string, data: Data, id?: string): Promise<WriteResult>
  /** Replaces all of its data. `revision` is the one you saw, so that nobody's change gets lost. */
  change(ref: Ref, revision: number, data: Data): Promise<WriteResult>
  /** Its history stays in Flab. */
  remove(ref: Ref, revision: number): Promise<WriteResult>
  /** Tells every tool that wants to hear it. It has to be in `events`. */
  publish(event: string, about: Ref, data?: Data): Promise<void>
  /** Calls `hear` for each such event from now on. It has to be in `listens`. */
  on(event: string, hear: (event: Published) => void): void
  /** The last ones of those in `listens`, or only of one name, the oldest first. */
  events(event?: string): Promise<Published[]>
  /** How some tool describes a kind. Nothing if no tool here does. */
  describe(kind: string): Promise<KindDescription | undefined>
  /**
   * Runs a command on the person's computer. The first time, and whenever the command has changed,
   * Flab asks them, and this waits for the answer. Look at `result`: only a command that isn't in
   * `extension.yaml` is an error.
   */
  run: Run
  /**
   * Goes to where Flab shows this thing: a run in Runs, a work item in Work, and others in the tool
   * that is their page. With a `flab/agent`, Flab opens its map of the agents of
   * the conversation that your panel shows, next to it. Only after a click or a key in your tool. True if it did.
   */
  show(ref: Ref): Promise<boolean>
  /**
   * Opens Flab’s own field for a new work item, as Ctrl+I does. For a button in a place that is empty.
   * Call it only when somebody pressed something in your tool.
   *
   * With a work item, the new one is below it, and the field says so.
   */
  newWork(below?: Ref<'flab/work'>): void
  /**
   * Opens a link. Call it right after a click or a key in your tool. What is in a ticket opens at once.
   * For any other address, Flab asks the person once for each server. True if it was opened.
   */
  open(address: string): Promise<boolean>
  /** This tool's own data, kept in Flab. No other tool can read it. */
  store: {
    get<T>(key: string): Promise<T | undefined>
    set(key: string, value: unknown): Promise<void>
  }
}

fillIn()

// Listens from the moment the module loads, because the shell sends this only once.
const started = new Promise<{ start: Start; port: MessagePort }>((resolve) => {
  addEventListener('message', function listen(event) {
    const port = event.ports[0]
    if (event.source !== parent || !port) return
    removeEventListener('message', listen)
    resolve({ start: event.data, port })
  })
})

/** Tells the shell about an error, which shows it in the panel. Works before `connect()` too. */
function report(error: unknown) {
  const isError = error instanceof Error
  // "Error: " says nothing more than that it is one.
  const kind = isError && error.name !== 'Error' ? `${error.name}: ` : ''
  const message = isError ? kind + error.message : String(error)
  const stack = (isError && error.stack) || ''
  void started.then(({ port }) => {
    port.postMessage({
      type: 'failed',
      message: message.slice(0, mostOfAnError.message),
      stack: stack.slice(0, mostOfAnError.stack),
    } satisfies FromTool)
  })
}

addEventListener('error', ({ error, message }) => {
  // The browser's own complaints, such as about a ResizeObserver, come without an error. WebKit
  // doesn't even name them here: this page has no origin, so it says only "Script error.". What a
  // callback of the tool throws is told all the same, by `reportFromCallbacks`.
  if (error !== undefined && error !== null) report(error)
  else if (!/^(ResizeObserver|Script error)/.test(message)) report(message)
})
addEventListener('unhandledrejection', ({ reason }) => report(reason))

// A file that somebody drops here by mistake, such as beside Flab's field, would be opened by the
// browser in the place of Flab. A field for files of the tool takes them by itself, so it is left
// alone. Whatever else takes them says so with `preventDefault` before the event gets to the window.
const isForFiles = (part: EventTarget) =>
  part instanceof HTMLInputElement && part.type === 'file' && !part.disabled
for (const type of ['dragover', 'drop'] as const)
  addEventListener(type, (event) => {
    if (event.defaultPrevented || !event.dataTransfer?.types.includes('Files')) return
    if (event.composedPath().some(isForFiles)) return
    event.preventDefault()
    event.dataTransfer.dropEffect = 'none'
  })

// WebKit says only "Script error." about what a timer or an event threw here, because this page has
// no origin. Promises and the module itself keep their file and line. Its vendor is WebKit's own.
if (navigator.vendor === 'Apple Computer, Inc.') reportFromCallbacks()

/**
 * Runs the callbacks of timers, events and frames inside a `try`, so that an error in one of them is
 * told with its file and line. Without it, the browser hides both.
 */
function reportFromCallbacks() {
  type Callback = (this: unknown, ...values: unknown[]) => unknown
  const wrapped = new WeakMap<Callback, Callback>()
  const inner = new WeakMap<Callback, Callback>()
  /** Anything that isn't a function stays as it is, such as an object with `handleEvent`. */
  const catching = <T>(given: T): T => {
    if (typeof given !== 'function') return given
    const callback = given as unknown as Callback
    let guarded = wrapped.get(callback)
    if (!guarded) {
      guarded = function (this: unknown, ...values: unknown[]) {
        try {
          return callback.apply(this, values)
        } catch (error) {
          console.error(error)
          report(error)
        }
      }
      wrapped.set(callback, guarded)
      inner.set(guarded, callback)
    }
    return guarded as unknown as T
  }

  const global = globalThis as unknown as Record<string, Callback>
  for (const name of ['setTimeout', 'setInterval', 'requestAnimationFrame', 'queueMicrotask']) {
    const real = global[name] as Callback
    global[name] = (callback, ...rest) => real.call(globalThis, catching(callback), ...rest)
  }

  const events = EventTarget.prototype
  const { addEventListener: add, removeEventListener: remove } = events
  events.addEventListener = function (type, listener, options) {
    add.call(this ?? globalThis, type, catching(listener), options)
  }
  events.removeEventListener = function (type, listener, options) {
    const known = typeof listener === 'function' && wrapped.get(listener as unknown as Callback)
    const added = known ? (known as unknown as EventListener) : listener
    remove.call(this ?? globalThis, type, added, options)
  }

  const observers = globalThis as unknown as Record<string, new (...given: unknown[]) => object>
  for (const name of ['ResizeObserver', 'MutationObserver', 'IntersectionObserver']) {
    const Real = observers[name] as new (...given: unknown[]) => object
    observers[name] = class extends Real {
      constructor(...[callback, ...rest]: unknown[]) {
        super(catching(callback), ...rest)
      }
    }
  }

  // Such as `button.onclick = ...`. A window keeps its own of these on itself.
  const owners = [HTMLElement, SVGElement, Document, MessagePort].map((one) => one.prototype)
  for (const owner of [...owners, globalThis]) {
    for (const name of Object.getOwnPropertyNames(owner)) {
      const property = Object.getOwnPropertyDescriptor(owner, name)
      const { get, set } = property ?? {}
      if (!name.startsWith('on') || !get || !set || !property?.configurable) continue
      Object.defineProperty(owner, name, {
        ...property,
        get() {
          const now = get.call(this)
          return inner.get(now) ?? now
        },
        set(given) {
          set.call(this, catching(given))
        },
      })
    }
  }
}

export async function connect<C extends Contract>(): Promise<Flab<C>> {
  const { start, port } = await started
  const inputs = new Map(Object.entries(start.inputs))
  const comments = new Map<string, WaitingComment[]>()
  let hearingFind: (() => void) | undefined
  let hearingGo: ((entry: number) => void) | undefined
  let hearingSent: ((conversation: string) => void) | undefined
  let earlySent: string | undefined
  let hearingSending: ((message: Sending | null) => void) | undefined
  let earlySending: Sending | null = null
  let hearingFile: ((path: string) => void) | undefined
  let hearingAll: (() => void) | undefined
  let earlyFile: string | undefined
  const watchingComments = new Map<string, (comments: readonly WaitingComment[]) => void>()
  const watchers = new Map<string, (bound: Bound, before?: Ref | null) => void>()
  const selected = new Map<string, (ref: Ref | null) => void>()
  /** What Flab selected last. It can do that before the tool listens. */
  const selections = new Map(Object.entries(start.selections ?? {}))
  const hearing = new Map<string, (event: Published) => void>()
  /** Heard before the tool said what to do with it. */
  let early: Published[] = []
  /** The same object for as long as the tool runs, so that code can keep it. */
  const settings: Settings = { ...start.settings }
  const hearingSettings: ((settings: Settings) => void)[] = []
  const waiting = new Map<number, Waiting>()
  let lastId = 0
  /** Says how high the page is, once something was answered. */
  let answered = () => {}
  /** A question that the tool waits for, unlike what goes on for as long as it takes. */
  const isReading = () => [...waiting.values()].some((one) => !one.onParts && !one.onText)

  const send = (message: FromTool) => port.postMessage(message)

  // biome-ignore lint/suspicious/noExplicitAny: the shell answers each request with its own type
  function ask(request: DistributiveOmit<Request, 'id'>): Promise<any> {
    const id = ++lastId
    // Made here, so that an error names the line that asked and not the one that heard the answer.
    const failure = new Error()
    return new Promise((resolve, reject) => {
      waiting.set(id, {
        resolve,
        reject(message) {
          failure.message = message
          reject(failure)
        },
        binding: 'binding' in request ? request.binding : undefined,
        lasts: 'input' in request && request.input !== undefined,
      })
      send({ ...request, id })
    })
  }

  function run(
    binding: number | undefined,
    command: string,
    values: ActionValues = {},
    { signal, onText }: RunOptions = {},
  ) {
    const answer = ask({ type: 'run', binding, command, values, ...(onText && { follow: true }) })
    const id = lastId
    const mine = waiting.get(id)
    if (mine) mine.onText = onText
    const stop = () => send({ type: 'stop', id })
    if (signal?.aborted) stop()
    signal?.addEventListener('abort', stop, { once: true })
    return answer.finally(() => signal?.removeEventListener('abort', stop))
  }

  function follow(
    input: string,
    binding: number,
    ref: Ref,
    { after, agent, signal }: Parameters<View['follow']>[1],
    onParts: (parts: EntryPart[]) => void | Promise<void>,
  ) {
    const answer = ask({ type: 'follow', input, binding, ref, after, agent })
    const id = lastId
    const mine = waiting.get(id)
    if (mine) {
      mine.onParts = (parts) => {
        // What was on its way when it was stopped.
        if (!signal?.aborted) return onParts(parts)
      }
    }
    const stop = () => send({ type: 'stop', id })
    if (signal?.aborted) stop()
    signal?.addEventListener('abort', stop, { once: true })
    return answer.finally(() => signal?.removeEventListener('abort', stop))
  }

  /** The input moved on. What follows the same thing goes on with the next binding. */
  function forgetReads(before: Bound | undefined, now: Bound) {
    const isSame = before !== undefined && sameRef(before.ref, now.ref)
    for (const [id, request] of waiting) {
      if (request.binding === undefined || request.binding !== before?.binding) continue
      if (request.lasts && isSame) request.binding = now.binding
      else waiting.delete(id)
    }
  }

  port.onmessage = ({ data }: MessageEvent<FromShell>) => {
    switch (data.type) {
      case 'ping':
        return send({ type: 'alive' })
      case 'theme':
        return applyTheme(data.theme)
      case 'settings':
        Object.assign(settings, data.settings)
        for (const hear of hearingSettings) hear(settings)
        return
      case 'input': {
        const before = inputs.get(data.name)
        forgetReads(before, data.bound)
        inputs.set(data.name, data.bound)
        return watchers.get(data.name)?.(data.bound, before?.ref)
      }
      case 'comments':
        comments.set(data.name, data.comments)
        return watchingComments.get(data.name)?.(data.comments)
      case 'find':
        return hearingFind?.()
      case 'go':
        return hearingGo?.(data.at)
      case 'sent':
        if (hearingSent) return hearingSent(data.conversation)
        earlySent = data.conversation
        return
      case 'sending':
        if (hearingSending) return hearingSending(data.message)
        earlySending = data.message
        return
      case 'file':
        if (hearingFile) return hearingFile(data.path)
        earlyFile = data.path
        return
      // A tool that isn't there yet begins with what it begins with.
      case 'all':
        return hearingAll?.()
      case 'selected':
        selections.set(data.name, data.ref)
        return selected.get(data.name)?.(data.ref)
      case 'event': {
        const hear = hearing.get(data.event.event)
        if (hear) return hear(data.event)
        early = [...early, data.event].slice(-mostEarly)
        return
      }
      case 'text':
        try {
          // It can belong to a selection that is over.
          waiting.get(data.id)?.onText?.(data.text)
        } finally {
          send({ type: 'got', id: data.id })
        }
        return
      case 'parts': {
        // An error in there is the tool's, and shows up like any other. It still gets the rest.
        const took = async () => waiting.get(data.id)?.onParts?.(data.parts)
        void took().finally(() => send({ type: 'got', id: data.id }))
        return
      }
      case 'point':
        return point(data.on, (part) => send({ type: 'pointed', part }))
      case 'reply':
        waiting.get(data.id)?.resolve(data.value)
        waiting.delete(data.id)
        return answered()
      case 'error':
        waiting.get(data.id)?.reject(data.message)
        waiting.delete(data.id)
        return answered()
    }
  }

  // The palette and the questions of the shell are outside this page. While one is open, the
  // browser takes the focus away from here, so put it back afterwards.
  let place: Element | null = null
  const remember = () => {
    place = document.activeElement
  }
  addEventListener('focusin', () => {
    place = null
  })
  addEventListener('focus', () => {
    if (document.activeElement === document.body && place instanceof HTMLElement) place.focus()
    place = null
  })

  applyTheme(start.theme)
  send({ type: 'alive' })
  if (start.flows) answered = sayHeight((height) => send({ type: 'height', height }), isReading)

  return {
    settings,
    onSettings: (hear) => void hearingSettings.push(hear),
    watchComments(input, show) {
      watchingComments.set(input, show)
      show(comments.get(input) ?? [])
    },
    onFind(hear) {
      hearingFind = hear
      send({ type: 'finds' })
    },
    goOn: () => send({ type: 'goes-on' }),
    onGo(hear) {
      hearingGo = hear
    },
    onSent(hear) {
      hearingSent = hear
      if (earlySent !== undefined) hear(earlySent)
      earlySent = undefined
    },
    onSending(hear) {
      hearingSending = hear
      if (earlySending) hear(earlySending)
      earlySending = null
    },
    onFile(hear) {
      hearingFile = hear
      if (earlyFile !== undefined) hear(earlyFile)
      earlyFile = undefined
    },
    onAll(hear) {
      hearingAll = hear
    },
    // Without a name, the first one is what to call.
    watch(...given: unknown[]) {
      const [name, show] = (given.length === 1 ? [noInput, given[0]] : given) as [
        string,
        (ref: Ref | null, view: View) => void,
      ]
      const update = ({ binding, ref }: Bound, before?: Ref | null) => {
        const read: View['read'] = (ref, offset) =>
          ask({
            type: 'read',
            binding,
            ref,
            offset,
            ...(ref.kind === 'flab/evidence' && { input: name }),
          })
        show(ref, {
          // Without anything to point at, it's always the same.
          isUpdate:
            before !== undefined && (ref !== null || name === noInput) && sameRef(ref, before),
          read,
          entries: (ref, options) =>
            ask({ type: 'entries', input: name, binding, ref, ...options }),
          follow: (ref, options, show) => follow(name, binding, ref, options, show),
          async picture(ref, picture) {
            const read: PictureData = await ask({
              type: 'picture',
              input: name,
              binding,
              ref,
              picture,
            })
            return new Blob([read.data], { type: read.mime })
          },
          changes: (ref, options) =>
            ask({ type: 'changes', input: name, binding, ref, ...options }),
          history: (ref) => ask({ type: 'history', binding, ref }),
          notes: (ref, before) => ask({ type: 'notes', binding, ref, before }),
          list: (kind, of) => ask({ type: 'list', binding, kind, of: of ?? null }),
          query: (query) => ask({ type: 'query', binding, json: JSON.stringify(query) }),
          run: (...what) => run(binding, ...what),
        })
      }
      watchers.set(name, update)
      const bound = inputs.get(name)
      if (!bound) throw new Error(`"${name}" is not one of the inputs in extension.yaml`)
      update(bound)
    },
    select: (name, ref) => ask({ type: 'select', name, ref }),
    choose: (input, ref) => ask({ type: 'choose', input, ref }),
    onSelected(name, show) {
      selected.set(name, show as (ref: Ref | null) => void)
      const already = selections.get(name)
      if (already) show(already as Parameters<typeof show>[0])
    },
    request(action: string, target: Ref, values?: unknown) {
      remember()
      return ask({ type: 'act', action, target, values: values as ActionValues | undefined })
    },
    create: (kind, data, id) => ask({ type: 'create', kind, json: jsonOf(data), as: id }),
    change: (ref, revision, data) => ask({ type: 'change', ref, revision, json: jsonOf(data) }),
    remove: (ref, revision) => ask({ type: 'remove', ref, revision }),
    publish: (event, about, data = {}) =>
      ask({ type: 'publish', event, about, json: jsonOf(data) }),
    on(event, hear) {
      hearing.set(event, hear)
      const missed = early.filter((one) => one.event === event)
      early = early.filter((one) => one.event !== event)
      for (const one of missed) hear(one)
    },
    events: (name) => ask({ type: 'events', name: name ?? null }),
    describe: (kind) => ask({ type: 'describe', kind }),
    run: (...what) => run(undefined, ...what),
    show: (ref) => ask({ type: 'show', ref }),
    newWork(below) {
      remember()
      send({ type: 'new-work', ...(below && { below }) })
    },
    open(address) {
      remember()
      parent.postMessage(pressed, '*')
      return ask({ type: 'open', address })
    },
    store: {
      get: async (key) => {
        const json: string | null = await ask({ type: 'load', key })
        return json === null ? undefined : JSON.parse(json)
      },
      set: (key, value) => ask({ type: 'save', key, json: JSON.stringify(value) }),
    },
  }
}

/**
 * How long the first height waits for answers, for a tool that always has a question open. Longer
 * than Flab lets one wait for news of a connection, which is 10 s: what a tool shows before that
 * answer has another height, and would take the place of the remembered one.
 */
const longest = 12_000

/**
 * The page gets as high as what is in it, and says so whenever that changes. It says nothing before
 * the first answers are drawn, so that the panel doesn't move while the tool loads. Call what this
 * gives back after each answer.
 */
function sayHeight(say: (height: number) => void, isReading: () => boolean) {
  const sheet = new CSSStyleSheet()
  // A row that isn't drawn yet takes a guessed height, and so would the page.
  sheet.replaceSync(`
html, body { height: auto !important; min-height: 0 !important; }
:root :is(.flab-list, .flab-timeline, .flab-diff) li { content-visibility: visible; }
`)
  document.adoptedStyleSheets.push(sheet)
  let last: number | undefined
  let isFirst = true
  const measure = () => {
    // A frame that isn't laid out has no height, such as in a workspace that isn't shown.
    if (!innerWidth || (isFirst && isReading())) return
    isFirst = false
    const height = Math.ceil(document.documentElement.getBoundingClientRect().height)
    if (height !== last) say(height)
    last = height
  }
  new ResizeObserver(measure).observe(document.body)
  setTimeout(() => {
    isFirst = false
    measure()
  }, longest)
  // Later, so that the tool has drawn the answer and asked what comes after it. A frame that is out
  // of sight gets no sizes observed, so this measures by itself.
  return () => {
    if (isFirst) setTimeout(measure)
  }
}

/** As many events as are kept until the tool calls `on`. */
const mostEarly = 1_000

const jsonOf = (data: Data) => JSON.stringify(data)

const sameRef = (a: Ref | null, b: Ref | null) =>
  a?.connection === b?.connection &&
  a?.kind === b?.kind &&
  a?.id === b?.id &&
  a?.revision === b?.revision &&
  a?.at === b?.at

interface Waiting {
  resolve(value: unknown): void
  reject(message: string): void
  binding: number | undefined
  /** Whether it goes on when the input points at the same thing as before. */
  lasts: boolean
  onText?: RunOptions['onText']
  /** Only what follows something has this. */
  onParts?: (parts: EntryPart[]) => void | Promise<void>
}

type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never
