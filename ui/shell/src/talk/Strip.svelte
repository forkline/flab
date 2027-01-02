<script lang="ts">
/**
 * Where a person talks to an engine: below whichever tool shows the conversation, and outside its
 * frame. A tool can't reach any of this. See `docs/decisions/0057-the-field-is-flabs.md`.
 */
import type { Conversation, Ref, Sending } from '@forkline/flab-tool'
import { onDestroy, tick, untrack } from 'svelte'
import { on } from 'svelte/events'
import { type FlabApi, Refusal } from '../api.ts'
import { type KnownModels, ModelsOf, nameOfModel } from '../form/models.svelte.ts'
import { handBack } from '../hands.ts'
import Icon from '../Icon.svelte'
import { exactly, quoted, untitled, visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import About from './About.svelte'
import AddPicture from './AddPicture.svelte'
import AddSelected from './AddSelected.svelte'
import Along from './Along.svelte'
import AskCard from './AskCard.svelte'
import AskForm from './AskForm.svelte'
import { agentIn, askedOf } from './asks.ts'
import ChangedHere from './ChangedHere.svelte'
import ChangedWords from './ChangedWords.svelte'
import { isOldIn } from './context.ts'
import { mostCards, mostComments, newOne } from './drafts.svelte.ts'
import EngineModel from './EngineModel.svelte'
import { effortFor, nameOfLevel } from './effort.ts'
import { canAddTo, canGoAside, noPicturesWith } from './engines.ts'
import { createEnter } from './enter.svelte.ts'
import FieldMenu from './FieldMenu.svelte'
import Finder from './Finder.svelte'
import { createFieldPictures } from './field-pictures.svelte.ts'
import { cardOfFile } from './file-card.ts'
import { formOf, withOwn } from './form.ts'
import GetsFull from './GetsFull.svelte'
import { createGuard } from './guard.svelte.ts'
import { goAlong, mostPictures, nameOf } from './kept-pictures.ts'
import LargePicture from './LargePicture.svelte'
import { notSentOf } from './left-behind.svelte.ts'
import lookPrompt from './look.md?raw'
import Made from './Made.svelte'
import ModeChoice from './ModeChoice.svelte'
import type { Making } from './making.ts'
import { ownModeOf, sendsIn, shownOf } from './mode.ts'
import NewAbout from './NewAbout.svelte'
import NewTalk from './NewTalk.svelte'
import NewWhere from './NewWhere.svelte'
import NextStep from './NextStep.svelte'
import Now from './Now.svelte'
import Onward from './Onward.svelte'
import OutwardDialog from './OutwardDialog.svelte'
import { outwardOf } from './outward.svelte.ts'
import PicturesAlong from './PicturesAlong.svelte'
import PrepareCard from './PrepareCard.svelte'
import { takenBack } from './pictures.svelte.ts'
import type { Queue } from './queue.svelte.ts'
import RenameForm from './RenameForm.svelte'
import ShownTools from './ShownTools.svelte'
import type { TalkServices } from './services.ts'
import { FLAB, type SetUp, titleOf, wordsFor } from './set-up.ts'
import type {
  Answer,
  Card,
  Carded,
  FilesIn,
  How,
  InCopy,
  NewTalk as New,
  Picture,
  ShownMode,
  TakenBack,
  Talked,
} from './source.ts'
import Tasks from './Tasks.svelte'
import type { TalkAbout } from './talk-about.ts'
import WaitingPictures from './WaitingPictures.svelte'
import WorkOnForm from './WorkOnForm.svelte'
import { Wish } from './wish.svelte.ts'
import {
  beganOtherwise,
  hasJustSaid,
  hasTurn,
  helpFor,
  reasonOf,
  refusesEffort,
  refusesModel,
  saysNothing,
  statusOf,
  unreadOf,
  works,
} from './words.ts'

interface Props {
  /** For the ids of elements. The field has this one itself. */
  id: string
  api: FlabApi
  services: TalkServices
  conversation: Ref | null
  /** What the panels beside it have selected, which the person can add to a message. */
  selected: readonly Ref[]
  /** Flab asks something below the tool, outside this part. */
  asksBelowTool?: boolean
  /** Its tool shows nothing without a conversation, because the list of them is beside it. */
  isAlone?: boolean
  /** It is on the page that makes a tool, which shows beside it what was made. */
  making?: Making | undefined
  /** Goes up each time that the person wants a new one, also where there is none yet. */
  newAsked?: number | undefined
  /** Shows another one, or the form for a new one. */
  onChoose(conversation: Ref | null, isBegun?: boolean): void
  /** Shows what it changed, beside it. Missing where there is no room for that. */
  onChange?: (() => void) | undefined
  /** Goes on in a second conversation beside this one. Says what went wrong. */
  onAside?: (() => Promise<string | undefined>) | undefined
  /**
   * This message is on its way, and the tool above shows it. `isThere`: Flab has it. `null`: it came back.
   * Gives back whether the tool shows it, which only one of Flab surely does.
   */
  onSending(message: Sending | null, isThere?: boolean): boolean
  /** Goes to this entry of the conversation. */
  onGo?: ((at: number) => void) | undefined
  /** What the bar of the panel says of it, and offers. */
  about?: TalkAbout | undefined
  /** The person goes from one that waits for them to the next. */
  queue?: Queue | undefined
}

let {
  id,
  api,
  services,
  conversation,
  selected,
  asksBelowTool = false,
  isAlone = false,
  making,
  newAsked = 0,
  onChoose,
  onChange,
  onAside,
  onSending,
  onGo,
  about = $bindable(),
  queue,
}: Props = $props()
const { talks, drafts } = untrack(() => services)

let root = $state<HTMLElement>()
let above = $state<HTMLElement>()
let top = $state<HTMLElement>()
let below = $state<HTMLElement>()
let content = $state<HTMLElement>()
let field = $state<HTMLTextAreaElement>()

// What is known about the conversation

let now = $state.raw<Watched<Conversation>>()
/** The same conversation named again is nothing to read anew, and what is open over it stays. */
const which = $derived(conversation?.id)
$effect(() => {
  const ref = which && untrack(() => conversation)
  if (!ref) return
  const mine = untrack(() => watched(api, (reader) => reader.read(ref) as Promise<Conversation>))
  now = mine
  return () => mine.close()
})
const isMissing = $derived(now?.problem instanceof Refusal && now.problem.status === 404)
/** What was read last stays while Flab doesn’t answer, and not once it says that there is none. */
const read = $derived.by(() => {
  const value = isMissing ? undefined : now?.value
  return conversation && value?.ref.id === conversation.id ? value : undefined
})
/**
 * How Flab answered for a message that was sent from here. It has the message, and what is read can
 * still be from before it for a while.
 */
let written = $state.raw<Conversation>()
const isRead = (after: Conversation) =>
  read !== undefined && Date.parse(read.changed ?? '') >= Date.parse(after.changed ?? '')
const talk = $derived(
  written && written.ref.id === conversation?.id && !isMissing && !isRead(written) ? written : read,
)
// Then what is read counts again, also when it is read anew later.
$effect(() => {
  if (written && written.ref.id === conversation?.id && isRead(written)) written = undefined
})
$effect(() => {
  const id = which
  untrack(() => {
    if (written && written.ref.id !== id) written = undefined
  })
})
const isGone = $derived(conversation !== null && !talk && isMissing)
const open = $derived(talk?.open ?? [])
// The page always gets the text. Only a tool that isn’t Flab’s own doesn’t.
const waiting = $derived((talk?.waiting ?? []).map(({ text = '', ...one }) => ({ ...one, text })))
const allowed = $derived(talk?.allowed ?? [])
const isWorking = $derived(talk !== undefined && works(talk))
const isRunning = $derived(talk !== undefined && hasTurn(talk))
/** Only an engine that starts keeps a message then, which mostly takes no time. */
const isStarting = $derived(waiting.length > 0 && !talk?.held && !isRunning)
/** They go into the turn that works, which mostly takes no time either. */
const goesIn = $derived(isRunning ? waiting.filter(({ add, why }) => add && !why) : [])
let startsLong = $state(false)
$effect(() => {
  void conversation?.id
  if (!isStarting && goesIn.length === 0) return
  const timer = setTimeout(() => (startsLong = true), 1_000)
  return () => {
    clearTimeout(timer)
    startsLong = false
  }
})
/** What stands above the field as a message that waits. */
const shownWaiting = $derived(
  startsLong ? waiting : isStarting ? [] : waiting.filter((one) => !goesIn.includes(one)),
)
const live = $derived(services.connection === 'live')
const folder = $derived(talk?.place?.type === 'folder' ? talk.place.path : undefined)

const me = Symbol('strip')
$effect(() => {
  services.open.set(me, conversation)
})
onDestroy(() => services.open.delete(me))

// A new one

const wish = untrack(() => making?.wish ?? new Wish(talks))
const products = $derived(services.products)
const product = $derived.by(() => {
  const name = wish.chosen ?? services.product ?? (products.length === 1 ? products[0]?.name : '')
  return products.some((one) => one.name === name) ? (name ?? '') : ''
})
/** It is to work in your Flab repository, without a product. */
const inFlab = $derived(wish.chosen === FLAB)
/** What Flab found there, and nothing of the product before. */
const foundHere = $derived(wish.at(inFlab ? FLAB : product))
$effect(() => {
  if (conversation || !live) return
  const name = inFlab ? FLAB : product
  // A Flab repository that was just set up comes with other products.
  if (inFlab) void [services.products, services.productsRead]
  // Another new one looks anew, as after any other conversation.
  void fresher
  untrack(() => void wish.look(name))
})

/** What isn't committed changes while the person writes in their editor. */
function lookAgain() {
  if (document.visibilityState !== 'visible') return
  if (conversation) cameBack += 1
  else if (product || inFlab) void wish.look(inFlab ? FLAB : product)
}

// The engine and the model, which are chosen in the field

const models = untrack(() => api.ready && new ModelsOf(api.ready))
// Flab hears a list whenever a session opens, so it can know more with each turn.
const hearsAnew = $derived(`${which} ${live} ${talk?.model} ${talk?.turn}`)
$effect(() => {
  void hearsAnew
  untrack(() => void models?.read())
})
const engine = $derived(conversation ? (talk?.engine ?? '') : wish.engine)
const noModels: KnownModels = { list: undefined, asking: false, problem: undefined }
const known = $derived(models?.of(engine) ?? noModels)
/** Another model is on its way to Flab. Nothing is sent meanwhile, or it could go to the old one. */
let choosing = $state(false)
let chooser = $state<EngineModel>()
const refused = $derived(
  waiting.length > 0 && (refusesModel(talk?.held) || refusesEffort(talk?.held)),
)
/** The field said something else about the mode in which the engine began. */
const surprises = $derived(waiting.length > 0 && beganOtherwise(talk?.held))
/** What the field says while the engine hasn’t said a mode of this conversation. */
const shownMode = $derived.by((): ShownMode | undefined => {
  if (!conversation) return shownOf(wish.ownMode(product))
  if (!talk?.shown_mode || talk.mode) return
  return talk.turn || hasJustSaid(talk.held) ? { type: 'none' } : talk.shown_mode
})

/** From which message on another model or effort counts, while the engine still has the one before. */
const fromNext = $derived.by(() => {
  const { model, chosen_model: chosen = model, effort, chosen_effort: level, held, closing } =
    talk ?? {}
  if (!chosen || !model || held || closing) return ''
  const isOther = level && (chosen !== model || effort) && level !== effort
  if (chosen === model && !isOther) return ''
  const says = (model: string, effort = '') =>
    visibly(nameOfModel(known, model)) +
    (isOther && effort ? `, ${nameOfLevel(known, model, effort)}` : '')
  const [next, now] = [says(chosen, level), says(model, effort)]
  const from = waiting.length > 0 ? 'the message that waits' : 'your next message'
  return `From ${from} on: ${next}.${isWorking ? ` This turn goes on with ${now}.` : ''}`
})
/** A message that couldn’t go. Another mode, model or effort would try it again at once. */
const isHeld = $derived(Boolean(talk?.held && !talk.lost && waiting.length > 0))
/**
 * The mode that was chosen while it waits, and the model and effort that were chosen after it. It is the message’s
 * too, which goes at once when Flab hears it. So that is only with a press: on the button that names the
 * mode, or on “Send”.
 */
let picked = $state<{
  id: string
  mode: string
  model?: string | undefined
  effort?: string | undefined
}>()
const pickedMode = $derived(isHeld && picked?.id === conversation?.id ? picked?.mode : undefined)
const pickedModel = $derived(pickedMode && picked?.model)
/** The model that counts for the next message. Empty for the one that the engine has. */
const nextModel = $derived(pickedModel ?? talk?.chosen_model)
/** The same for its effort. A level is one of a model, so another model begins with its own. */
const nextEffort = $derived(
  pickedMode && (picked?.model || picked?.effort) ? picked.effort : talk?.chosen_effort,
)
/** What is known of the models and the engines is read anew, when somebody is about to choose. */
function learnAnew() {
  void models?.read()
  wish.learn(!conversation)
  for (const name of conversation ? [engine] : wish.engines)
    if (!wish.about[name]?.missing) wish.check(name)
}
/** Another model has another size, which nobody knows before it answers. */
const context = $derived(!nextModel || nextModel === talk?.model ? talk?.usage.context : undefined)
const isOld = $derived(talk !== undefined && isOldIn(talk))
/** The same, as Flab hears it. */
const pickedBoth = $derived(
  pickedMode && {
    mode: pickedMode,
    ...(pickedModel && { model: pickedModel }),
    ...(picked?.effort && { effort: picked.effort }),
  },
)
$effect(() => {
  if (!isHeld) picked = undefined
})
/** It changes when somebody chooses something else, and when Flab has what was picked. */
const choiceSign = $derived(
  JSON.stringify([talk?.chosen_model, talk?.chosen_effort, talk?.chosen_mode, pickedBoth]),
)
/** The engine doesn’t take the model or the effort that would go with it. */
const needsModel = $derived(refused && !pickedModel && !(pickedMode && picked?.effort))
/** The engine takes a message into the turn that works. */
const canAdd = $derived(isWorking && canAddTo(talk?.harness))
/** Something was chosen that the engine only gets with its next turn. */
const choosesAnew = $derived(
  Boolean(
    pickedBoth ||
      talk?.chosen_mode ||
      (talk?.chosen_model && talk.chosen_model !== talk.model) ||
      (talk?.chosen_effort && talk.chosen_effort !== talk.effort),
  ),
)
/** The one in which the button sends what waits: the chosen one, or the one in which it began. */
const sendMode = $derived(
  pickedMode
    ? (talk?.opened?.modes?.find(({ mode }) => mode === pickedMode) ?? { mode: pickedMode })
    : surprises
      ? talk?.mode
      : undefined,
)

function chooseMode(mode: string) {
  if (!conversation) wish.mode = mode
  else if (isHeld) picked = { id: conversation.id, mode, model: pickedModel, effort: pickedMode && picked?.effort }
  else void change({ mode })
}

async function sendInMode(event: MouseEvent) {
  if (choosing || !sendMode || !asks.allows(event)) return
  const button = event.currentTarget
  if (!(await change(pickedBoth || { mode: sendMode.mode }))) return
  // The button is gone, and a second “Enter” isn’t meant for what stands in the field.
  sendsLater()
  const at = document.activeElement
  if (at === button || at === document.body) focusField()
}

async function chooseModel(model: string) {
  // It goes on with the same effort, if it has a level of that name.
  if (!conversation) {
    const { list } = known
    wish.effort = effortFor(known, model || list?.usual || (list?.own ?? ''), wish.effort) ?? ''
    wish.model = model
    return
  }
  const effort = effortFor(known, model, nextEffort)
  if (pickedMode) picked = { id: conversation.id, mode: pickedMode, model, effort }
  else await change({ model, ...(effort && { effort }) })
}

async function chooseEffort(effort: string) {
  if (!conversation) wish.effort = effort
  else if (pickedMode) picked = { id: conversation.id, mode: pickedMode, model: pickedModel, effort }
  else await change({ effort })
}

/** Whether Flab has it. */
async function change(wanted: { model?: string; effort?: string; mode?: string }) {
  if (!conversation) return false
  const { id } = conversation
  choosing = true
  report(id)
  const result = await talks.change(id, wanted)
  choosing = false
  if (result.result === 'done') {
    if (wanted.mode) picked = undefined
    if (conversation?.id === id) written = result.conversation
    return true
  }
  report(
    id,
    result.reason
      ? visibly(result.reason)
      : 'Flab didn’t answer, so nobody knows whether it has what you chose. The field says what counts.',
  )
  return false
}

// The choices of a new one. A message is never sent with one that the person couldn't see.

/** Why they can't be shown. */
const unshown = $derived(
  (making ? undefined : services.productsProblem) ?? wish.unlearned ?? models?.unheard,
)
/** Which engine it is, and the usual model of each. */
const hasEngine = $derived(wish.learned && (models === undefined || models.heard))
/** Flab hasn’t said yet which engine, model and mode it is. */
const loading = $derived(
  conversation ? !talk || !(wish.learned || wish.unlearned) : !hasEngine,
)
const isShown = $derived(
  hasEngine && (making !== undefined || (services.productsRead && !services.notesLoading)),
)
/** The engine and the model are in the field, so a message can go to them. */
const isKnown = $derived(conversation ? talk !== undefined && !choosing : isShown)
// When Flab is back, it is asked again, and in a conversation until it is known.
$effect(() => {
  if (live && (!conversation || !wish.learned)) untrack(() => wish.learn(!conversation))
})

// “Look at this repository with me”

/** It was pressed, and waits for a product, or for what Flab finds in its folder. */
let looking = $state(false)
/** Why Flab didn’t put its words into the field. */
let lookSaid = $state('')
/** Another place, such as a command, can ask for it too. It names the product that it means. */
const hearsLook = (element: HTMLElement) => {
  const hear = (event: Event) => {
    const name = (event as CustomEvent<string | undefined>).detail
    // Where the person's words would go only changes with what the field says.
    if (name && name !== product && hasTheirWords()) return leaveTheirWords()
    if (name) wish.chosen = name
    look()
  }
  element.addEventListener('flab:look', hear)
  return () => element.removeEventListener('flab:look', hear)
}

function look() {
  lookSaid = ''
  if (services.productsRead && products.length === 0) return services.addProduct()
  looking = true
}

// Pressed before the products were read, and there is none.
$effect(() => {
  if (!looking || conversation || !services.productsRead || products.length > 0) return
  untrack(() => {
    looking = false
    services.addProduct()
  })
})

// “Ask an agent” to set something up in your Flab repository

/** It was pressed, and waits for what Flab finds in that folder. */
let settingUp = $state<{ what: SetUp; product: string | undefined }>()
/** Another page, such as the factories, asks for it. */
const hearsSetUp = (element: HTMLElement) => {
  const hear = (event: Event) => {
    const { what, product } = (event as CustomEvent<NonNullable<typeof settingUp>>).detail
    lookSaid = ''
    looking = false
    if (hasTheirWords()) return leaveTheirWords()
    wish.chosen = FLAB
    services.dropWorkOn()
    settingUp = { what, product }
    // Also if it was chosen before and something changed since.
    void wish.look(FLAB)
  }
  element.addEventListener('flab:set-up', hear)
  return () => element.removeEventListener('flab:set-up', hear)
}

$effect(() => {
  if (!settingUp || conversation) return
  // Without the folder, the form says why, and leads to Setup.
  const found = wish.where
  if (wish.problem) settingUp = undefined
  if (!found || !wish.looksAtFlab) return
  const { what, product } = settingUp as NonNullable<typeof settingUp>
  untrack(() => {
    settingUp = undefined
    suggest(wordsFor(what, product))
  })
})

/** The words in the field, if they are one of Flab's own that nobody changed. Those give way. */
function ownWords() {
  const draft = drafts.of(newOne)
  if (draft?.from !== 'Flab') return
  return titleOf(draft.text) || draft.text === lookPrompt.trim() ? draft.text : undefined
}

const hasTheirWords = () => !!drafts.of(newOne)?.text && ownWords() === undefined

function leaveTheirWords() {
  lookSaid =
    'There are words in the field already, so Flab left them, and where they go. Send or empty them, and press it again.'
  opened = true
  focusField()
}

/** Puts Flab’s words into the field, if it has none of the person’s. Nothing is sent. */
function suggest(words: string) {
  if (!drafts.suggest(newOne, words, 'Flab', ownWords() ?? words)) {
    leaveTheirWords()
    return false
  }
  opened = true
  sendsLater()
  focusField()
  return true
}

/** A command, or the menu on the bar of the panel, asks for one of the forms over this one. */
const hearsMenu = (element: HTMLElement) => {
  const hears: Record<string, (event: Event) => void> = {
    'flab:work-on': () => {
      choosesWorkFor = which
    },
    'flab:about': () => {
      showsAbout = true
    },
    'flab:rename': () => {
      renames = which
    },
    'flab:aside': () => void askAside(),
    'flab:next': () => {
      madeNow = ''
      nextFor = which
    },
    'flab:commit': () => {
      madeNow = ''
      commitsFor = which
    },
    'flab:find': (event) => {
      const { detail: how } = event as CustomEvent<How | undefined>
      finding = how && which ? { ask: { id: which, how } } : {}
    },
  }
  for (const [name, hear] of Object.entries(hears)) element.addEventListener(name, hear)
  return () => {
    for (const [name, hear] of Object.entries(hears)) element.removeEventListener(name, hear)
  }
}

const canAside = $derived(
  Boolean(onAside && talk && !talk.closing && ((talk.turn ?? 0) > 0 || talk.aside_of)) &&
    canGoAside(talk?.harness),
)
/** Making the second one reads the folder, which takes a moment in a large one. */
let asksAside = $state(false)
async function askAside() {
  const id = which
  if (!id || !onAside || asksAside) return
  report(id)
  asksAside = true
  const failed = await onAside()
  asksAside = false
  if (failed) report(id, failed)
}

/** Puts Flab’s words into the field, to work in a private copy. Nothing is sent. */
function prepare() {
  const words = lookPrompt.trim()
  if (wish.problem) {
    lookSaid = `Flab can’t look at the folder of this product: ${visibly(wish.problem)}`
  } else if (foundHere?.no_copy !== undefined) {
    lookSaid = `This works in a private copy, and one isn’t possible here: ${visibly(foundHere.no_copy)}`
  } else if (suggest(words)) {
    wish.choose(product, 'copy')
  }
}

// The notes of the product come with the first message.
$effect(() => {
  if (conversation || !live || making) return
  const name = product
  const work = services.workOn?.ref.id
  // Another new one gets them again.
  void fresher
  untrack(() => services.keepNotes(name, work))
})

// A conversation on a work item begins with its product.
$effect(() => {
  const name = services.workOn?.product
  if (!conversation && !making && name) untrack(() => (wish.chosen = name))
})

$effect(() => {
  if (!looking || conversation || !product || (!foundHere && !wish.problem)) return
  untrack(() => {
    looking = false
    prepare()
  })
})
$effect(() => {
  void which
  looking = false
  settingUp = undefined
  lookSaid = ''
})

// Before the first conversation there is no list above the form, so it gets the room.

let isFirst = $state(false)
$effect(() => {
  if (conversation || making) return
  const list = untrack(() =>
    watched(api, (reader) => reader.list('flab/conversation', null) as Promise<unknown[]>),
  )
  $effect(() => {
    isFirst = list.value?.length === 0
  })
  return () => list.close()
})

// The text

/** Where the words of a conversation are that doesn't exist yet. */
const fresh = $derived(making?.draft ?? newOne)
/** Goes up when another new one takes the place of one whose first message is still on its way. */
let fresher = $state(0)
const draftId = $derived(conversation?.id ?? fresh)
const draft = $derived(drafts.of(draftId))
const text = $derived(draft?.text ?? '')
interface Outgoing {
  id: string
  text: string
  along: Card[]
  /** The ids of its pictures. */
  shown: string[]
  key: string
  /** For the first message of a new one: what was chosen for it. */
  begins?: { sign: string; files: string }
  /** The work item that a new one is for. */
  work?: TalkServices['workOn']
  send(): Promise<Talked>
  /** What becomes of it, as soon as it is on its way. */
  sent?: Promise<Talked>
}
/** What was sent and not answered yet. */
let outgoing = $state.raw<Outgoing>()
let phase = $state<'writing' | 'sending' | 'unknown'>('writing')
/** The tool above shows it, so nothing here has to say that it is on its way. */
let isPale = $state(false)
/** Nothing is said above the field yet, not even what is on its way. */
const isNew = $derived(!conversation && !(phase === 'sending' && outgoing?.id === draftId))
/** What to begin with, before the first conversation. */
const offers = $derived(isNew && isFirst && text === '' && !services.workOn)
const cards = $derived(draft?.along ?? [])
/** A message can be only pictures, or comments on something. A card alone asks for nothing. */
const hasWords = $derived(
  text.trim() !== '' || cards.some(({ comment }) => comment?.trim()),
)
/** Why no picture can go to this engine, if it says so. */
const noPictures = $derived(noPicturesWith(talk?.harness ?? wish.about[engine]?.harness))
const pictures = createFieldPictures({
  pictures: untrack(() => services.pictures),
  draft: () => draftId,
  sign: () => JSON.stringify([text, sendSign, instead, choosing]),
  denied: () => noPictures,
  isFree: () => outgoing === undefined,
  files: (files, why) => void addFiles(files, why),
  tell: (words) => (goesNow = words),
  report: (words, id = draftId) => report(id, words),
  isBusy: () => isBusy,
  send: () => go(),
})
/** An empty field sends nothing. */
const canSend = $derived(hasWords || pictures.list.length > 0)
/** The name after a `/` that the engine didn't list. A path has more than one `/`. */
const unknown = $derived.by(() => {
  const name = /^\/([^\s/]+)(\s|$)/.exec(text)?.[1]
  const known = talk?.commands
  return name !== undefined && known !== undefined && !known.includes(name) ? name : undefined
})
/** The key of a message that may have arrived, and that nobody sends again by itself, by draft. */
let unsure = $state.raw<Record<string, string | undefined>>({})
/**
 * A message is on its way to this conversation, so what the line said before may be over. Not while
 * Flab doesn’t answer: nobody knows then how long this takes.
 */
const isSending = $derived(
  phase === 'sending' && live && conversation !== null && outgoing?.id === conversation.id,
)
/** What went wrong, by conversation. It is only said where it happened. */
let problems = $state.raw<Record<string, { text: string; opens?: string | undefined } | undefined>>({})
const problem = $derived(problems[draftId])
/** With `opens`, the person can go to that conversation from there. */
function report(id: string, text?: string, opens?: string) {
  problems = { ...problems, [id]: text ? { text, opens } : undefined }
}
let showsAbout = $state(false)
/** All conversations, over everything, and what is asked about first. */
let finding = $state.raw<{ ask?: { id: string; how: How } }>()
// What this browser kept of one that is deleted goes with it.
$effect(() => {
  const id = isGone ? conversation?.id : undefined
  if (id) untrack(() => drafts.forget(id))
})
/** The conversation that “Next step” is open for. */
let nextFor = $state<string>()
let madeNow = $state('')
/** The conversation whose change the person commits or pushes. */
let commitsFor = $state<string>()
/** The conversation that the form for its work item is open for. */
let choosesWorkFor = $state<string>()
/** The same for the form for its title. */
let renames = $state<string>()
// In another conversation, the form doesn't come back by itself. What was written in it is kept.
$effect(() => {
  if (nextFor !== which) nextFor = undefined
  if (choosesWorkFor !== which) choosesWorkFor = undefined
  if (renames !== which) renames = undefined
})

// What is asked, and what can be kept

/** The questions that were answered here, and what went wrong with some, by `keyOf`. */
let answered = $state.raw<ReadonlySet<string>>(new Set())
let notes = $state.raw<Record<string, string>>({})
const keyOf = (request: string) => `${conversation?.id} ${request}`

/** One question at a time. The next one only takes its place when it is answered, or on a press. */
let wanted = $state<string>()
const asking = $derived(
  open.find(({ id }) => id === wanted && !answered.has(keyOf(id))) ??
    // The one that the words in the field are for, also after a visit to another conversation.
    open.find(({ id }) => id === draft?.instead && !answered.has(keyOf(id))) ??
    open.find(({ id }) => !answered.has(keyOf(id))) ??
    open[0],
)
$effect(() => {
  // So that one that comes later never takes its place.
  const id = asking?.id
  untrack(() => {
    wanted = id
  })
})
const at = $derived(asking ? open.indexOf(asking) : 0)
function turn(event: MouseEvent, by: number) {
  if (guard.refuses(event)) return
  wanted = open[(at + by + open.length) % open.length]?.id
}

/** The engine, as a person calls it. */
const engineName = $derived(visibly(wish.about[engine]?.title ?? engine))

// What the private copy holds that no branch has

/** A copy that there is something to count in, or could be. */
const copied = $derived(
  talk?.place?.type === 'copy' && !talk.copy_removed && !talk.closing ? talk.ref.id : undefined,
)
const commits = $derived(copied ? outwardOf(talks, copied) : undefined)
/** It changes when the copy may hold something else than it did. Not while the engine works. */
const countSign = $derived(
  copied && !isWorking
    ? JSON.stringify([copied, talk?.turn, talk?.changed, talk?.runs_on?.commands, commits?.commits])
    : undefined,
)
/** The last count of each conversation, and what was known of it then. */
let counts = $state.raw<Record<string, { sign: string; turn: number; found: InCopy } | undefined>>({})
/** Grows when the person comes back, who may have changed a file in the copy meanwhile. */
let cameBack = $state(0)
/** How high the field is with what is below it, which all stays in sight in a new conversation. */
let belowHeight = $state(0)
/** The offer is no part of that: it goes with the first letter, and the field stays where it is. */
let offerHeight = $state(0)
/** It reads every file of the copy, so this page asks once at a time for each conversation. */
const counting = new Set<string>()
async function count() {
  const id = copied
  if (!id || counting.has(id)) return
  counting.add(id)
  try {
    // Until nothing happened while it counted. In another conversation, this one is left alone.
    while (copied === id && countSign && services.connection === 'live') {
      const sign = countSign
      const turn = talk?.turn ?? 0
      const asked = cameBack
      let found: InCopy
      try {
        found = await talks.copy(id)
      } catch (error) {
        // If Flab doesn’t answer at all, the line about that says so, and it counts when it’s back.
        if (!(error instanceof Refusal)) return
        found = { files: 0, added: 0, removed: 0, problem: error.message }
      }
      if (sign !== countSign) continue
      // A turn began that this page hasn’t heard of yet.
      if (found.works) return
      counts = { ...counts, [id]: { sign, turn, found } }
      if (asked === cameBack) return
    }
  } finally {
    counting.delete(id)
  }
}
$effect(() => {
  void [countSign, cameBack, live]
  untrack(() => void count())
})
/**
 * What the line says of it. Only a count of the copy as it is now comes with a button: until then,
 * and while the engine works, it says what was there before.
 */
const inCopy = $derived.by(() => {
  const counted = copied ? counts[copied] : undefined
  if (!counted || open.length > 0) return
  const isNow = counted.sign === countSign
  const { files, problem } = counted.found
  // Why nothing can be kept may be over, and unlike the numbers it wouldn’t say that it is old.
  const blocked = isNow ? counted.found.blocked : undefined
  if (files === 0 && !problem && !blocked) return
  // More than one turn began since, such as for a message that was waiting.
  const isOld = counted.turn < (talk?.turn ?? 0) - 1
  return { ...counted.found, blocked, isNow, isOld }
})
/**
 * Where the counted files are. Nothing while a newer count is on its way, because a commit
 * may just have changed that.
 */
const whereItIs = $derived.by(() => {
  if (!inCopy) return ''
  if (isWorking) return inCopy.isOld ? ' as of an earlier turn' : ' before this turn'
  if (!inCopy.isNow) return ''
  if (inCopy.unsure) return ', and Flab can’t tell whether a branch has it'
  // The button for it is above the conversation. That none has it goes without saying.
  return inCopy.partly ? ', changed since the branch was made' : ''
})

// Pressing something never does something else than what it said. See `steady.svelte.ts`.

const placeOf = (element: HTMLElement | undefined) => {
  const { left, top, right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
}
const bottomOf = (element: HTMLElement | undefined) => {
  const { right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return `${Math.round(right)} ${Math.round(bottom)}`
}
const guard = createGuard(
  () => root,
  () => top,
)
const asks = guard.steady(() => placeOf(above))
const sends = guard.steady(() => bottomOf(root), true)
const stops = guard.steady(() => bottomOf(root))
const goesOn = guard.steady(() => bottomOf(root))
let goes = $state<HTMLElement>()
let box = $state<HTMLElement>()
const adds = guard.steady(() => bottomOf(box))
// Its own, because a tool can change what “Add” says as often as it likes. Where the person has
// scrolled to inside it doesn't count.
const removes = guard.steady(() => bottomOf(goes))
const askSign = $derived(
  JSON.stringify([
    conversation?.id,
    open.map(({ id }) => id),
    asking?.id,
    shownWaiting.map(({ id }) => id),
    // “Stop and send” ends this turn, and no other.
    waiting.length > 0 && [isWorking, isRunning, talk?.turn],
    allowed.map(({ answer }) => answer),
    sendMode && [talk?.held, sendMode, pickedModel, waiting.length],
    inCopy,
    talk?.tools?.map(({ name, revision }) => [name, revision]),
    showsAbout,
  ]),
)
const sendSign = $derived(
  JSON.stringify([
    conversation?.id,
    conversation
      ? [nextModel, nextEffort, pickedMode ?? talk?.chosen_mode]
      : // A press was for the mode that the field said then, also if nobody chose one.
        [wish.sign(product), wish.files(product), wish.mode || shownMode],
    conversation ? '' : services.workOn?.ref.id,
    conversation ? '' : isShown,
    cards.map(({ title, text, comment }) => [title, text, comment]),
  ]),
)
const isFromTool = $derived(draft?.from !== undefined)
const enter = createEnter({
  draft: () => `${draftId} ${fresher}`,
  // Only what it sends, and not where the button is.
  does: () =>
    JSON.stringify(
      conversation
        ? [pickedMode, sendSign]
        : // What the page only got to know after it opened is no change, such as the engine's own mode.
          [seenNow, addsSomething, [...wish.taken], services.workOn?.ref.id, cards.map(({ text }) => text)],
    ),
  question: () => instead,
  isKnown: () => isKnown,
  refuses: guard.refuses,
})
/** The words in the field aren't what the person wrote there last, or `Enter` was for something else. */
function sendsLater() {
  enter.given()
  sends.touch()
}
const stopSign = $derived(
  // It is in the place of “Send” as soon as nothing is typed.
  JSON.stringify([conversation?.id, isWorking, isRunning, talk?.turn, waiting.length > 0, canSend]),
)
$effect(() => {
  void askSign
  asks.touch()
})
$effect(() => {
  void sendSign
  sends.touch()
})
$effect(() => {
  if (drafts.taken[draftId]) sendsLater()
})
$effect(() => {
  // When the person changes the text, it is theirs, and nothing has to wait.
  if (isFromTool) sendsLater()
})
$effect(() => {
  // What one writes after it counts, and not what was there before.
  if (guard.fromTool) enter.given()
})
$effect(() => {
  void stopSign
  stops.touch()
})
// The strip is below the tool in its panel. Until the tool’s frame is there, it is further up, and
// these buttons can be ready by then.
$effect(() => {
  const panel = root?.parentElement
  if (!panel) return
  const sizes = new ResizeObserver(() => {
    for (const steady of [asks, sends, stops, adds, removes]) steady.look()
  })
  // It says so once for each that it begins to watch, so also for what came or went.
  function watch() {
    sizes.disconnect()
    for (const part of [panel as Element, ...(panel as Element).children]) sizes.observe(part)
  }
  const parts = new MutationObserver(watch)
  parts.observe(panel, { childList: true })
  watch()
  return () => {
    parts.disconnect()
    sizes.disconnect()
  }
})
$effect(() => {
  if (!above || !content || !top) return
  const resized = new ResizeObserver(() => asks.touch())
  resized.observe(above)
  resized.observe(content)
  // The strip hangs from its bottom, so what grows below them moves them, and so can the line on top.
  for (const part of [top, below]) if (part) resized.observe(part, { box: 'border-box' })
  return () => resized.disconnect()
})
$effect(() => {
  if (!below || !goes) return
  // What appears around it moves “Add what is selected”, so it shows that it waits.
  const resized = new ResizeObserver(() => {
    adds.touch()
    removes.look()
  })
  for (const part of [goes, below]) resized.observe(part, { box: 'border-box' })
  return () => resized.disconnect()
})

// What goes along

/** How often something is being fetched for the field. Nothing is sent meanwhile, or it would go without it. */
let underWay = $state(0)
const adding = $derived(underWay > 0)
/** For a screen reader, because a card appears and goes without the keyboard moving. */
let goesNow = $state('')
const selectedSign = $derived(JSON.stringify(selected))
/** What a press would add, in the words of Flab: the titles of the cards that it would make. */
let named = $state.raw<{ sign: string; titles: string[]; without: string[]; failed: boolean }>()
const naming = $derived(named?.sign === selectedSign ? named : undefined)
/** To ask again, after Flab didn’t say. */
let asked = $state(0)
$effect(() => {
  void selectedSign
  void asked
  untrack(name)
})
/** One request at a time, however often the selection changes, and then only for the latest. */
let isNaming = false
async function name() {
  if (isNaming) return
  isNaming = true
  try {
    while (selected.length > 0 && selected.length <= mostCards) {
      const sign = selectedSign
      const result = await talks.along([...selected])
      if (sign !== selectedSign) continue
      named =
        result.result === 'done'
          ? {
              sign,
              titles: result.cards.map(({ title }) => title),
              without: result.left_out.map(({ reason }) => reason),
              failed: false,
            }
          : { sign, titles: [], without: [result.reason ?? 'Flab didn’t answer'], failed: true }
      break
    }
  } finally {
    isNaming = false
  }
}
/** A tool can select something else at any time, so the button waits again then. */
const addSign = $derived(JSON.stringify([conversation?.id, selectedSign, naming]))
$effect(() => {
  void addSign
  adds.touch()
})
const removeSign = $derived(
  JSON.stringify([
    conversation?.id,
    cards.map(({ title, text, comment }) => [title, text, comment]),
    pictures.list.map(({ key }) => key),
  ]),
)
$effect(() => {
  void removeSign
  adds.touch()
  removes.touch()
})

/** Puts these cards into the field, and says which ones not, and why. */
async function attach(id: string, make: () => Promise<Carded>, before = '') {
  underWay += 1
  report(id, before || undefined)
  const result = await make().finally(() => {
    underWay -= 1
  })
  if (result.result !== 'done') {
    report(id, result.reason ? visibly(result.reason) : 'Flab didn’t answer. Try it again.')
    return
  }
  const left = drafts.attach(id, result.cards)
  const added = result.cards.filter((card) => !left.includes(card))
  goesNow = added.map(({ title }) => `Added: ${exactly(title)}.`).join(' ')
  const why = result.left_out.map(({ reason }) => visibly(reason))
  if (left.length > 0) why.push(`At most ${mostCards} cards go with a message`)
  const all = [before, why.length > 0 && `Not added: ${why.join('. ')}.`].filter(Boolean)
  if (all.length > 0) report(id, all.join(' '))
}

/** What is in them goes along as cards. Only the page knows them, so it reads them. */
const addFiles = (files: readonly File[], before: string) =>
  attach(
    draftId,
    async () => {
      // So that a folder full of them isn't read for nothing.
      const made = await Promise.all(files.slice(0, mostCards + 1).map(cardOfFile))
      return {
        result: 'done',
        cards: made.filter((one) => typeof one !== 'string'),
        left_out: made.flatMap((one) => (typeof one === 'string' ? [{ reason: one }] : [])),
      }
    },
    before,
  )

async function add(event: MouseEvent) {
  if (adding || selected.length === 0 || selected.length > mostCards) return
  if (!adds.allows(event)) return
  // Nothing is added that the button didn’t name.
  if (!naming || naming.failed) {
    asked += 1
    return
  }
  if (naming.titles.length === 0) return
  const id = draftId
  const hadKeyboard = event.currentTarget === document.activeElement
  await attach(id, () => talks.along([...selected]))
  await tick()
  // Unless the person went somewhere else meanwhile, such as into the field.
  if (hadKeyboard && document.activeElement === document.body)
    box?.querySelector<HTMLElement>('.add')?.focus({ preventScroll: true })
}

function remove(event: MouseEvent, at: number) {
  if (!removes.allows(event)) return false
  const title = cards[at]?.title ?? ''
  drafts.detach(draftId, at)
  goesNow = `Removed: ${exactly(title)}.`
  // With the last one, the keyboard would be nowhere.
  requestAnimationFrame(() => {
    if (cards.length === 0 && document.activeElement === document.body)
      box?.querySelector<HTMLElement>('.add')?.focus({ preventScroll: true })
  })
  return true
}

/** Puts them back into the field, and says which cards didn’t come with them. */
function restore(id: string, texts: string[], along: Card[], shown: Picture[]) {
  return notPutBack(drafts.putBack(id, texts, along, takenBack(id, shown)))
}

function notPutBack({ replaced, cards, comments, unseen }: ReturnType<typeof drafts.putBack>) {
  const list = (titles: string[]) => titles.map((title) => `“${exactly(title)}”`).join(', ')
  return [
    replaced.length && `Not put back, because a newer card is there: ${list(replaced)}.`,
    cards.length && `Not put back, at most ${mostCards} cards go with a message: ${list(cards)}.`,
    comments.length && `Not put back, at most ${mostComments} comments go with a message: ${list(comments)}.`,
    unseen.length &&
      `Not put back, at most ${mostPictures} pictures go with a message: ${list(unseen)}.`,
  ]
    .filter(Boolean)
    .join(' ')
}

// Sending

const reasonFor = (result: Exclude<Talked, { result: 'done' }>) =>
  result.result === 'refused'
    ? visibly(result.reason)
    : result.reason
      ? `${visibly(result.reason)} You can send it again. That can’t send it twice.`
      : 'Flab didn’t answer, so your message may have arrived or not. If you leave it as it is, this page asks again when Flab is back, and that can’t send it twice.'

/** How the latest press wanted it. It can go later, when its pictures are there. */
let letsWait = false

/**
 * What the person sent while the message before it was still on its way, or while Flab was still
 * looking at the folder. It goes by itself then, if it is still what the field holds, and for the same
 * conversation. `seen` is what was chosen below the field, which must not be something else by then, and
 * no more `cards` may go with it.
 */
let next = $state.raw<{
  id: string
  text: string
  waits: boolean
  seen?: string
  cards?: number
}>()
const goesNext = $derived(next !== undefined && next.id === draftId && next.text === text)
$effect(() => {
  if (!next || phase === 'sending') return
  // The one before didn't get there, or the words are for something else by now.
  if (phase === 'unknown' || (!goesNext && !outgoing)) {
    next = undefined
    return
  }
  if (!goesNext || isBusy) return
  const { waits, seen, cards: along } = next
  const place = seen !== undefined && !wish.problem ? wish.place(product) : undefined
  if (seen !== undefined && !place && isLooking) return
  untrack(() => {
    next = undefined
    if (instead || !canSend) return
    if (place && (seenNow !== seen || addsSomething))
      return report(fresh, 'Look at where it works, below the field, and send it again.')
    if (along !== undefined && along !== cards.length)
      return report(fresh, 'Look at what goes with it, above the field, and send it again.')
    letsWait = waits
    if (!pictures.keeps()) go()
  })
})

/** Nothing is wrong with where it works. Flab only doesn't know it yet. */
const isLooking = $derived(
  !inFlab &&
    wish.type(product) === 'copy' &&
    !wish.problem &&
    wish.gone === undefined &&
    !wish.place(product),
)
/** What the field and the line below it say before Flab has looked. */
const seenNow = $derived(
  JSON.stringify([product, wish.type(product), engine, wish.model, wish.effort, wish.mode]),
)
/** Something goes along or starts that nobody could see before. */
const addsSomething = $derived.by(() => {
  const where = wish.at(product)
  return Boolean(where && (where.included.length > 0 || where.starts?.length || where.prepare))
})

/** `Enter` didn't count for these words, and the line below the field says so. */
let missed = $state.raw<{ id: string; text: string }>()
const hasMissed = $derived(missed !== undefined && missed.id === draftId && missed.text === text)

/** With `Ctrl+Enter` or the line below the field, it waits until the turn is over. */
function send(event: Event, waits = false) {
  if (adding || isAnswering) return
  if (!enter.counts(event) && !sends.allows(event)) {
    if (event.type === 'keydown' && enter.isTooNew(event)) missed = { id: draftId, text }
    return
  }
  if (phase === 'sending') {
    if (canSend && !instead) next = { id: draftId, text, waits }
    return
  }
  // The one that nobody answered comes first.
  if (phase === 'unknown' && outgoing && isStill(outgoing) && !changedSince(outgoing))
    return void deliver()
  if (!canSend) return focusField()
  letsWait = waits
  // Right after “New conversation”, what goes along and the folder aren't there yet.
  if (!isKnown && !conversation) {
    next = { id: fresh, text, waits, seen: seenNow, cards: cards.length }
    return
  }
  // The line about the field says why.
  if (!isKnown || pictures.keeps()) return
  go()
}

/** What was pressed for goes now, or once its pictures are there. */
function go() {
  if (!draft || isBusy) return
  const { text, key, along = [] } = draft
  const shown = pictures.kept.map(({ id }) => id)
  const ids = shown.length > 0 ? shown : undefined
  if (instead && ownForm) {
    const kept = drafts.of(`${conversation?.id} ${instead}`)?.text
    return void answer(instead, { values: withOwn(ownForm, kept, text) }, text)
  }
  if (instead) return void answer(instead, { answer: 'no', message: text }, text)
  if (conversation) {
    const { id } = conversation
    const both = pickedBoth
    const sign = choiceSign
    const add = canAdd && !letsWait
    let isTold = !both
    // The field names them, and what waits goes before these words. Sent again after no answer, it
    // never puts them in the place of what was chosen since.
    const send = async () => {
      if (both && !isTold && choiceSign === sign) {
        const told = await talks.change(id, both)
        if (told.result !== 'done') return told
        isTold = true
      }
      return talks.write(id, text, key, along, ids, add || undefined)
    }
    outgoing = { id, text, along, shown, key, send }
    return void deliver()
  }
  const place = wish.place(product)
  if (!place && isLooking) {
    next = { id: fresh, text, waits: letsWait, seen: seenNow }
    return
  }
  if (!place) {
    report(
      fresh,
      wish.gone !== undefined && foundHere
        ? 'Choose where it works first. The repository that you chose isn’t there any more.'
        : foundHere?.no_copy !== undefined
        ? 'Choose where it works first. A private copy isn’t possible here.'
        : inFlab
          ? wish.problem
            ? 'Flab can’t use your Flab repository. Set it up, or choose something else below the field.'
            : 'Flab is still looking at your Flab repository. Send it again in a moment.'
          : wish.problem
            ? `Flab can’t look at the folder of this product. Choose ${wish.repositories(product).length > 1 ? 'another repository, ' : ''}an empty folder, or no product.`
          : 'Flab is still looking at the folder of this product. Send it again in a moment.',
    )
    return
  }
  const { engine, model, effort, mode } = wish
  const work = making ? undefined : services.workOn?.ref.id
  // The key stays the same wherever it goes. If this arrived before with other choices, Flab says so.
  const wanted: New = {
    text,
    key,
    place,
    ...(along.length > 0 && { along }),
    ...(ids && { pictures: ids }),
    ...(product && { product }),
    // Flab’s own words, as they were put in, would make a long name that says little.
    ...(product && text === lookPrompt.trim() && { title: `A look at ${product}` }),
    ...(inFlab && titleOf(text) && { title: titleOf(text) }),
    ...(engine && { engine }),
    ...(model && { model }),
    ...(effort && { effort }),
    ...(mode ? { mode } : { shown_mode: shownOf(wish.ownMode(product)) }),
    ...(work && { works_on: work }),
    ...(making && { makes: { ...(making.tool && { tool: making.tool }) } }),
    ...(making?.workspace && { workspace: { name: making.workspace } }),
  }
  const begins = { sign: wish.sign(product), files: wish.files(product) }
  const item = making ? undefined : services.workOn
  outgoing = { id: fresh, text, along, shown, key, begins, work: item, send: () => talks.begin(wanted) }
  void deliver()
}

/** The person still sees it here, as it was sent. A picture that Flab doesn’t have yet is one more. */
const isStill = ({ id, text, along, shown }: Outgoing) =>
  id === draftId &&
  drafts.of(id)?.text === text &&
  JSON.stringify(drafts.of(id)?.along ?? []) === JSON.stringify(along) &&
  pictures.kept.map(({ id }) => id).join() === shown.join() &&
  pictures.list.length === shown.length

/** What isn't as it was when a first message went out. The next one is for what the page shows now. */
function changedSince({ begins }: Outgoing) {
  if (!begins) return
  if (begins.sign !== wish.sign(product)) return 'What you chose below isn’t the same any more'
  if (begins.files !== wish.files(product)) return 'The files that it would get have changed since'
}

// What the person replaced is never sent after them, and nothing goes to another place by itself.
$effect(() => {
  if (phase !== 'unknown' || !outgoing || outgoing.id !== draftId) return
  // Flab can have put other cards with a first message, for what was chosen since.
  const isSame = outgoing.begins
    ? drafts.of(draftId)?.key === outgoing.key && pictures.list.length === outgoing.shown.length
    : isStill(outgoing)
  const changed = changedSince(outgoing)
  if (isSame && !changed) return
  unsure = { ...unsure, [draftId]: outgoing.key }
  outgoing = undefined
  phase = 'writing'
  if (isSame)
    report(
      draftId,
      `Flab didn’t answer, so your message may have arrived or not. ${changed}, so Flab doesn’t send it again by itself. Look below, and send it if that’s right. That can’t send it twice.`,
    )
})

/** How many pictures Flab doesn’t have yet. */
const missing = $derived(pictures.list.length - pictures.kept.length)

// With another key it is another message, which can begin a second one. It is said until that is sent.
// A picture that Flab doesn’t have yet gives it one as soon as it is there.
$effect(() => {
  const id = draftId
  const before = unsure[id]
  const now = draft?.key
  if (!before || phase !== 'writing' || (now === before && missing === 0)) return
  untrack(() => {
    report(
      id,
      now &&
        'Flab didn’t answer for your first message, so it may have arrived or not. Flab doesn’t send it again. Look above before you send this one.',
    )
  })
})

/**
 * This message had arrived, and with other choices than it was sent with now. Nothing began. Whoever
 * presses “Send” after reading that wants a new one, so the same words are another message then.
 */
async function hadArrived(mine: Outgoing, there: string) {
  const one = await talks.one(there)
  if (outgoing !== mine) return
  outgoing = undefined
  phase = 'writing'
  if (drafts.of(mine.id)?.key === mine.key) drafts.renew(mine.id)
  sendsLater()
  const engine = [one?.engine, one?.model].filter(Boolean).join(', ')
  const where = one?.place && placeIn(one).replace(/^I/, 'i')
  const says = one
    ? `, in ${quoted(one.title || untitled)}.${where ? ` That conversation works ${where}${engine && `, with ${visibly(engine)}`}.` : ''}`
    : ' in another conversation.'
  report(
    mine.id,
    `Your message had already arrived${says} Nothing new began. Send it again to begin a new one with what you chose below.`,
    there,
  )
  // The person sees what would go along now.
  lookAgain()
}

/** From the middle to its place below the conversation, so that the eye can follow it. */
function comeDown(from: number) {
  if (!box || !below || matchMedia('(prefers-reduced-motion: reduce)').matches) return
  const way = from - box.getBoundingClientRect().top
  if (Math.abs(way) < 2) return
  below.animate([{ translate: `0 ${way}px` }, { translate: '0 0' }], {
    duration: 150,
    easing: 'ease-out',
  })
}

async function deliver() {
  const mine = outgoing
  if (!mine) return
  phase = 'sending'
  unsure = { ...unsure, [mine.id]: undefined }
  report(mine.id)
  const stood = box?.getBoundingClientRect().top
  const shown: Sending = {
    conversation: mine.begins ? null : mine.id,
    at: new Date().toISOString(),
    text: mine.text,
    along: mine.along.map(({ title, comment }) => ({ title, ...(comment && { comment }) })),
    pictures: pictures.kept.map(({ id, mime, bytes, width, height, name, small }) => ({
      ...{ id, mime, bytes, width, height },
      ...(name && { name }),
      ...(small && { small }),
    })),
  }
  // It leaves the field and stands above it in the same step. See `docs/decisions/0057-the-field-is-flabs.md`.
  drafts.goes(mine.id)
  isPale = onSending(shown)
  if (mine.begins) void tick().then(() => stood !== undefined && comeDown(stood))
  mine.sent = mine.send()
  const result = await mine.sent
  if (outgoing !== mine) return
  // Whoever is somewhere else by now doesn’t find these words among others that they write there.
  if (mine.begins && !making && result.result !== 'done' && (conversation || writesElsewhere()))
    return leave(mine)
  if (result.result === 'done') {
    outgoing = undefined
    phase = 'writing'
    services.pictures.sent(mine.shown)
    drafts.arrived(mine.id)
    onSending({ ...shown, conversation: result.conversation.ref.id }, true)
    if (!mine.begins) {
      if (conversation?.id !== mine.id) return
      written = result.conversation
      queue?.goOn()
      return
    }
    const made = result.conversation.ref
    // Somebody writes another new one, such as in another workspace. What is there stays with it.
    const isElsewhere = !making && writesElsewhere()
    // What “Work on this” put there meanwhile is for a new one.
    if (!making) services.dropWorkOn()
    // In the same go as the switch below, so that the field keeps its words and the cursor.
    const left = isElsewhere ? undefined : drafts.carry(made.id, services.isNotes, mine.id)
    if (!isElsewhere) services.pictures.carry(made.id, mine.id)
    wish.done()
    // The next conversation begins with the default again, as after “My folder”.
    if (inFlab) wish.chosen = undefined
    if (!making) services.notesSent()
    // What was sent after it goes with it, unless the person went somewhere else meanwhile.
    if (next?.id === mine.id) next = conversation ? undefined : { ...next, id: made.id }
    // Unless the person went somewhere else meanwhile.
    const goes = !conversation
    const hadKeyboard = goes && root?.contains(document.activeElement)
    if (goes && queue) return queue.goOn()
    const wasAt = box?.getBoundingClientRect().top
    if (goes) onChoose(made, true)
    if (conversation?.id === made.id) {
      written = result.conversation
      // Words that changed under somebody's fingers aren't sent by the next `Enter`.
      if (!goes && left) sendsLater()
    }
    const said = left && notPutBack(left)
    if (said) report(made.id, said)
    await tick()
    if (hadKeyboard) focusField()
    if (goes && wasAt !== undefined) comeDown(wasAt)
    return
  }
  onSending(null)
  next = undefined
  const left = drafts.returns(mine.id)
  const unplaced = left && notPutBack(left)
  sendsLater()
  if (mine.begins && result.result === 'refused' && result.conversation)
    return hadArrived(mine, result.conversation)
  phase = result.result === 'unknown' ? 'unknown' : 'writing'
  const isAboutPictures =
    result.result === 'refused' && services.pictures.refused(mine.id, result.reason)
  report(
    mine.id,
    isAboutPictures
      ? 'Not sent: Flab doesn’t have every picture of it any more. Above the field it says which.'
      : [reasonFor(result), unplaced].filter(Boolean).join(' '),
  )
  if (phase === 'unknown') return
  outgoing = undefined
  // Such as a file that isn't there any more. The person sees what there is now.
  if (mine.begins) lookAgain()
}

/** Another new one is what the person sees or writes, such as in another workspace. */
function writesElsewhere() {
  const at = document.activeElement?.closest('.strip.new')
  if (at) return at !== root
  const isSeen = (one: Element | undefined) => one?.checkVisibility() === true
  return !isSeen(root) && [...document.querySelectorAll('.strip.new')].some(isSeen)
}

/**
 * The person is somewhere else than where this first message began, and that counts. It goes on by
 * itself, the conversation that it makes is only in the list, and what they write stays where it is.
 */
function leave(mine: Outgoing) {
  const draft = drafts.leaves(mine.id)
  // They sent this one too, and for the same conversation.
  const isAfter = goesNext && !instead && pictures.list.length === pictures.kept.length
  const after = isAfter ? drafts.takes(mine.id) : undefined
  next = undefined
  outgoing = undefined
  phase = 'writing'
  onSending(null)
  if (draft && mine.sent) void services.left.goes(draft, mine.sent, after)
}
let newBefore = untrack(() => newAsked)
$effect(() => {
  if (newAsked === newBefore) return
  newBefore = newAsked
  untrack(() => {
    if (phase !== 'sending' || !outgoing?.begins || making) return
    const { work } = outgoing
    leave(outgoing)
    // The next one begins as usual. What was put there since is for it.
    if (services.workOn === work) services.dropWorkOn()
    wish.done()
    if (inFlab && !services.workOn) wish.chosen = undefined
    services.notesSent()
    fresher += 1
  })
})

/** Only what the person presses brings such words back, because they may write something else here. */
function takeUp(one: (typeof services.left.notSent)[number]) {
  const left = services.left.putBack(fresh, one)
  report(fresh, left && notPutBack(left))
  sendsLater()
  focusField()
}

// Only once each time that Flab is back: if it answers with an error, asking faster doesn't help.
let askedAgain = false
$effect(() => {
  if (!live) askedAgain = false
  else if (phase === 'unknown' && !askedAgain) {
    askedAgain = true
    // Only what the person still sees. Otherwise they decide, with Send.
    untrack(() => outgoing && isStill(outgoing) && !changedSince(outgoing) && void deliver())
  }
})

// What is written goes with its conversation, and so does what went wrong with a question of it.
let last = untrack(() => draftId)
$effect(() => {
  if (draftId === last) return
  last = draftId
  goesNow = ''
  showsAbout = false
  madeNow = ''
})

// On a small screen, a question gets the room

/**
 * The question that the words in the field answer, with a “No” to what an agent asks for. Only words
 * that began while it was asked: what somebody was writing before is a message, whatever is asked
 * meanwhile.
 */
let instead = $state<string>()

/** What “Enter” does with these words. A command and another choice are for the next turn. */
const addsIt = $derived(
  canAdd &&
    !instead &&
    !choosesAnew &&
    !text.trimStart().startsWith('/') &&
    !waiting.some(({ why }) => why),
)

/** Where there isn't room for a question and all of what writing needs. The same as in the styles. */
const small = '(width < 760px), (height < 560px)'
/** The person went to the field, so it is all there, also with a question open. */
let opened = $state(false)
/** On a small screen, the field is one line then, unless its words are the answer to the question. */
const isBrief = $derived(open.length > 0 && !opened && !(instead && text.trim()))
/** Flab asks with which data a preview opens. A line that the preview brings up isn't one of these. */
let previewAsks = $state(false)
/** Without the choice of engine and model, which would take room from a question. */
const isCompact = $derived((open.length > 0 || asksBelowTool || previewAsks) && !opened)
const questions = $derived(
  JSON.stringify([conversation?.id, open.map(({ id }) => id), asksBelowTool, previewAsks]),
)
$effect(() => {
  void questions
  // Not under the hands of somebody who is writing.
  untrack(() => {
    opened = document.activeElement === field && text.trim() !== ''
  })
})
// Buttons appear and move with it.
$effect(() => {
  void [isBrief, isCompact]
  sends.touch()
  stops.touch()
  adds.touch()
  removes.touch()
})

// What had the keyboard can make room for a question on a small screen. The question has it then.
$effect.pre(() => {
  void [isBrief, isCompact]
  const at = untrack(() => document.activeElement)
  if (!at || at === field || !root?.contains(at)) return
  void tick().then(() => {
    const now = document.activeElement
    const isGone = !at.isConnected || at.getClientRects().length === 0
    if (isGone && (now === at || now === document.body) && asking) focusQuestion(asking.id)
  })
})

/** While it works and nothing is typed, “Stop” is alone in the place of “Send”. */
const offersSend = $derived(!isWorking || canSend || phase === 'sending')
// The keyboard doesn’t get lost with “Send”. A finger doesn’t want the keys of the screen for it.
$effect.pre(() => {
  if (offersSend) return
  const at = untrack(() => document.activeElement)
  if (!at?.matches('.send') || !root?.contains(at)) return
  void tick().then(() => {
    if (document.activeElement !== document.body) return
    if (asking) focusQuestion(asking.id)
    else if (!matchMedia('(pointer: coarse), (width < 760px)').matches) focusField()
    else {
      inItsPlace = root?.querySelector<HTMLElement>('.stop') ?? undefined
      inItsPlace?.focus({ preventScroll: true })
    }
  })
})
/** “Stop”, if it has the keyboard only because “Send” went. A question that comes takes it from there. */
let inItsPlace: HTMLElement | undefined
$effect(() => {
  const id = asking?.id
  if (!id || !inItsPlace) return
  const hasIt = document.activeElement === inItsPlace
  inItsPlace = undefined
  if (hasIt) void tick().then(() => focusQuestion(id))
})

/** The menu of commands, files and conversations. */
let menu = $state<FieldMenu>()
const filesIn = $derived.by((): FilesIn | undefined => {
  if (conversation) return { conversation: conversation.id }
  const place = wish.place(inFlab ? FLAB : product)
  if (!place || place.type === 'empty') return
  return place.type === 'flab' ? {} : { product, repository: place.repository }
})

function onkeydown(event: KeyboardEvent) {
  // What one types on after sending is for nobody: the next one comes as soon as it is sent.
  if (queue && phase === 'sending' && event.key !== 'Tab') return event.preventDefault()
  if (menu?.press(event)) return
  if (event.key !== 'Enter' || event.shiftKey || event.isComposing) return
  event.preventDefault()
  // One line doesn't show all of a text, so it isn't sent from there.
  if (isBrief && matchMedia(small).matches) {
    opened = true
    return
  }
  // Holding it down could send what appears next.
  if (!event.repeat) send(event, event.ctrlKey || event.metaKey)
}

// The keyboard

/** Flab puts the keyboard into the field itself. */
function focusField() {
  if (!field || document.activeElement === field) return
  field.focus()
  guard.keyboard.brought(field, performance.now())
}
// Answers

/** The field of a question for other words than its choices. They are written where one writes anyway. */
const ownForm = $derived.by(() => {
  if (asking?.kind !== 'form' || asking.only_skip) return
  const form = formOf(asking.request)
  return form.own ? form : undefined
})
/** The conversations whose words are on their way with an answer. Nobody sends them twice. */
let onTheirWay = $state.raw<ReadonlySet<string>>(new Set())
const isAnswering = $derived(Boolean(conversation && onTheirWay.has(conversation.id)))
/** No message can go right now, and this passes by itself. */
const isBusy = $derived(phase === 'sending' || adding || isAnswering || !isKnown)
$effect(() => {
  const takesWords = asking?.kind === 'permission' || ownForm !== undefined
  const id = asking && takesWords && !answered.has(keyOf(asking.id)) ? asking.id : undefined
  // An answer is only words.
  const more = cards.length + pictures.list.length
  const isEmpty = !text.trim() && more === 0
  const words = draft?.instead
  untrack(() => {
    if (!id) instead = undefined
    else if (isEmpty || (words === id && more === 0)) instead = id
    // Another one than the words were for. They stay, and wait as a message does.
    else if (instead !== id || more > 0) instead = undefined
    // The draft remembers it for when the person comes back to this conversation.
    if (id && !isEmpty && (instead || more > 0)) drafts.answers(draftId, instead)
  })
})
$effect(() => {
  void instead
  sends.touch()
})

/** `words` came from the field, and go with the answer. */
async function answer(request: string, given: Answer, words?: string) {
  if (!conversation) return
  const key = keyOf(request)
  if (answered.has(key)) return
  answered = new Set([...answered, key])
  const { [key]: _, ...others } = notes
  notes = others
  const { id } = conversation
  if (words) onTheirWay = new Set([...onTheirWay, id])
  const card = document.activeElement?.closest('.asks > :is(article, form)')
  const result = await talks.answer(id, request, given)
  if (words) onTheirWay = new Set([...onTheirWay].filter((one) => one !== id))
  if (result.result === 'done') {
    drafts.write(`${id} ${request}`, '')
    if (words) drafts.sent(id, words)
    // What it was is gone, and the keyboard with it.
    await tick()
    // Unless the person went somewhere else meanwhile, such as into the field. A button of the next
    // question isn't that: the second click of a double click landed there.
    const at = document.activeElement
    const isOnNext = at?.closest('.asks > :is(article, form) button')
    if (at === document.body || card?.contains(at) || isOnNext) goOn(request)
    if (queue && conversation?.id === id) leaving = id
    return
  }
  answered = new Set([...answered].filter((one) => one !== key))
  const reason =
    result.reason ?? 'Flab didn’t answer, so nobody knows whether your answer arrived.'
  notes = { ...notes, [key]: visibly(reason) }
  if (conversation?.id !== id) return
  // Somebody writes for another question, which stays then. This one is the next.
  if (instead && instead !== request && text.trim()) return
  // Back to the question that it was for. The same words are for it, and no message.
  wanted = request
  if (words && text === words) instead = request
  await tick()
  const at = document.activeElement
  if (at === document.body || at?.closest('.asks > :is(article, form) button'))
    focusQuestion(request)
}

/** When nothing else is asked, the next conversation comes, unless the person goes on in this one. */
let leaving = $state<string>()
$effect(() => {
  const from = leaving
  if (!from) return
  const stays = () => {
    leaving = undefined
  }
  const timer = setTimeout(() => {
    leaving = undefined
    const isAnswered = open.every((one) => answered.has(keyOf(one.id)))
    if (conversation?.id === from && isAnswered && !hasWords) queue?.goOn()
  }, 1_000)
  const offs = [on(window, 'keydown', stays), on(window, 'pointerdown', stays), on(window, 'blur', stays)]
  return () => {
    clearTimeout(timer)
    for (const off of offs) off()
  }
})

/** An answer to another question than the one in sight failed. */
const comesBack = $derived(
  open.some(({ id }) => id !== asking?.id && notes[keyOf(id)] && !answered.has(keyOf(id))),
)

/** To the next question, or else to the field. Neither does something by itself. */
function goOn(from: string) {
  const next = open.find(({ id }) => id !== from && !answered.has(keyOf(id)))
  if (!next) return focusField()
  wanted = next.id
  void tick().then(() => focusQuestion(next.id))
}

const focusQuestion = (request: string) =>
  document.getElementById(`${id}-${request}-title`)?.focus()

/** The keyboard comes here from what closes beside it, unless keys are for a question or a tool. */
const isFree = $derived(open.length === 0 && !asksBelowTool && !previewAsks)
const takesHands = $derived(isFree && !guard.fromTool)
/** The person opened this one from the list, and Flab hasn’t read it yet. */
let opening = $state<string>()
const hearsOpened = (element: HTMLElement) =>
  on(element, 'flab:opened' as 'change', () => {
    opening = conversation?.id
  })
$effect(() => {
  if (!opening || (opening === conversation?.id && !talk)) return
  const isHere = opening === conversation?.id
  opening = undefined
  if (isHere && asking && !text.trim() && document.activeElement === field) focusQuestion(asking.id)
})

// Each question is shown from its start.
$effect(() => {
  void (asking && keyOf(asking.id))
  if (above) above.scrollTop = 0
})

// What somebody wrote for a question that is gone goes into the field.
$effect(() => {
  if (!talk || !conversation) return
  const { id } = conversation
  const known = new Set(open.map(({ id }) => id))
  untrack(() => {
    for (const { id: request, text } of drafts.below(id)) {
      if (known.has(request) || answered.has(keyOf(request))) continue
      drafts.write(`${id} ${request}`, '')
      if (!text.startsWith('{')) drafts.putBack(id, [text])
    }
  })
})

// Stopping and taking back

/** The turn that was stopped from here, until it has ended. */
let stopping = $state.raw<{ id: string; turn: number }>()
/**
 * Once no turn runs and something waits to be sent, nothing is stopping any more: the engine starts
 * for it, which may take long, and “Stop” has to work then.
 */
const isStopping = $derived(
  isWorking &&
    stopping?.id === conversation?.id &&
    stopping?.turn === talk?.turn &&
    (isRunning || waiting.length === 0),
)

/** In this tab, also after a reload: who stops something and looks at it goes on from there. */
const keptEnd = 'flab stopped'
/** The turn that the person ended from here, as long as nothing came after it. */
let ended = $state.raw<{ id: string; turn: number } | undefined>(
  JSON.parse(sessionStorage.getItem(keptEnd) ?? 'null') ?? undefined,
)
$effect(() => {
  if (ended) sessionStorage.setItem(keptEnd, JSON.stringify(ended))
})
const canCarryOn = $derived(
  ended?.id === conversation?.id &&
    ended?.turn === talk?.turn &&
    !isWorking &&
    !canSend &&
    !isGone &&
    open.length === 0 &&
    waiting.length === 0 &&
    !talk?.lost &&
    !talk?.closing,
)
/** A message like any other, so the conversation shows what it was told. */
function carryOn(event: MouseEvent) {
  // It waits with “Stop”, which begins anew when the turn is over, and so when this appears.
  if (!canCarryOn || isBusy || !isKnown || !stops.allows(event)) return
  handBack()
  drafts.write(draftId, 'Go on')
  letsWait = false
  go()
}

async function stop(event: MouseEvent, andSend: boolean) {
  if (!conversation || !talk || isStopping || !(andSend ? asks : stops).allows(event)) return
  const { id } = conversation
  const { turn = 0 } = talk
  const waited = waiting.map(({ text, pictures }) => ({ text, ...(pictures && { pictures }) }))
  const hadCards = waiting.some(({ along }) => along?.length)
  stopping = { id, turn }
  report(id)
  // Who stops it says something else next.
  handBack(event.currentTarget as HTMLElement)
  const result = await talks.stop(id, turn, andSend)
  if (result.result === 'done') {
    if (!andSend) ended = { id, turn }
    const note = putBack(id, result.taken_back ?? [])
    if (note) report(id, note)
    return
  }
  if (stopping?.id === id) stopping = undefined
  let failed = result.reason ? visibly(result.reason) : 'Flab didn’t answer, so it may still work.'
  // Better twice than not at all.
  if (result.result === 'unknown' && !andSend && waited.length > 0) {
    putBack(id, waited)
    failed += ' What waited is in the field too, and it may have been sent.'
    // Only Flab has them, and its answer didn’t arrive.
    if (hadCards) failed += ' Its cards aren’t: add them again.'
  }
  report(id, failed)
}

function putBack(id: string, messages: Omit<TakenBack, 'id'>[]) {
  if (messages.length === 0) return ''
  const note = restore(
    id,
    messages.map(({ text }) => text),
    messages.flatMap(({ along = [] }) => along),
    messages.flatMap(({ pictures = [] }) => pictures),
  )
  if (conversation?.id !== id) return note
  // A second Enter on “Stop” would send it.
  sendsLater()
  focusField()
  return note
}

async function takeBack(event: MouseEvent, message: Pick<TakenBack, 'id'>) {
  if (!conversation || !asks.allows(event)) return
  const { id } = conversation
  report(id)
  // Nothing waits any more that a mode could send, so what was chosen counts from now on.
  const both = waiting.length === 1 && pickedBoth
  const result = await talks.change(id, { take_back: message.id, ...both })
  if (result.result === 'done') {
    const note = putBack(id, result.taken_back ?? [])
    if (note) report(id, note)
    return
  }
  report(id, result.reason ? visibly(result.reason) : 'Flab didn’t answer. Try it again.')
}

/**
 * Takes a right away, so it doesn't wait as what gives one does: what the agent writes and asks would
 * keep the button waiting. Only keys that were meant for a tool don't count.
 */
async function forget(event: MouseEvent, answer: string) {
  if (!conversation || guard.refuses(event)) return
  const { id } = conversation
  report(id)
  const result = await talks.change(id, { forget: answer })
  if (result.result !== 'done')
    report(id, result.reason ? visibly(result.reason) : 'Flab didn’t answer. Try it again.')
}

/** For a screen reader, because a question appears far from where the person is. */
const said = $derived(
  open
    .map(({ agent, kind, request, covers }) => {
      const does = kind === 'form' ? 'has a question' : `wants to ${askedOf(request, covers).does}`
      return `${agentIn(talk?.agents, agent, engineName)} ${does}.`
    })
    .join(' '),
)
/** What stands in an empty field. */
function hintFor() {
  // In one line beside pictures, which need the room on a phone.
  if (!conversation && pictures.list.length > 0) return making?.asks ?? 'Say what you want to do'
  if (!conversation) return making?.asks ?? 'Say what you want to know or change'
  if (instead) return ownForm ? 'Or say something else' : 'Or say what to do instead'
  if (canAdd) return 'Add something while it works'
  if (isWorking) return 'Write, also while it works'
  return making?.asks ?? 'Say what to do next'
}

/** Those of the conversation, to choose from, and before its first session those that the engine last had. */
const modes = $derived.by(() => {
  const { opened, turn, held } = talk ?? {}
  if (opened?.modes) return opened.modes
  // An engine without modes leaves no `opened`.
  if (hasJustSaid(held) || (turn && !opened)) return []
  const about = wish.about[engine]
  // The record of an older Flab has the mode alone.
  if (opened) return about?.modes ?? []
  return about?.modes ?? ownModeOf(engine, about, undefined, undefined).begins?.modes ?? []
})
const help = $derived.by(() => {
  if (!talk?.held) return
  const says = helpFor(talk.held, modes.length > 1, pickedMode !== undefined)
  const goesToo = pickedMode && !needsModel && 'If you send another message, what waits goes too.'
  return [says, goesToo].filter(Boolean).join(' ')
})
/** Where this one was begun to work. */
function placeIn({ place, product }: Conversation) {
  if (place?.type === 'copy') return `In a private copy${product ? ` of ${visibly(product)}` : ''}`
  return place?.type === 'folder'
    ? `In your ${place.flab ? 'Flab repository' : 'own folder'}, ${visibly(place.path)}`
    : 'In an empty folder'
}
/** Where it works and how much it asks, in one line below the field. */
const whereIs = $derived.by(() => {
  if (!talk?.place) return ''
  const where = talk.copy_removed ? 'Its private copy was removed' : placeIn(talk)
  return talk.closing ? `${where} · ${visibly([talk.engine, talk.model].filter(Boolean).join(', '))}` : where
})
const isOwn = $derived(talk?.place?.type === 'folder')

$effect(() => {
  about = {
    title: conversation ? (talk ? visibly(talk.title) || untitled : '') : 'New conversation',
    canGoOn: Boolean(talk && !talk.closing && ((talk.turn ?? 0) > 0 || waiting.length > 0)),
    canGoAside: canAside,
    hasCopy: talk?.copy === true,
    folder:
      !talk?.place || talk.closing || talk.copy_removed
        ? undefined
        : talk.place.type === 'folder'
          ? 'own'
          : talk.place.type,
    hasWork: talk?.work !== undefined,
    changes:
      !talk?.place || talk.place.type === 'empty' || talk.closing || talk.copy_removed || making
        ? undefined
        : JSON.stringify([talk.ref.id, talk.state, talk.turn, talk.changed, talk.branches?.length, talk.waiting?.length, cameBack, live]),
    isOpen: talk !== undefined && !talk.closing,
    isThere: talk !== undefined,
  }
})
</script>

<svelte:window onfocus={lookAgain} onblur={guard.onblur} />
<svelte:document onvisibilitychange={lookAgain} />

<section
  class={[
    'strip',
    isNew && !making && 'new',
    isNew && !making && (isAlone || isFirst) && 'middle',
    open.length > 0 && 'asking',
    isBrief && 'brief',
  ]}
  bind:this={root}
  style:--below="{belowHeight - (offers ? offerHeight : 0)}px"
  aria-label="Write to the engine"
  data-goes-on={takesHands || undefined}
  data-types-on={(takesHands && !queue) || undefined}
  data-is-free={(isFree && !queue) || undefined}
  onpointerdowncapture={guard.pointed}
  onkeydowncapture={guard.keyboard.touch}
  onfocusin={guard.cameIn}
  {@attach guard.listen}
  {@attach hearsOpened}
  {@attach hearsLook}
  {@attach hearsSetUp}
  {@attach hearsMenu}
>
  <p class="words" role="status">{said}</p>
  <p class="words" role="status">{guard.refusal}</p>
  <!-- The first that `Tab` reaches. No key does anything here. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <!-- biome-ignore lint/a11y/useSemanticElements: it isn’t a set of form fields -->
  <div
    class="top"
    role="group"
    aria-label="State of the conversation"
    tabindex="0"
    bind:this={top}
    {@attach guard.enters}
  >
    {#if talk && isWorking && open.length === 0 && !isSending && !isStopping && saysNothing(talk)}
      <Now {talk} {api} name={engineName} />
    {/if}
    <p
      class={[
        conversation && !isGone && 'status',
        (isGone || (!conversation && (isNew || isPale)) || (isSending && isPale) || (talk && !isSending && !isStopping && !talk.unread && ((!help && saysNothing(talk)) || (talk.held && waiting.length > 0 && !talk.lost)))) &&
          'words',
        isWorking && 'goes-on',
      ]}
      role="status"
    >
      {#if !conversation && !isNew}
        <span aria-hidden="true">Sending…</span>
      {:else if isGone || !conversation}
        Write to the engine
      {:else if talk}
        {#if isSending}
          <!-- A screen reader hears what comes of the message, and not also that it is on its way. -->
          <span aria-hidden="true">Sending…</span>
        {:else}
          {#if isStopping}It’s stopping.{:else}{statusOf(talk)}{/if}
          {#if help}{help}{/if}
          {#if talk.unread}{unreadOf(talk.unread)}{/if}
          {#if talk.held && waiting.length > 0 && !talk.lost && !refused}
            To try again, take it back and send it.
          {/if}
        {/if}
      {:else}
        {now?.problem ? visibly(String(now.problem)) : 'Loading…'}
      {/if}
    </p>
    {#if guard.fromTool}
      <!-- Over what the tool shows, so that nothing moves under a press that takes the keyboard. -->
      <p class={['keys', (guard.movedAt !== undefined || guard.refusal) && 'shown']}>
        {#if guard.movedAt !== undefined}
          <span class="aside">Keys are here, not in the tool.</span>
        {/if}
        <!-- For who presses it with a screen reader. `Tab` doesn't reach it. -->
        <button
          class="here"
          tabindex="-1"
          onclick={(event) => {
            top?.focus()
            guard.here()
            event.stopPropagation()
          }}
        >
          Press Enter to use the keys here
        </button>
      </p>
    {/if}
  </div>
  <div class="above" bind:this={above}>
    <div class="content" bind:this={content}>
      {#if isGone}
        <div class="one">
          <p>
            This conversation isn’t there any more. If an address led you here, it may be mistyped or
            from another Flab.
          </p>
          <button onclick={() => onChoose(null)}>See all of them</button>
        </div>
      {:else if !conversation && making}
        <!-- What there is to say before it is in the place of the messages. -->
      {:else if isNew}
        <NewAbout
          id="{id}-new"
          {wish}
          {products}
          {product}
          closeOn={draftId}
          refuses={guard.refuses}
          onProduct={(name) => {
            wish.chosen = name
            lookSaid = ''
          }}
          onLook={look}
        />
        <NewTalk
          {wish}
          {product}
          onSetUp={services.openSetup}
          looked={looking && !product && services.productsRead
            ? 'Choose below which product, and Flab goes on.'
            : looking && !services.productsRead
              ? 'Flab is still loading your products, and goes on then.'
              : lookSaid}
          workOn={services.workOn}
          onDropWorkOn={() => services.dropWorkOn()}
        />
      {:else if conversation}
        {#if talk?.unprepared && talk.product}
          {#key conversation.id}
            <PrepareCard
              id="{id}-prepare"
              {talks}
              conversation={conversation.id}
              product={talk.product}
              unprepared={talk.unprepared}
            />
          {/key}
        {/if}
        {#if asking}
          <section class="asks" aria-label="Flab asks you">
            {#if open.length > 1}
              <div class="turns">
                <span class="quiet">{at + 1} of {open.length}</span>
                <button aria-label="The question before" title="The one before" onclick={(event) => turn(event, -1)}>
                  <Icon path="M15 5l-7 7 7 7" />
                </button>
                <button aria-label="The next question" title="The next one" onclick={(event) => turn(event, 1)}>
                  <Icon path="M9 5l7 7-7 7" />
                </button>
              </div>
            {/if}
            <!-- Another conversation can have a question with the same id. -->
            {#key keyOf(asking.id)}
              {#if asking.kind === 'form'}
                <AskForm
                  id="{id}-{asking.id}"
                  request={asking}
                  agents={talk?.agents}
                  engine={engineName}
                  steady={asks}
                  sent={answered.has(keyOf(asking.id))}
                  problem={notes[keyOf(asking.id)]}
                  kept={drafts.of(`${conversation.id} ${asking.id}`)?.text ?? ''}
                  onKeep={(json) => drafts.write(`${conversation.id} ${asking.id}`, json)}
                  onAnswer={(given) => answer(asking.id, given)}
                />
              {:else}
                <AskCard
                  id="{id}-{asking.id}"
                  request={asking}
                  agents={talk?.agents}
                  engine={engineName}
                  {folder}
                  steady={asks}
                  sent={answered.has(keyOf(asking.id))}
                  problem={notes[keyOf(asking.id)]}
                  onAnswer={(given) => answer(asking.id, given)}
                />
              {/if}
            {/key}
          </section>
        {/if}
        {#if shownWaiting.length > 0}
          <ul class="waiting" aria-label="Messages that wait to be sent">
            {#each shownWaiting as message, index (message.id)}
              <li class="one">
                <p>
                  {#if !talk?.held}
                    <b>{goesIn.includes(message) ? 'Goes into this turn' : isRunning ? 'Waits until it is done' : 'Waits for the engine'}</b>
                    {#if isRunning && message.why}<span class="why">{visibly(message.why)}</span>{/if}
                  {:else if index > 0}
                    <b>Not sent either</b>
                  {:else}
                    <b>Not sent:</b>
                    {refused && talk.chosen_model
                      ? `${engineName} doesn’t have the model ${visibly(talk.chosen_model)}.`
                      : [`${reasonOf(talk.held)}.`, help].filter(Boolean).join(' ')}
                  {/if}
                  {#if message.text}
                    <span class="cut" title={visibly(message.text)}>{visibly(message.text)}</span>
                  {/if}
                  {#if message.along?.length}
                    <span class="cut">
                      With it: {message.along
                        .map(({ title, comment }) => exactly(comment ? `${title}: ${comment}` : title))
                        .join(', ')}
                    </span>
                  {/if}
                </p>
                {#if message.pictures?.length}
                  <WaitingPictures
                    conversation={conversation.id}
                    list={message.pictures}
                    {talks}
                    {pictures}
                    refuses={guard.refuses}
                  />
                {/if}
                <button
                  aria-disabled={!asks.ready}
                  aria-label="Take back “{message.text
                    ? visibly(message.text.slice(0, 60))
                    : visibly(message.pictures?.[0] ? nameOf(message.pictures[0]) : (message.along?.[0]?.title ?? ''))}”"
                  onclick={(event) => takeBack(event, message)}
                >
                  Take back
                </button>
                {#if needsModel && index === 0}
                  <button class="main" onclick={() => void chooser?.show()}>Choose a model</button>
                {/if}
                {#if sendMode && index === 0}
                  <button
                    class={['in-mode', !needsModel && 'main']}
                    aria-disabled={!asks.ready || choosing}
                    onclick={sendInMode}
                  >
                    {sendsIn(sendMode, waiting.length)}
                  </button>
                {/if}
                <!-- While the engine only starts, there is no turn that it could end. -->
                {#if isRunning && index === 0}
                  <button
                    aria-disabled={!asks.ready || isStopping}
                    title="Ends what it does now, and sends this"
                    onclick={(event) => stop(event, true)}
                  >
                    Stop and send
                  </button>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
        <!-- A question comes before everything, also before this. -->
        {#if talk && open.length === 0 && !making}
          {#key talk.ref.id}
            <ShownTools
              {api}
              {services}
              {talk}
              steady={asks}
              onAsks={(isAsking) => {
                previewAsks = isAsking
              }}
            />
            <Made {api} {talk} onOpen={(thing) => services.show(thing)} />
          {/key}
        {/if}
        {#if inCopy}
          <div class={['one', !inCopy.problem && !inCopy.blocked && 'calm']}>
            <p>
              {#if inCopy.problem}
                <b>Flab can’t count what changed</b> in the private copy: {visibly(inCopy.problem)}
              {:else}
                {#if inCopy.files > 0}
                  <!-- Nothing between them: without lines, a comma follows the words. -->
                  <ChangedWords files={inCopy.files} {onChange} />{inCopy.added || inCopy.removed ? ` +${inCopy.added} −${inCopy.removed}` : ''}{whereItIs}
                {/if}
                {#if inCopy.blocked}
                  {#if inCopy.files > 0}<br />{/if}<b>No branch can be made of it</b>: {visibly(inCopy.blocked)}
                {/if}
              {/if}
            </p>
          </div>
        {:else if talk && onChange && open.length === 0 && (!copied || counts[copied]?.sign === countSign)}
          {#key talk.ref.id}<ChangedHere {api} {talk} {isWorking} {onChange} />{/key}
        {/if}
      {/if}
    </div>
  </div>
  {#if !isGone}
    <p class="words" role="status">{goesNow}</p>
    <div class="below" bind:this={below} bind:offsetHeight={belowHeight}>
      {#if draft?.from}
        <p class="one">
          <span class="quiet">From {draft.from.replace(/^The /, 'the ')}</span>
        </p>
      {/if}
      {#if drafts.lost}
        <p class="one wrong" role="alert">
          <span>
            <b>This browser doesn’t keep what you write.</b> It’s gone when you close this page.
          </span>
        </p>
      {/if}
      {#if problem}
        <div class="one problem wrong" role="alert">
          <span>{problem.text}</span>
          {#if problem.opens}
            {const id = $derived(problem.opens)}
            <button
              onclick={() => onChoose({ connection: 'local', kind: 'flab/conversation', id })}
            >
              Open it
            </button>
          {/if}
        </div>
      {/if}
      {#if isNew && !making}
        {#each services.left.notSent as one (one.draft.key)}
          <div class="one problem wrong" role="alert">
            <span>{notSentOf(one)}</span>
            <button onclick={() => takeUp(one)}>Put it in the field</button>
          </div>
        {/each}
      {/if}
      {#if comesBack}
        <p class="one problem wrong" role="alert">
          <span>Something went wrong with your answer before. That question comes back after this one.</span>
        </p>
      {/if}
      {#if !conversation && !isShown && unshown}
        <p class="one problem wrong" role="alert">
          <span>
            Flab can’t load the choices for a new conversation, so it sends nothing. What you write
            stays here. {visibly(unshown)}
          </span>
        </p>
      {/if}
      {#if unknown !== undefined}
        <p class="one wrong" role="status">
          <span>The engine listed no command <code>/{visibly(unknown)}</code>.</span>
        </p>
      {/if}
      <!-- The field names it already, and the conversation says where it began. -->
      <p class="words from-next" role="status">{fromNext}</p>
      <!-- In sight only where a question takes the room of the cards. -->
      {#if cards.length + pictures.list.length > 0}
        <p id="{id}-along-count" class="going words">
          {goAlong(cards.length, pictures.list.length)}
        </p>
      {/if}
      <!-- Nothing more can be said once its copy or all of it goes. -->
      <!-- While a question is open, it gets the room, until somebody goes to the field. -->
      <div
        class={[
          'field',
          isCompact && 'compact',
          pictures.isOver && 'over',
        ]}
        data-field
        bind:this={box}
        {@attach pictures.takes}
        hidden={talk?.closing !== undefined}
      >
        <!-- It gives way before the question does, and the field never does. -->
        <div class={['goes', isBrief && 'brief']} bind:this={goes}>
          <Along
            id="{id}-along"
            {cards}
            {removes}
            refuses={guard.refuses}
            onRemove={remove}
            {onGo}
            onPage={(page) => services.showOnPage(page)}
          />
          <PicturesAlong {pictures} {removes} refuses={guard.refuses} />
        </div>
        <textarea
          {id}
          data-draft={draftId}
          bind:this={field}
          rows="1"
          aria-label={conversation ? 'Message' : 'First message'}
          aria-describedby="{id}-hint"
          placeholder={hintFor()}
          enterkeyhint="send"
          value={text}
          onclick={() => {
            opened = true
          }}
          oninput={(event) => {
            opened = true
            if (!guard.fromTool) enter.wrote()
            drafts.write(draftId, event.currentTarget.value)
            menu?.typed(event)
            if (phase === 'writing') report(draftId)
          }}
          {onkeydown}
        ></textarea>
        <FieldMenu
          bind:this={menu}
          id="{id}-menu"
          {api}
          {field}
          {text}
          engine={engineName}
          commands={conversation ? (talk?.commands ?? []) : undefined}
          descriptions={talk?.command_descriptions}
          folder={filesIn}
          find={talks.files}
          own={conversation?.id}
          isOff={asking !== undefined || !live}
          onConversation={(ref) => void attach(draftId, () => talks.along([ref]))}
        />
        <div class="row">
          {#if making && !isCompact}
            <button
              class="point"
              aria-pressed={making.point.on}
              aria-disabled={!making.point.can}
              onclick={() => {
                if (making.point.can) making.point.press()
              }}
            >
              Point
            </button>
          {/if}
          <AddPicture id="{id}-picture" {pictures} denied={noPictures} refuses={guard.refuses} />
          <AddSelected
            id="{id}-add"
            selected={selected.length}
            {naming}
            {adding}
            {adds}
            onAdd={add}
          />
          <Tasks
            id="{id}-tasks"
            tasks={talk?.tasks}
            closeOn={`${draftId} ${questions}`}
            refuses={guard.refuses}
          />
          <span class="space"></span>
          <!-- It comes back with the whole field. -->
          {#if !isCompact && open.length === 0 && (!conversation || !talk || talk.engine)}
            <div class="choosing">
              <EngineModel
                bind:this={chooser}
                id="{id}-engine"
                engine={wish.shown(engine, talk?.harness)}
                engines={conversation
                  ? undefined
                  : wish.engines.map((name) => wish.shown(name))}
                {known}
                chosen={conversation ? nextModel : wish.model || undefined}
                effort={(conversation ? nextEffort : wish.effort) || undefined}
                isElsewhere={(model) =>
                  wish.engines.some(
                    (other) =>
                      other !== engine &&
                      wish.shown(other).missing === undefined &&
                      models?.of(other).list?.models.some(({ name }) => name === model),
                  )}
                conversation={conversation
                  ? {
                      model: talk?.model,
                      effort: talk?.effort,
                      context,
                      isOld,
                      paid: talk?.mode?.paid === true,
                    }
                  : undefined}
                {loading}
                refused={needsModel}
                closeOn={`${draftId} ${questions}`}
                refuses={guard.refuses}
                onEngine={(name) => {
                  wish.engine = name
                }}
                onModel={chooseModel}
                onEffort={chooseEffort}
                onOpen={learnAnew}
                onAsk={models && !(conversation ? undefined : wish.missing)
                  ? () => void models.ask(engine).then(() => wish.learn(!conversation))
                  : undefined}
              />
              {#if !loading}
                <ModeChoice
                  id="{id}-mode"
                  engine={wish.shown(engine, talk?.harness).title}
                  isThere={conversation !== null}
                  modes={conversation ? modes : wish.modes(product)}
                  mode={conversation ? talk?.mode : undefined}
                  {shownMode}
                  own={conversation ? undefined : wish.ownMode(product)}
                  chosen={(conversation ? (pickedMode ?? talk?.chosen_mode) : wish.mode) || undefined}
                  isHeld={sendMode !== undefined}
                  {isStarting}
                  isSending={phase === 'sending' && outgoing?.id === draftId}
                  closeOn={`${draftId} ${questions}`}
                  refuses={guard.refuses}
                  onMode={chooseMode}
                  onOpen={learnAnew}
                />
              {/if}
            </div>
          {/if}
          {#if isWorking && canAside}
            <button
              class="round aside-ask"
              aria-label="Ask on the side"
              title="Ask on the side, in a second conversation with its own copy. This one goes on working. What is in the field goes along."
              aria-disabled={asksAside}
              aria-busy={asksAside}
              onclick={askAside}
            >
              <Icon path="M4 5h11v8H9l-3 3v-3H4zM18 9h2v8h-2v3l-3-3h-4" />
            </button>
          {/if}
          {#if isWorking}
            <button
              class="round stop"
              aria-label="Stop"
              title={waiting.length > 0
                ? 'Stop. What waits comes back into this field.'
                : 'Stop'}
              aria-disabled={!stops.ready || isStopping}
              onclick={(event) => stop(event, false)}
            >
              <i></i>
            </button>
          {/if}
          {#if offersSend}
          <button
            class={['round send', canSend && 'can', ((instead && text.trim()) || queue) && 'says', queue && 'goes-next']}
            aria-label={instead && text.trim() ? undefined : queue ? 'Send and go on' : 'Send'}
            title={instead && text.trim() ? undefined : queue ? 'Send, and go on to the next one (Enter)' : addsIt ? 'Add to this turn (Enter)' : 'Send (Enter)'}
            aria-disabled={phase === 'sending' || adding || isAnswering || !sends.ready || !canSend || pictures.waits || !isKnown}
            aria-describedby={cards.length + pictures.list.length > 0 ? `${id}-along-count` : undefined}
            onclick={send}
          >
            {#if instead && text.trim()}{ownForm ? 'Answer with this' : 'No, and send this'}{:else if queue}<span>Send and go on</span>{/if}
            <Icon path="M12 19V5M6 11l6-6 6 6" />
          </button>
          {/if}
        </div>
      </div>
      <p
        id="{id}-hint"
        class={[
          'hint',
          !isAnswering && !(!conversation && !isShown && !unshown) && !pictures.waits && 'words',
        ]}
        hidden={talk?.closing !== undefined}
      >
        {#if isAnswering}
          Sending…
        {:else if hasMissed && !isNew && instead}
          A question came just now, and takes these words as its answer. Press Enter again for that.
        {:else if hasMissed}
          What goes with it changed just now. Press Enter again to send it.
        {:else if goesNext && phase === 'sending'}
          It goes as soon as Flab has the one before it.
        {:else if goesNext}
          It goes as soon as Flab has looked at the folder.
        {:else if pictures.waits}
          It goes when the pictures are there.
        {:else if !conversation && !isShown && !unshown}
          Flab is loading the choices for this conversation. You can send it then.
        {:else if queue}
          Enter sends it and brings the next one. Shift+Enter starts a new line.
        {:else if addsIt}
          Enter adds it to this turn. Ctrl+Enter lets it wait until the turn is over.
        {:else if isWorking && waiting.length === 0 && !talk?.runs_on?.commands.length}
          Enter sends. Your message waits until the engine has finished.
        {:else}
          Enter sends, and Shift+Enter starts a new line.
        {/if}
      </p>
      {#if madeNow}<p class="one" role="status"><span>{madeNow}</span></p>{/if}
      {#if talk && !talk.closing}
        <GetsFull
          {context}
          engine={engineName}
          {isOld}
          isAsked={open.length > 0 || asksBelowTool || previewAsks}
        />
      {/if}
      {#if queue}
        <Onward
          {queue}
          steady={goesOn}
          onEnter={() => (asking ? focusQuestion(asking.id) : focusField())}
        />
      {/if}
      <!-- One that makes something works in a folder of its own, which nobody chooses. -->
      {#if making}
        <!-- Its page says what it is about. -->
      {:else if !conversation}
        <NewWhere
          id="{id}-new"
          {wish}
          {product}
          closeOn={draftId}
          refuses={guard.refuses}
        />
        <!-- It is below the field, so that nothing moves once somebody writes. -->
        {#if offers}
          <section class="offer" bind:offsetHeight={offerHeight} aria-label="To begin with">
            <p>An agent works on it, in a copy of your files.</p>
            <button type="button" onclick={look}>
              {product && !inFlab ? `Look at ${visibly(product)} with me` : 'Look at a repository with me'}
            </button>
          </section>
        {/if}
      {:else if whereIs}
        <div class="where">
          <Icon path={isOwn ? 'M3 6h6l2 3h10v10H3z' : 'M7 11V8a5 5 0 0110 0v3M5 11h14v9H5z'} size={14} />
          <span title={whereIs}><span class="words">Where it works: </span>{whereIs}</span>
          {#if addsIt && canSend}
            <button
              class="later"
              title="Send it when this turn is over (Ctrl+Enter)"
              aria-disabled={phase === 'sending' || !sends.ready || !isKnown}
              onclick={(event) => send(event, true)}
            >
              Let it wait
            </button>
          {:else if canCarryOn}
            <button
              class="later"
              title="Sends “Go on”"
              aria-disabled={!stops.ready || !isKnown}
              onclick={carryOn}
            >
              Go on
            </button>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</section>

{#if showsAbout && talk}
  <About
    {api}
    {talk}
    {talks}
    id="{id}-about"
    steady={asks}
    onForget={forget}
    onShow={(thing) => services.show(thing)}
    onClose={() => {
      showsAbout = false
    }}
  />
{/if}
{#if pictures.large}
  <LargePicture
    id="{id}-large"
    name={pictures.large.name}
    whole={pictures.large.whole}
    onClose={() => {
      pictures.large = undefined
    }}
  />
{/if}
{#if finding}
  <Finder
    {services}
    ask={finding.ask}
    shown={conversation?.id}
    onShow={onChoose}
    onClose={() => {
      finding = undefined
    }}
  />
{/if}

{#if talk && renames === talk.ref.id}
  <RenameForm
    {services}
    {talk}
    onClose={() => {
      renames = undefined
    }}
  />
{/if}

{#if talk && !talk.closing && choosesWorkFor === talk.ref.id}
  <WorkOnForm
    {api}
    {services}
    {talk}
    onClose={() => {
      choosesWorkFor = undefined
    }}
  />
{/if}

{#if talk && commitsFor === talk.ref.id}
  {const itsId = $derived(talk.ref.id)}
  <OutwardDialog
    {services}
    outward={outwardOf(talks, itsId)}
    {isWorking}
    {onChange}
    onNext={about?.canGoOn
      ? () => {
          nextFor = itsId
        }
      : undefined}
    onClose={() => {
      commitsFor = undefined
      // What was committed isn't only in the copy any more.
      cameBack += 1
    }}
  />
{/if}

{#if talk && nextFor === talk.ref.id}
  <NextStep
    {api}
    {services}
    {talk}
    onMade={(made) => {
      madeNow = `Made ${made.run ? 'the run' : 'the work item'}.`
    }}
    onClose={() => {
      nextFor = undefined
    }}
  />
{/if}

<style>
  .strip {
    container: strip / inline-size;
    position: relative;
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    min-height: 0;
    max-height: 78%;
    padding: 10px 12px;
    border-top: 1px solid var(--flab-line);
  }

  /* In the middle, as wide as what was said above it. */
  .strip > :is(.top, .above, .below) {
    width: min(760px, 100%);
    margin-inline: auto;
  }

  /* As wide as the field, with room for the outline of a button at its edge. */
  .strip > .above {
    width: min(768px, 100% + 8px);
    margin-inline: max(-4px, (100% - 768px) / 2);
  }

  /* The question counts most, and its answers need room below it. What was said last stays in view
     if there is room for both. */
  .asking {
    max-height: max(78%, min(90%, 480px));
  }

  /* Nothing is above a new one, so its field is in the middle until the first message. */
  .middle {
    flex: 1000 1 auto;
    gap: 10px;
    max-height: none;
    border: 0;
  }

  /* What is said there grows upwards, and the field stays, unless a long text needs the room. */
  .middle .above {
    display: flex;
    flex: 0 1 auto;
    flex-direction: column;
    min-height: clamp(0px, 100% - var(--below) - 24px, 39%);
  }

  @media (height < 560px) {
    .middle .above {
      min-height: 0;
    }
  }

  .offer {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding-top: 22px;
    color: var(--flab-text-quiet);
    text-align: center;
  }

  .top {
    flex: none;
    min-height: 0;
    border-radius: 6px;
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }

  /* Only words for a screen reader, so it takes no room. Its few pixels above what follows are for the
     outline when the keyboard is there. They are always there: whatever changes its size here makes
     every answer wait again. */
  .top:not(:has(> :not(.words, .keys))) {
    min-height: 6px;
    margin: -6px auto -8px;
  }

  .goes-on::before {
    content: '';
    display: inline-block;
    width: 12px;
    height: 12px;
    margin-right: 9px;
    border: 2px solid var(--flab-line);
    border-top-color: var(--flab-selected-text);
    border-radius: 50%;
    vertical-align: -1px;
    animation: turn 0.8s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .goes-on::before {
      animation: none;
    }
  }

  .keys {
    position: absolute;
    right: 12px;
    bottom: calc(100% + 8px);
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 14px;
    border: 1px solid var(--flab-line);
    border-radius: 999px;
    background: var(--flab-panel);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.14);
    font-size: 13px;
  }

  .top:not(:focus-within) > .keys:not(.shown) {
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .here {
    min-height: 32px;
    padding: 0;
    background: none;
    color: inherit;
    font-size: inherit;
    font-weight: 600;
  }

  .here:hover {
    box-shadow: none;
  }

  .above {
    flex: 0 1 auto;
    min-height: 0;
    overflow-y: auto;
    /* What appears here must not pull something else under a finger. */
    overflow-anchor: none;
    scrollbar-width: thin;
  }

  .above:not(:has(.content > *)) {
    display: none;
  }

  .content {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    /* The outline of a button at the edge. */
    padding: 2px 4px;
  }

  .middle .content {
    margin-top: auto;
  }

  .asks {
    position: relative;
    min-width: 0;
  }

  /* Beside the first line of the question, which leaves room for it. */
  .turns {
    position: absolute;
    top: -4px;
    right: -4px;
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: 13px;
  }

  .asks:has(> .turns) :global(h3) {
    padding-right: 130px;
  }

  .turns button {
    display: grid;
    place-items: center;
    width: 32px;
    min-height: 30px;
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
  }

  .waiting {
    display: grid;
    gap: 8px;
  }

  /* One thing to know, in one row, and at most two things to do about it. */
  .strip :global(.one) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }

  .strip :global(.one > :is(p, span)) {
    flex: 1 1 220px;
    min-width: 0;
  }

  .strip :global(.one b) {
    font-weight: 600;
  }

  .strip :global(.one button:not(.thumb, .inline)) {
    flex: none;
    min-height: 36px;
    padding: 0 14px;
  }

  .strip .one:has(button.in-mode) > p {
    flex-basis: 100%;
  }

  /* It has the name of a mode, which an engine chooses. */
  .strip .one button.in-mode {
    flex: 0 1 auto;
    max-width: 100%;
    padding-block: 6px;
    line-height: 1.25;
    text-align: start;
    white-space: normal;
    overflow-wrap: anywhere;
  }

  .strip :global(.one button.main) {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .wrong {
    color: var(--flab-attention-text);
  }

  .cut {
    display: block;
    overflow: hidden;
    color: var(--flab-text-quiet);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @container strip (width < 460px) {
    .strip :global(.one:has(button + button) > p) {
      flex-basis: 100%;
    }
  }

  .below {
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    min-width: 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 8px 8px 7px 14px;
    border: 1.5px solid color-mix(in srgb, var(--flab-text-quiet) 72%, var(--flab-panel));
    border-radius: min(16px, calc(var(--flab-shape-item) * 1.35));
    background: var(--flab-panel);
  }

  .field:has(textarea:focus) {
    border-color: var(--flab-selected-text);
    box-shadow: 0 0 0 3px var(--flab-selected-fill);
  }

  .field.over {
    border-style: dashed;
    border-color: var(--flab-selected-text);
    background: var(--flab-selected-fill);
  }

  /* As a person sees it who uses other colours than those of the page. */
  @media (forced-colors: active) {
    .field:has(textarea:focus) {
      outline: 2px solid;
    }
  }

  .goes:not(:has(:global(li))) {
    display: none;
  }

  textarea {
    display: block;
    width: 100%;
    min-width: 0;
    min-height: 23px;
    max-height: min(180px, 30dvh);
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font: inherit;
    field-sizing: content;
    resize: none;
  }

  textarea::placeholder {
    color: var(--flab-text-quiet);
    opacity: 1;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  .space {
    flex: 1;
  }

  .choosing {
    display: flex;
    flex: 0 1 auto;
    min-width: 0;
  }

  .point {
    flex: none;
    min-height: 32px;
    margin-left: -8px;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
  }

  /* What the copy holds. The button in the bar above the conversation leads, and says the same. */
  .calm {
    color: var(--flab-text-quiet);
    font-size: 13px;

    :global(:is(b, .inline)) {
      color: inherit;
      font-weight: 500;
    }
  }

  .point:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .point[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .round {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    min-height: 36px;
    margin-left: 4px;
    padding: 0;
    border-radius: min(50%, calc(var(--flab-shape-button) + 1px));
  }

  /* It leads as soon as there is something to send: words, a comment or a picture. */
  .send {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  .send.can {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .send.says {
    grid-auto-flow: column;
    gap: 6px;
    width: auto;
    padding: 0 10px 0 14px;
    border-radius: var(--flab-shape-button);
    font-size: 13px;
  }

  /* The way on is one line below, so the arrow is enough where there is little room. */
  @container strip (width < 560px) {
    .send.goes-next span {
      display: none;
    }
  }

  .stop {
    background: var(--flab-bad-text);
    color: var(--flab-panel);
  }

  .aside-ask {
    background: none;
    color: var(--flab-text-quiet);
  }

  .aside-ask:hover {
    background: var(--flab-quiet);
    color: inherit;
  }

  .stop i {
    width: 11px;
    height: 11px;
    border-radius: 2px;
    background: currentColor;
  }

  .send.can[aria-disabled='true'],
  .stop[aria-disabled='true'],
  :is(.waiting, .content) [aria-disabled='true'] {
    opacity: 0.6;
  }

  .hint {
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .where {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    /* As high as the button that is there before the first message, or the field would move. */
    min-height: 24px;
    color: var(--flab-text-quiet);
    font-size: 12.5px;

    > span {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    /* Its drawing has some room around it. */
    > :global(svg) {
      flex: none;
      margin-left: -2px;
    }
  }

  /* As high as the line that it is in, so that nothing moves when it comes. A finger has more. */
  .later {
    position: relative;
    flex: none;
    min-height: 0;
    margin-left: auto;
    padding: 0 2px;
    border: 0;
    background: none;
    color: var(--flab-text);
    font-size: inherit;
    line-height: 22px;

    &::after {
      content: '';
      position: absolute;
      inset: -6px -8px;
    }

    &:hover {
      text-decoration: underline;
    }

    &[aria-disabled='true'] {
      color: var(--flab-text-quiet);
    }
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .field[hidden],
  .hint[hidden] {
    display: none;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  @media (pointer: coarse), (width < 760px) {
    .round {
      width: 44px;
      min-height: 44px;
    }

    .send.says {
      width: auto;
    }

    .here,
    .point,
    .turns button,
    .strip :global(.one button:not(.inline)) {
      min-height: 44px;
    }

    .turns button {
      width: 44px;
    }

    /* Smaller, and a phone makes the whole page larger when somebody writes. */
    textarea {
      font-size: 16px;
    }
  }

  @media (width < 760px) {
    .strip {
      padding: 8px 10px 10px;
    }

    .row {
      flex-wrap: wrap;
      row-gap: 0;
    }

    .choosing {
      flex-basis: 100%;
      order: -1;
      margin-left: -8px;
    }
  }

  /* The model and the mode have the first line, and all of the buttons the second. That goes by the
     width of the field and never by what stands in it, so nothing that comes or goes moves it. */
  @container strip (width < 440px) {
    .row {
      flex-wrap: wrap;
      row-gap: 0;
    }

    .choosing {
      flex-basis: 100%;
      order: -1;
      margin-left: -8px;
    }
  }

  /* What a preview would do is a question too. Where a phone is short, its buttons need the room of
     a line of the field. The mode stays, beside what sends, and the model and what can be added
     come back with the room. */
  @media (width < 760px) and (height < 640px) {
    .strip:has(:global(.content .over:not(.empty) > .would)) .row {
      /* It takes what the buttons leave, so that it never begins a line of its own. */
      & .choosing {
        flex: 1 1 0;
        justify-content: flex-end;
        order: 0;
        margin-left: 0;
      }

      & :global(:is(.chooser, .adds, .space)) {
        display: none;
      }
    }
  }

  /* A question counts most, and there is little room. So the field is one line until somebody goes
     there, and what stops the engine stays beside it. */
  @media (width < 760px), (height < 560px) {
    .strip:not(.middle) {
      gap: 6px;
    }

    .goes.brief {
      display: none;
    }

    .brief .going {
      position: static;
      width: auto;
      height: auto;
      clip-path: none;
      color: var(--flab-text-quiet);
      font-size: 12.5px;
    }

    .brief .field {
      flex-direction: row;
      align-items: center;
      padding-block: 2px;
    }

    .brief textarea {
      flex: 1 1 0;
      height: 24px;
      max-height: 24px;
      overflow: hidden;
      white-space: nowrap;
      field-sizing: fixed;
    }

    .brief .row {
      flex: none;
    }

    .brief .send,
    .brief :global(:is(.adds, .add-picture, .tasks)) {
      display: none;
    }
  }

  /* The keyboard of a phone is open. What counts now is the field. */
  @media (height < 480px) {
    .where,
    .hint {
      display: none;
    }
  }
</style>
