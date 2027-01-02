<script lang="ts" module>
/** How often each tool failed since the page was loaded. */
const failures = new Map<string, number>()

/** Under which name the browser remembers how high a panel with this tool was. */
export const heightKeyOf = (tool: string) => `height ${tool}`

/** What the shell does for any tool. */
export interface Services {
  api: FlabApi
  /** The user pressed the keys for the command palette inside a tool. */
  onCommands(): void
  /** The same for a new work item. */
  onNewWork(below?: Ref): void
  /** The same for the terminal of the conversation in front. */
  onTerminal(): void
  onNewTalk(): void
  /** Goes to where Flab shows this. True if it did. */
  /** A question or a form of Flab's is open, and nothing switches below it. */
  isBusy(): boolean
  /** `by` is the panel whose tool asks. */
  onShow(ref: Ref, by?: number): Promise<boolean>
  /** Shows what the conversation of this panel changed, beside it. */
  onChange(by: number): Promise<boolean>
  /** Goes on from the conversation of this panel in a second one, beside it. Says what went wrong. */
  onAside(by: number): Promise<string | undefined>
  /** Gives back why it doesn't happen, or how it can go on. */
  onConfirm(
    tool: Tool,
    action: string,
    target: Ref,
    values: ActionValues | undefined,
    /** For a preview: asks in its panel, and not in a dialog. */
    hold: Hold | undefined,
    /** The person pressed something in the tool for it, so there is nothing to ask again. */
    isSure: boolean,
  ): Promise<Consent>
  onAllow(asks: ActionAsks, agreed: boolean): Promise<boolean>
  describe(kind: string): KindDescription | undefined
  /** `by` is the panel whose tool asks. */
  onOpen(tool: Tool, address: string, link: Link, by: number): Promise<boolean>
  /** What the part below a tool needs where a person talks to an engine. */
  talk: TalkServices
}
</script>

<script lang="ts">
import type { KindDescription, Ref, Sending } from '@forkline/flab-tool'
import type { ActionValues, Part, Settings, Theme } from '@forkline/flab-tool/protocol'
import { type Snippet, untrack } from 'svelte'
import AskCommand from './AskCommand.svelte'
import AskIds from './AskIds.svelte'
import { type ActionAsks, type FlabApi, type Place, sentence } from './api.ts'
import { type Chosen, type Failure, mostFailures } from './asked.ts'
import type { Tool } from './board.svelte.ts'
import DayEnd from './DayEnd.svelte'
import DayFile from './DayFile.svelte'
import Framed from './Framed.svelte'
import Words from './form/Words.svelte'
import { withKeyboard } from './frames.ts'
import { backFrom, toTalk } from './hands.ts'
import {
  type Consent,
  type Hold,
  type Host,
  hostTool,
  type Link,
  type Status,
  sameRef,
  type Would,
} from './host.ts'
import Icon from './Icon.svelte'
import { chosenKeys } from './keys.svelte.ts'
import { kindName } from './kinds.ts'
import { whileSeen } from './opened.ts'
import Panel from './Panel.svelte'
import type { Act } from './PanelMenu.svelte'
import ProblemList from './ProblemList.svelte'
import { guardAgainst } from './preview-keyboard.ts'
import { openRecovery } from './recovery.ts'
import TicketSources from './TicketSources.svelte'
import { bringTo, isIn, mayStop } from './talk/keyboard.ts'
import Listed from './talk/Listed.svelte'
import type { Making } from './talk/making.ts'
import OpenFolder from './talk/OpenFolder.svelte'
import OutwardButton from './talk/OutwardButton.svelte'
import { outwardOf } from './talk/outward.svelte.ts'
import Popped from './talk/Popped.svelte'
import Queued from './talk/Queued.svelte'
import { type Queue, reasonWords, titleOf } from './talk/queue.svelte.ts'
import Strip from './talk/Strip.svelte'
import type { TalkServices } from './talk/services.ts'
import TerminalButton from './talk/TerminalButton.svelte'
import TerminalPane from './talk/TerminalPane.svelte'
import ThereStrip from './talk/ThereStrip.svelte'
import type { TalkAbout } from './talk/talk-about.ts'
import { terminalsOf } from './talk/terminals.svelte.ts'
import { isThere } from './talk/there.ts'
import { yourEditor } from './talk/your-editor.svelte.ts'
import { type Asked, CommandRuns } from './tool-commands.svelte.ts'
import { extensionOf, frameOf, isAdded, keyOf, placesIn } from './tools.ts'
import { inFull, visibly } from './visibly.ts'
import WouldLine from './WouldLine.svelte'

interface Input {
  name: string
  ref: Ref | null
  isPinned: boolean
  canFollow: boolean
  /** It is neither named nor changed here. */
  isQuiet?: boolean
}

interface Props {
  id: number
  tool: Tool
  gone: boolean
  services: Services
  theme: Theme
  inputs: Input[]
  /** What is selected in the name of this tool. */
  selections: Record<string, Ref | null>
  /** The values of the tool's settings here. */
  settings?: Settings
  onSelect(name: string, ref: Ref | null): void
  /** Selects in the tool that this input follows. Missing where there is none. */
  onChoose?: (input: string, ref: Ref | null) => boolean
  /** The user selected it. A tool can also select something by itself, such as when it opens. */
  onSelectByUser(name: string): void
  onTogglePin(name: string): void
  /** Shows what the conversation of this panel changed, beside it. */
  onChange?: () => void
  /** For a question on the side. Says what went wrong. */
  onAside?: () => Promise<string | undefined>
  /** A file in the change that the tool shows, or all of it, once for each press that leads there. */
  lead?: { path: string | undefined } | undefined
  /** The person wants to talk in this conversation, or in a new one. `isBegun`: they just began it. */
  onTalk?: (conversation: Ref | null, isBegun?: boolean) => void
  /** Goes up each time that they want a new one, also where there is none yet. */
  newAsked?: number | undefined
  /** On a phone: to the list that this panel came from. */
  onList?: (() => void) | undefined
  /** What it shows says what it is, so its bar is only there for a screen reader. */
  isBare?: boolean
  /** The list of all conversations is beside it, and says who needs the person. */
  hasList?: boolean
  /** Brings that list back, where it gave way to something else. */
  onOthers?: (() => void) | undefined
  /** The queue of this workspace, in the panel where the person goes through it. */
  queue?: Queue | undefined
  /** Where the queue stands, for its own head where the workspace has none. */
  stands?: string | undefined
  /** This panel has the queue, or hasn't any more. */
  onQueue?: ((queue: Queue | undefined) => void) | undefined
  /** What the panels here have selected, which a person can add to a message. */
  picked?: readonly Ref[]
  /** Opens what else there is to choose and do. */
  onMenu?: () => void
  onReload(): void
  /** Missing for one that belongs to its place, such as a preview. */
  onClose?: () => void
  /** What its workspace's file says that can't be done. */
  mistakes?: string[] | undefined
  /** The person is choosing a part of the tool. `onPointed` gets it, or nothing if they stopped. */
  pointing?: boolean
  /** The panel is as high as what the tool shows, up to a limit. */
  flows?: boolean
  /** Its first answers are there, so it has the height that it keeps for them. */
  onSettled?: (() => void) | undefined
  onPointed?: ((chosen: Chosen | undefined) => void) | undefined
  /**
   * Its code is one that an agent wrote and nobody has read, so it can only do what `inPreview` in
   * `host.ts` says. It says what data it is with.
   */
  preview?: 'mine' | 'made-up' | undefined
  tag?: string | undefined
  /** What can be done with the whole workspace, where no row above its panels has it. */
  acts?: Act[] | undefined
  /** What stands beside the title of the workspace elsewhere. */
  head?: Snippet | undefined
  /** More buttons on the bar. */
  extra?: Snippet | undefined
  /** The tool isn't one of yours yet, so it has nothing that it kept. */
  isNew?: boolean
  /** Opens the preview where there is more room. */
  onLarge?: (() => void) | undefined
  /** How it goes, for who opens it. */
  onStatus?: ((status: Status) => void) | undefined
  /** For a preview: what fails in it now, so that somebody can have it repaired. */
  onFailures?: ((failures: Failure[]) => void) | undefined
  /** The person talks here to have a tool made. See `talk/making.ts`. */
  making?: Making | undefined
  /** What is in the place of the tool before a conversation begins. */
  before?: Snippet | undefined
}

const {
  id,
  tool,
  gone,
  services,
  theme,
  inputs,
  selections,
  settings,
  onSelect,
  onChoose,
  onSelectByUser,
  onTogglePin,
  onTalk,
  newAsked,
  onChange,
  onAside,
  lead,
  onList,
  isBare = false,
  hasList = false,
  onOthers,
  queue,
  stands,
  onQueue,
  picked = [],
  onMenu,
  onReload,
  onClose,
  mistakes = [],
  pointing = false,
  flows = false,
  onSettled,
  onPointed,
  preview,
  tag,
  acts,
  head,
  extra,
  isNew = false,
  onLarge,
  onStatus,
  onFailures,
  making,
  before,
}: Props = $props()

let host = $state.raw<Host>()
let status = $state<Status>('starting')
let reason = $state<string>()
/** What nothing in the tool caught. The words are the tool's, so they are shown as plain text. */
let error = $state.raw<{ message: string; place: Place | null }>()
/** Whether it ever got as far as saying that it's there. */
let started = $state(false)
/** It failed before, and now again. */
let again = $state(false)
let failed = false

/** Counts this time once. */
function fail() {
  // A preview has its own way out, and what fails in it says nothing about a tool that was kept.
  if (failed || preview) return
  failed = true
  const count = (failures.get(tool.name) ?? 0) + 1
  failures.set(tool.name, count)
  again = count > 1
}

const off = $derived('off' in tool && tool.off === true)
/** The screen of this tool. One of somebody else is turned off and on with all of its extension. */
const recovery = () =>
  openRecovery(
    isAdded(tool.name)
      ? { do: 'extension', kind: 'extension', name: extensionOf(tool.name) }
      : { do: 'extension', kind: 'tool', name: keyOf(tool.name) },
  )
/** For one of somebody else, its own screen. For any other, the first one. */
const help = () => (isAdded(tool.name) ? recovery() : openRecovery())

const { connections, looking: asking } = untrack(() => services.api)
const working = $derived(tool.version !== null)
const problems = $derived(tool.problems ?? [])

/** A tool that takes other things too, such as the map of agents, shows tickets once it has one. */
/** A repository only narrows what is shown, so it counts for none of this. */
const takesMore = $derived(
  Object.values(tool.inputs).some((kind) => kind !== 'flab/ticket' && kind !== 'flab/repository'),
)
const showsTickets = $derived(
  tool.reads.includes('flab/ticket') &&
    (!takesMore || inputs.some(({ ref }) => ref?.kind === 'flab/ticket')),
)

const subject = $derived.by(() => {
  // Below the field stands where it works, and of which product that is.
  if (tool.talks) return
  const ref = inputs.find((input) => input.ref && !input.isQuiet)?.ref
  // The id of one of these says nothing to a person, and the tool shows its title.
  const titled = ['flab/run', 'flab/work', 'flab/conversation', 'flab/connection']
  if (!ref || titled.includes(ref.kind)) return
  return { kind: ref.kind, word: kindName(ref.kind), name: visibly(ref.id) }
})

const conversation = $derived(inputs.find(({ name }) => name === tool.talks)?.ref ?? null)
/** The message on its way from the field below. The tool shows it, in the place that it will have. */
let sending = $state.raw<Sending | null>(null)
/** The tool loads meanwhile, so that it is there with the first message. */
const isBefore = $derived(before !== undefined && !conversation && !sending)
/** The id of the conversation on this computer that is talked in here. */
const talked = $derived(conversation && !isThere(conversation) ? conversation.id : undefined)
/** The conversation here that this shows something of, whose map may miss what is elsewhere. */
const mapped = $derived(
  tool.reads.includes('flab/connection')
    ? inputs.find(({ ref }) => ref?.kind === 'flab/conversation' && !isThere(ref))?.ref
    : undefined,
)
/** Other conversations in which an agent asks something. */
const others = $derived(
  services.talk.asking.filter(({ ref }) => ref.id !== conversation?.id).length,
)

/** What Flab's own part below the tool knows of the conversation, for the bar above it. */
let about = $state.raw<TalkAbout>()
const isTalk = $derived(!!tool.talks && onTalk !== undefined)
/** Asks that part for one of its forms. */
const ask = (what: 'next' | 'commit' | 'work-on' | 'find' | 'about' | 'rename' | 'aside', detail?: string) =>
  panel?.querySelector('.strip')?.dispatchEvent(new CustomEvent(`flab:${what}`, { detail }))
/** There the shell shows it, and so do its panels. */
const isHere = $derived(!conversation || !isThere(conversation))

const yours = untrack(() => yourEditor(services.api.talks))
/** A preview is code that nobody has read, so nothing that starts a program is around it. */
const folder = $derived(isTalk && talked && !preview ? about?.folder : undefined)
$effect(() => {
  if (folder) untrack(() => void yours.read())
})

/** The same there: a shell is for no code that nobody has read. */
const terminals = $derived(
  isTalk && talked && !preview ? terminalsOf(services.api.talks, talked) : undefined,
)
/** And so is a press that commits or pushes. */
const outward = $derived(
  isTalk && talked && !preview && about?.changes !== undefined
    ? outwardOf(services.api.talks, talked)
    : undefined,
)
/** After the terminal, the person goes on with their message. */
function toMessage() {
  const field = panel?.querySelector<HTMLElement>('[data-draft]')
  // On a phone that would open the keyboard, over what they want to see.
  const isRoomy = !matchMedia('(width < 760px)').matches
  const target =
    isRoomy && field?.checkVisibility() ? field : panel?.querySelector<HTMLElement>('[data-terminal]')
  target?.focus({ preventScroll: true })
  target?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
}

const commands = untrack(() => new CommandRuns(services.api.commands, tool.name))
const asked = $derived(commands.asked[0])
/** The names of the commands that take a while. */
const slow = $derived([...new Set(commands.slow.map(({ command }) => command))].join(', '))
/**
 * The question that the person looks at. If the tool takes it back, it goes away, and another one
 * never appears in its place under a finger that is about to press the button.
 */
let looking = $state.raw<Asked>()
let page = $state<HTMLIFrameElement>()
/** The tool finds words in what it shows. */
let finds = $state(false)
/** There is something to look through: a panel for a conversation can have none yet. */
const searches = $derived(finds && !(isTalk && !conversation))
let panel = $state<HTMLElement>()
/** Whether the person set their own end of the day. Missing until Flab has looked. */
let ownDay = $state<boolean>()
const dayEndForm = Symbol()
/**
 * What a person did with a conversation is for no tool, so Flab draws its own list of them itself. A
 * copy of the tool that somebody changed is a tool like any other.
 */
const attention = $derived(
  ['flab/conversations', 'flab/queue'].includes(tool.name) && tool.from === 'flab' && !preview
    ? services.api.attention
    : undefined,
)
/** Then Flab draws the panel itself: the list, or the end of the day in place of its own draft. */
const replaced = $derived(
  attention !== undefined ||
    (tool.name === 'flab/day-end' && tool.from === 'flab' && ownDay !== false),
)

// A preview does nothing outside of itself. What it would do is a line in its panel.

let line = $state.raw<Would & { answer(yes: boolean): void }>()
/**
 * The person left the last one. There is none after it until they press something in the preview, and
 * where Flab can't tell that for certain, there is none any more. See `preview-keyboard.ts`.
 */
let isLeft = false
/** The person asked for the line, so it comes into sight. Otherwise nothing moves. */
let bringsLine = false

function hold(what: Would, wasPressed: boolean | 'perhaps') {
  if (wasPressed !== true && (line || isLeft)) return Promise.resolve(false)
  line?.answer(false)
  isLeft = false
  bringsLine = wasPressed === true
  return new Promise<boolean>((resolve) => {
    line = {
      ...what,
      answer(yes) {
        line = undefined
        resolve(yes)
      },
    }
  })
}

function answerLine(yes: boolean) {
  isLeft = !yes
  line?.answer(yes)
}

function answerCommand(answer: 'yes' | 'no' | 'later') {
  const question = looking
  looking = undefined
  if (answer === 'later' || !question) return
  commands.answer(question, answer === 'yes')
  // The button that opened the question is gone.
  if (!commands.asked[0]) bringTo(page)
}

/** Higher ones scroll. */
const highest = 560
/** Milliseconds that a message which Flab has may stay pale, if no entry comes for it. */
const longestPale = 3_000
/** As the tool said it the last time, so that the page doesn't jump when it opens. */
const heightKey = untrack(() => heightKeyOf(tool.name))
let height = $state(Number(localStorage.getItem(heightKey)) || 120)

/** Whether the tool said how high it is, which it does with its first answers drawn. */
let measured = $state(false)
let dayRead = $state(false)
let listRead = $state(false)
/** Flab’s question about ids is below the tool. */
let idsAsked = $state(false)

function setHeight(now: number) {
  measured = true
  height = Math.min(now, highest)
  localStorage.setItem(heightKey, String(height))
}

/**
 * Missing until Flab is there. Whoever else has the port would answer in the name of the tool. So one
 * that was still loading when Flab went away begins again, and one that has loaded stays.
 */
let src = $state<string>()
$effect.pre(() =>
  untrack(() =>
    services.api.onConnection((now) => {
      if (now === 'live') src ??= frameOf(tool)
      else if (!started && status !== 'stopped') {
        src = undefined
        status = 'starting'
      }
    }),
  ),
)

/** Whether all that this panel shows at first is there, also if that is that it can't be. */
const settled = $derived(
  !working ||
    status === 'stopped' ||
    status === 'stuck' ||
    ((attention ? listRead : replaced || measured) &&
      (tool.name !== 'flab/day-end' || ownDay !== undefined) &&
      (!tool.reads.includes('flab/day') || dayRead)),
)
$effect(() => {
  if (settled) untrack(() => onSettled?.())
})

/** The line of the tool's own source. */
async function placeOf(stack: string) {
  const { name, version } = tool
  const places = placesIn(stack)
  if (!version || places.length === 0) return null
  // Without the line, the rest still helps.
  return services.api.where(name, version, places).catch(() => null)
}

async function pointed(part: Part | null) {
  if (!part) return onPointed?.(undefined)
  const isPanel = tool.panel === true
  onPointed?.({ part, isPanel, place: isPanel ? null : await placeOf(part.stack) })
}

/** What it threw, if somebody wants to hear of it. */
let thrown = $state.raw<Failure[]>([])

async function onFailed(message: string, stack: string) {
  // The first one is most likely the cause of the others.
  const isShown = !error
  const isKept =
    onFailures !== undefined &&
    thrown.length < mostFailures &&
    !thrown.some((one) => one.message === message)
  if (!isShown && !isKept) return
  if (isShown) {
    fail()
    error = { message, place: null }
  }
  if (isKept) thrown = [...thrown, { message, place: null }]
  const place = await placeOf(stack)
  if (error?.message === message) error = { message, place }
  if (isKept) thrown = thrown.map((one) => (one.message === message ? { message, place } : one))
}

/** That it doesn't run or answer, in words, or nothing. */
const silence = $derived.by(() => {
  if (!working) return
  if (status === 'stopped') return `Flab stopped this tool. ${reason}`
  // Before it started, what it threw says why.
  if (status !== 'stuck' || (!started && thrown.length > 0)) return
  if (started || tool.from === 'flab') return 'This tool isn’t responding.'
  return 'This tool hasn’t started, so it isn’t responding. Does its code call connect()?'
})

$effect(() => {
  const quiet = silence ? [{ message: silence, place: null }] : []
  const all = [...thrown, ...quiet].slice(0, mostFailures)
  untrack(() => onFailures?.(all))
})

/** What the tool knows about its selections. */
const known = untrack(() => ({ ...selections }))

function connect(frame: HTMLIFrameElement) {
  return untrack(() => {
    let isHere = true
    finds = false
    const connected = hostTool(frame, {
      manifest: tool,
      api: services.api,
      theme,
      inputs: Object.fromEntries(inputs.map(({ name, ref }) => [name, ref])),
      selections,
      settings,
      onHeight: flows ? setHeight : undefined,
      hold: preview && hold,
      isNew,
      onStatus: (next, why) => {
        // The frame went away, and nothing stopped the tool.
        if (!isHere) return
        status = next
        if (next === 'stopped' || next === 'stuck') fail()
        started ||= next === 'ready'
        reason = why
        onStatus?.(next)
      },
      onSelect(name, ref) {
        known[name] = ref
        onSelect(name, ref)
        const byUser = () => isIn(frame)
        if (byUser()) return onSelectByUser(name)
        // The focus comes from the tool's process by another way, sometimes after the message.
        setTimeout(() => byUser() && onSelectByUser(name), 150)
      },
      onChoose: (input, ref) => !services.isBusy() && (onChoose?.(input, ref) ?? false),
      onCommands: services.onCommands,
      onNewWork: services.onNewWork,
      // One of somebody else could move what a person types into a shell.
      onNewTalk: preview ? undefined : services.onNewTalk,
      onTerminal: tool.from === 'flab' && !preview ? services.onTerminal : undefined,
      onShow: (ref) => services.onShow(ref, id),
      onConfirm: (...what) => services.onConfirm(tool, ...what),
      onAllow: services.onAllow,
      describe: services.describe,
      onRun: (...what) => commands.run(...what),
      onOpen: (address, link) => services.onOpen(tool, address, link, id),
      onFailed,
      onPointed: pointed,
      onFinds: () => {
        finds = true
      },
      onGoesOn: () => {
        // They can have gone elsewhere meanwhile, or into what has opened.
        if (withKeyboard() === page && !services.isBusy()) backFrom(panel)
      },
      onFind: () => {
        if (searches && !services.isBusy()) find()
      },
    })
    host = connected
    return () => {
      isHere = false
      connected.close()
      line?.answer(false)
    }
  })
}

let paleFor: ReturnType<typeof setTimeout> | undefined
function sends(message: Sending | null, isThere = false) {
  clearTimeout(paleFor)
  // Another one shows it then, or none.
  if (isThere) sending = null
  else sending = message
  const shows = host?.sending(message) ?? false
  // The tool took it away as soon as its entry came. One without an entry goes too.
  if (isThere) paleFor = setTimeout(() => host?.sending(null), longestPale)
  return shows
}

/** What Flab's own part below the tool chose. A tool hears of one that a message just began. */
function chose(to: Ref | null, isBegun?: boolean) {
  if (to && isBegun) host?.sent(to.id)
  onTalk?.(to, isBegun)
}

const isHereNow = () => status === 'ready' && page?.checkVisibility() === true
function find() {
  bringTo(page)
  host?.find()
}
/**
 * The keys for finding look through the conversation, also from the field. In a tool, Flab's script
 * there takes them, and where no tool finds anything, they are the browser's.
 */
function findHere(event: KeyboardEvent) {
  if (event.defaultPrevented || !searches || chosenKeys.actionFor(event) !== 'find') return
  if (!isHereNow() || services.isBusy()) return
  const at = event.target instanceof Element ? event.target.closest('section:has(> .framed)') : null
  if (at ? at !== panel : !isTalk) return
  event.preventDefault()
  find()
}

// For who wants the keyboard in the tool: before now, its frame couldn't take it.
$effect(() => {
  if (status === 'ready') page?.dispatchEvent(new Event('flab:ready', { bubbles: true, composed: true }))
})
$effect(() => {
  if (!lead || status !== 'ready') return
  const { path } = lead
  untrack(() => (path === undefined ? host?.goToAll() : host?.goToFile(path)))
})
$effect(() => host?.setTheme(theme))
$effect(() => host?.setSettings(settings))
$effect(() => host?.setKeys(chosenKeys.inTools(searches)))
$effect(() => {
  if (!onPointed || status !== 'ready') return
  host?.point(pointing)
  if (!pointing) return
  // On a phone, it's below the form. The keys have to arrive in it too.
  page?.scrollIntoView({ block: 'nearest' })
  bringTo(page)
})
$effect(() => {
  for (const { name, ref } of inputs) host?.setInput(name, ref)
})
/** What somebody wrote in this tool, and which waits at the field. A preview gets nobody's words. */
$effect(() => {
  if (preview || !tool.requests.includes('flab/conversation.comment')) return
  for (const { name, ref } of inputs) {
    if (ref !== null && ref.kind !== 'flab/conversation') continue
    host?.setComments(name, ref ? services.talk.drafts.commentsOf(ref.id, tool.name) : [])
  }
})
$effect(() => {
  for (const [name, ref] of Object.entries(selections)) {
    if (sameRef(known[name] ?? null, ref)) continue
    known[name] = ref
    host?.setSelection(name, ref)
  }
})

const followable = $derived(inputs.filter(({ canFollow }) => canFollow))
const isShown = $derived(inputs.some(({ isQuiet }) => !isQuiet))
const isPinned = $derived(followable.every((input) => input.isPinned))
const isPartly = $derived(!isPinned && followable.some((input) => input.isPinned))

/** Pins all that aren't yet, or lets all of them follow again. */
function togglePins() {
  const was = isPinned
  for (const input of followable.filter((one) => one.isPinned === was)) onTogglePin(input.name)
}
</script>

<Panel
  title={tool.title}
  heading={isTalk && isHere ? ((queue?.current && titleOf(queue.current)) ?? about?.title ?? '') : undefined}
  tag={tag ?? (isTalk && queue?.reason ? reasonWords[queue.reason] : undefined)}
  tone={tag || !isTalk ? undefined : queue?.reason && (queue.reason === 'stopped' ? 'bad' : queue.reason === 'back' ? 'good' : 'waits')}
  {subject}
  {isBare}
  id="slot-{id}"
  tabindex={-1}
  style={preview && 'position: relative; overflow: clip'}
  bind:element={panel}
>
  {#snippet before()}
    {#if onList}
      <button class="back" aria-label="All conversations" onclick={onList}>
        <Icon path="M15 5l-7 7 7 7" />
      </button>
    {/if}
  {/snippet}
  {#snippet buttons()}
    {@render extra?.()}
    {#if !isBare}{@render head?.()}{/if}
    {#if slow}
      <button
        class="small"
        title="{slow} is running"
        aria-label="Stop {slow}"
        onclick={() => commands.stop()}
      >
        Stop
      </button>
    {/if}
    {#if isTalk && conversation && others && !onList && !hasList && !queue && !making}
      <button class="others" onclick={() => (onOthers ? onOthers() : onTalk?.(null))}>
        {others} more {others === 1 ? 'needs' : 'need'} you
      </button>
    {/if}
    <!-- One button for the panel. What each input does by itself is under "More". -->
    {#if followable.length > 0 && !isTalk}
      <button
        class="small"
        aria-pressed={isPartly ? 'mixed' : isPinned}
        title={isPinned ? 'Follow the selection again' : 'Keep showing this one'}
        onclick={togglePins}
      >
        {isPinned ? 'Pinned' : isPartly ? 'Pin the rest' : 'Pin'}
      </button>
    {/if}
    {#if outward && about?.changes !== undefined}
      {#key outward}
        <OutwardButton {outward} sign={about.changes} onPress={() => ask('commit')} />
      {/key}
    {/if}
    {#if folder && talked}
      <OpenFolder id="slot-{id}-editor" conversation={talked} {folder} {yours} />
    {/if}
    {#if terminals}<TerminalButton {terminals} />{/if}
    <!-- Nothing of what it has is there before a conversation that makes something begins. -->
    {#if isTalk && (conversation || !making)}
      <div class="menu">
        <Popped
          id="slot-{id}-menu"
          label="More about this conversation"
          about="More about this conversation"
          title="More"
          look="icon"
          width={270}
        >
          {#snippet words()}<Icon path="M5 12h.01M12 12h.01M19 12h.01" />{/snippet}
          {#snippet children(close)}
            {#snippet row(words: string, does: () => void)}
              <button
                class="pop-row"
                onclick={() => {
                  close()
                  does()
                }}>{words}</button
              >
            {/snippet}
            {#each acts?.filter(({ isFirst }) => isFirst) as act (act.words)}
              {@render row(act.words, act.does)}
              <hr>
            {/each}
            {#if conversation}
              {#if outward && !outward.isNone}
                {@render row('Commit, push, pull request…', () => ask('commit'))}
              {/if}
              {#if about?.canGoOn}{@render row('Next step…', () => ask('next'))}{/if}
              {#if about?.canGoAside}{@render row('Ask on the side', () => ask('aside'))}{/if}
              {#if about?.isOpen}
                {@render row(
                  about.hasWork ? 'Another work item…' : 'Put it on a work item…',
                  () => ask('work-on'),
                )}
              {/if}
              {#if isHere && about?.isThere}{@render row('Rename…', () => ask('rename'))}{/if}
              {#if about?.isThere}{@render row('About this conversation', () => ask('about'))}{/if}
              {#if finds && isHereNow()}{@render row('Find in it', find)}{/if}
              {@render row('New conversation', () => onTalk?.(null))}
            {/if}
            {#if folder && yours.here?.problem && yours.here.editors.length === 0}
              <!-- Who wants no editor finds it only here. -->
              <p class="no-editor"><Words text={sentence(yours.here.problem)} /></p>
            {/if}
            {#if isHere}
              {@render row('Find or delete conversations', () => ask('find'))}
              {#if about?.hasCopy}
                {@render row('Remove the copy…', () => ask('find', 'remove-copy'))}
              {/if}
              {#if about?.isThere}{@render row('Delete…', () => ask('find', 'delete'))}{/if}
            {/if}
            {const below = $derived(acts?.filter(({ isFirst }) => !isFirst) ?? [])}
            {#if below.length > 0}
              <hr>
              {#each below as act, at (act.words)}
                {#if act.about && act.about !== below[at - 1]?.about}
                  <p class="no-editor">{act.about}</p>
                {/if}
                {@render row(act.words, act.does)}
              {/each}
            {/if}
            {#if onMenu || onClose}
              <hr>
              {#if onMenu}{@render row('This panel…', onMenu)}{/if}
              {#if onClose}{@render row('Close this panel', onClose)}{/if}
            {/if}
          {/snippet}
        </Popped>
      </div>
    {:else if !isTalk && onMenu && (isShown || Object.keys(selections).length > 0 || tool.settings?.length || acts?.length)}
      <button class="menu" aria-label="More about {tool.title}" aria-haspopup="dialog" onclick={onMenu}>
        <Icon path="M5 12h.01M12 12h.01M19 12h.01" />
      </button>
    {/if}
    {#if onClose && !isTalk}
      <button class="close" aria-label="Close {tool.title}" onclick={onClose}>
        <Icon path="M6 6l12 12M18 6L6 18" />
      </button>
    {/if}
  {/snippet}

  <!-- Always there, so that a screen reader says it when it appears. -->
  <div class={['notes', !working && 'alone']} role="status">
    {#if asked}
      <div class="note asks">
        <span>
          This tool wants to run the command <code>{asked.question.command}</code> on your
          computer.
        </span>
        <button onclick={() => (looking = asked)}>Look at it</button>
      </div>
    {/if}
    {#if commands.waits}
      <div class="note">
        <span>This extension waits for your yes, so it runs nothing.</span>
        <a href="#tools/others">Look at it</a>
      </div>
    {/if}
    {#each mistakes as mistake}
      <p class="note">{mistake}</p>
    {/each}
    {#if off}
      <div class="note">
        <span>This tool is off on this computer.</span>
        <button onclick={recovery}>Turn it on</button>
      </div>
    {:else if gone && isAdded(tool.name)}
      <p class="note">
        This extension isn’t in your list any more. {working ? 'You see it as it was.' : ''}
      </p>
    {:else if gone}
      <p class="note">
        The folder of this tool is gone. {working ? 'You see it as it was. ' : ''}What it stored is
        kept, and it goes on when the folder is back.
      </p>
    {:else if problems.length > 0}
      <div class="note mistakes">
        <p>
          {working
            ? 'Your last change doesn’t work yet. You see the last version that did.'
            : 'This tool doesn’t work yet.'}
        </p>
        <ProblemList {problems} />
        {#if !working}
          <button onclick={help}>Open the recovery screen</button>
        {/if}
      </div>
    {:else if !working}
      <p class="quiet waiting">Flab is building this tool.</p>
    {/if}
  </div>

  {#if error}
    <div class="note" role="alert" data-tool={tool.name} data-from={tool.from}>
      <div class="error">
        <strong>Error in this tool{error.place ? ':' : ''}</strong>
        {#if error.place}<code>{visibly(error.place.file)}:{error.place.line}</code>{/if}
        <p>It says:</p>
        <pre>{inFull(error.message)}</pre>
      </div>
      <button onclick={() => (error = undefined)}>Hide</button>
    </div>
  {/if}

  {#if working && (status === 'stopped' || (status === 'stuck' && (started || !error)))}
    <div class="note" role="alert">
      <span>
        {#if status === 'stopped'}
          Flab stopped this tool. {reason}
        {:else if started || tool.from === 'flab'}
          This tool isn’t responding.
        {:else}
          This tool hasn’t started, so it isn’t responding. Does its code call
          <code>connect()</code>?
        {/if}
      </span>
      <button onclick={onReload}>Reload</button>
    </div>
  {/if}

  {#if again && working}
    <div class="note">
      <span>This tool keeps failing.</span>
      <button onclick={help}>Open the recovery screen</button>
    </div>
  {/if}

  {#if isBefore}<div class="before">{@render before?.()}</div>{/if}
  {#if working && status !== 'stopped'}
    {#if src && !replaced}<Framed
      bind:frame={page}
      onFrame={(frame) => {
        mayStop(frame, () => host?.close('It took the keyboard while you wrote.'))
        const ends = [connect(frame), preview ? guardAgainst(frame, () => panel) : undefined]
        return () => {
          for (const end of ends) end?.()
        }
      }}
      {@attach (place: HTMLElement) => {
        // A tool that nobody asked to see says nothing about what they have read.
        const id = preview ? undefined : talked
        return id ? whileSeen(place, (isOn) => services.api.sawConversation(id, isOn)) : undefined
      }}
      {src}
      title={tool.title}
      sandbox="allow-scripts"
      isStarting={!started}
      class={{ flows, bare: isBare, later: isBefore }}
      style={flows ? `height: ${height}px` : undefined}
    />{/if}
    {#if preview}
      <WouldLine
        what={line}
        isAsked={() => bringsLine}
        answer={answerLine}
        onLeave={() => bringTo(page)}
        {onLarge}
      />
    {/if}
    {#if showsTickets && connections && asking}
      <TicketSources
        {connections}
        looking={asking}
        quiet={flows || takesMore}
        asks={'asks' in tool ? (tool.asks as string[]) : []}
      />
    {/if}
    {#if attention && tool.name === 'flab/queue'}
      <Queued
        api={services.api}
        {attention}
        services={services.talk}
        repository={inputs.find(({ name }) => name === 'repository')?.ref?.id}
        selected={selections.conversation?.id}
        {flows}
        {head}
        {stands}
        onChoose={(ref) => {
          onSelect('conversation', ref)
          onSelectByUser('conversation')
        }}
        onShow={(ref) => void services.onShow(ref)}
        onRead={() => (listRead = true)}
        {onQueue}
      />
    {:else if attention}
      <Listed
        id="list-{id}"
        api={services.api}
        {attention}
        services={services.talk}
        product={inputs.find(({ name }) => name === 'product')?.ref?.id}
        selected={selections.conversation?.id}
        {flows}
        {isBare}
        {head}
        onChoose={(ref) => {
          onSelect('conversation', ref)
          onSelectByUser('conversation')
          if (ref) void toTalk(ref.id)
        }}
        onShow={(ref) => void services.onShow(ref)}
        onRead={() => (listRead = true)}
      />
    {/if}
    {#if tool.name === 'flab/day-end'}
      <DayEnd
        api={services.api}
        products={services.talk.products}
        onOwn={(own) => (ownDay = own)}
        onShow={(conversation) => void services.onShow(conversation)}
        onForm={(open) => {
          if (open) services.talk.forms.add(dayEndForm)
          else services.talk.forms.delete(dayEndForm)
        }}
      />
    {/if}
    {#if tool.reads.includes('flab/day')}
      <DayFile api={services.api} whole={flows} onRead={() => (dayRead = true)} />
    {/if}
  {/if}
  {#if mapped && working && connections}
    {#key mapped.id}
      <AskIds
        api={services.api}
        conversation={mapped}
        rank={(tool.talks ? 1_000_000 : 0) + id}
        onAnswered={() => bringTo(page)}
        onShows={(isShown) => {
          idsAsked = isShown
        }}
      />
    {/key}
  {/if}
  {#if tool.talks && onTalk && conversation && isThere(conversation)}
    <ThereStrip
      id="talk-{id}"
      api={services.api}
      services={services.talk}
      {conversation}
      onChoose={onTalk}
    />
  {:else if tool.talks && onTalk}
    <Strip
      id="talk-{id}"
      api={services.api}
      services={services.talk}
      {conversation}
      selected={picked}
      asksBelowTool={idsAsked}
      isAlone={settings?.list === 'beside'}
      {making}
      {newAsked}
      onChoose={chose}
      {onChange}
      {onAside}
      onSending={sends}
      onGo={(at) => host?.go(at)}
      bind:about
      {queue}
    />
  {/if}
  {#if terminals}
    {#key terminals}
      <TerminalPane
        id="slot-{id}-terminal"
        {terminals}
        talks={services.api.talks}
        {theme}
        onLeave={toMessage}
      />
    {/key}
  {/if}
</Panel>

{#if looking && commands.asked.includes(looking)}
  <AskCommand
    title={tool.title}
    question={looking.question}
    values={looking.values}
    answer={answerCommand}
  />
{/if}

<svelte:window onfocus={() => folder && void yours.read()} onkeydown={findHere} />

<style>
  button {
    padding: 0 10px;
    background: none;
    color: var(--flab-text-quiet);
  }

  button[aria-pressed='true'],
  button[aria-pressed='mixed'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .menu,
  .close {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
  }

  .menu {
    margin-right: -10px;
    padding: 0;
  }

  /* Three dots, which would be hard to see as thin as the lines of the other icons. */
  .menu :global(svg) {
    stroke-width: 3.5;
  }

  .close {
    margin-right: calc(-1 * min(12px, var(--flab-space-panel)));
    padding: 0;
  }

  .others {
    flex: none;
    min-height: 28px;
    padding: 0 10px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12.5px;
  }

  div.menu {
    width: auto;
  }

  .no-editor {
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .back {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    margin-left: -12px;
    padding: 0;
  }

  .notes {
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-height: 0;
    max-height: 50%;
    overflow: auto;
  }

  /* The tool waits for the answer, so all of the question has room before it. */
  .notes:has(.asks) {
    max-height: none;
  }

  .notes.alone {
    flex: 1;
    max-height: none;
  }

  .note {
    display: flex;
    flex: none;
    align-items: center;
    gap: 20px;
    padding: 6px var(--flab-space-frame);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  /* Beside the button, a small panel has only a few letters of it in a line. */
  .asks {
    flex-wrap: wrap;
    gap: 2px 20px;
    padding-block: 4px;

    > span {
      flex: 1 1 150px;
    }

    @media (pointer: fine) and (width >= 760px) {
      > button {
        min-height: 36px;
      }
    }
  }

  /* What a tool is called or says can be one long word. */
  .note > :not(button) {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .note button {
    flex: none;
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  .mistakes {
    display: grid;
    flex: 0 1 auto;
    justify-content: stretch;
    padding-block: 10px;
    overflow: auto;
  }

  .error {
    min-width: 0;
    max-height: 30vh;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  /* Its words, and not Flab's, whatever they say. */
  .error pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    overflow: clip;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  .waiting {
    margin: auto;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  /* A theme without padding gives the frame its room outside the panel's edge. */
  :global(section > .framed) {
    flex: 1;
    min-height: 0;
    margin: 0 calc(var(--flab-space-panel) - var(--flab-space-frame));
    border-radius: 0 0 var(--flab-shape-panel) var(--flab-shape-panel);
  }

  /* Nothing is above it. */
  :global(section > .framed.bare) {
    border-radius: var(--flab-shape-panel);
  }

  :global(section > .framed.flows) {
    flex: 1 0 auto;
  }

  /* It loads out of sight while something else is in its place. */
  :global(section > .framed.later) {
    flex: none;
    height: 0;
    visibility: hidden;
  }

  .before {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }
</style>
