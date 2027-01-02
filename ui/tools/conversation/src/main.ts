import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type AgentRow,
  type Conversation,
  connect,
  conversations,
  countWords,
  type Entry,
  mapRows,
  plain,
  type Ref,
  type Run,
  runsFrom,
  type Sending,
  type View,
  visibly,
} from '@forkline/flab-tool'
import { type Lives, lives, oldAfter } from '@forkline/flab-tool/answer'
import { agoOf } from '@forkline/flab-tool/when'
import { writing } from '@forkline/flab-tool/writing'
import { arrivals } from './arriving.ts'
import { begunFrom } from './begun.ts'
import { inTheMiddle, neighbour, showAgent, showAll } from './entries.ts'
import { fileLinks } from './files.ts'
import { finder } from './find.ts'
import { foldings, type Reading } from './folding.ts'
import { gathered } from './gather.ts'
import { withLeftBehind } from './left.ts'
import { make, setText } from './make.ts'
import { turnMarks } from './marks.ts'
import { quotes, type Written } from './passage.ts'
import { onItsWay } from './pending.ts'
import { rememberBreaks } from './piece.ts'
import { isPerson, replies } from './replies.ts'
import { openRun } from './runs.ts'
import { aboutThere, noticesOf } from './words.ts'

const flab = await connect<{
  inputs: { conversation: 'flab/conversation'; product: 'flab/product' }
}>()
/** Where a list of them is beside it, there is none in here. */
const hasList = flab.settings.list !== 'beside'
/** Each one begins with what was wanted last, and what came of it. */
const isShort = flab.settings.shows === 'last'

// Without a conversation: the last ones

const lastOnes = make('section')
lastOnes.id = 'last'
const talks = conversations(lastOnes, {
  label: 'Conversations',
  onSelect: ({ ref }) => void flab.show(ref),
})

// One conversation

const talk = make('div')
talk.id = 'talk'
const head = make('header')
const title = make('h1', 'words')
const about = make('p', 'small quiet')
const notices = make('div')
notices.id = 'notices'
head.append(title, about, notices)

const keep = make('button', '', 'Keep the text of all messages')
keep.type = 'button'
keep.id = 'keep'
const quoteHint = make('span')
quoteHint.append(make('kbd', '', 'q'), ' quote')
const hint = make('p', 'small quiet')
hint.id = 'keys'
hint.append(
  'In the messages: ',
  make('kbd', '', 'n'),
  ' next one, ',
  make('kbd', '', 'p'),
  ' previous one, ',
  quoteHint,
)
const main = make('main')
main.tabIndex = 0
main.setAttribute('aria-label', 'Messages')
main.setAttribute('aria-describedby', hint.id)
const toEnd = make('button', '', 'To the end')
toEnd.type = 'button'
toEnd.id = 'to-end'
toEnd.hidden = true
/**
 * The agents, and those of the runs that were made from the conversation, folded into one line:
 * "7 agents, 3 in a run · 2 work · 1 asks you". Pressing it asks Flab for their map, which gets a
 * panel of its own. With one agent and no run, there is nothing of the line.
 */
const folded = make('button')
folded.id = 'agents'
folded.type = 'button'
folded.hidden = true
/** Whose map the line is about. */
let top: Ref<'flab/agent'> | undefined
let runs: Run[] = []
let runsMissing = false
let lastHead: Conversation | undefined
/** Which answer can still get more. One for each conversation. */
let arriving = arrivals()
/** Runs that have finished don't change, and aren't read again. */
const finished = new Map<string, Run>()
/**
 * A change of any run is told here, also of one that has nothing to do with this conversation, so
 * they are read once a second at most.
 */
const readRuns = gathered(
  1_000,
  async ({ ref, view }: { ref: Ref<'flab/conversation'>; view: View }) => {
    const found = await runsFrom(view, ref.id, finished).catch(() => undefined)
    if (current?.id !== ref.id) return
    runsMissing = !found
    runs = found ?? []
    if (lastHead) showMap(lastHead)
  },
)

const timeOf = (at: string) =>
  new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

/** Where it came from, if it went on from another one. */
let begun: ReturnType<typeof begunFrom> | undefined

/** What its agents started elsewhere. It is only asked for if its record has a start call. */
let there: { id?: string; rows: AgentRow[]; behind?: string } = { rows: [] }

async function readThere({ ref, started_elsewhere }: Conversation, view: View) {
  if (!started_elsewhere?.length) return
  // Without an answer, the line says what it did before.
  const found = await view.list('flab/connection', ref).catch(() => undefined)
  if (!found || current?.id !== ref.id) return
  // What isn't current doesn't look as if it were.
  const behind = found
    .filter(({ at, wait_until, problem }) => at && (wait_until || problem))
    .map(({ title, at }) => `${visibly(title)} as of ${timeOf(at as string)}`)
    .join(', ')
  there = { id: ref.id, rows: found.flatMap(({ agents = [] }) => agents), behind }
  if (lastHead) showMap(lastHead)
}

/** The map was opened from the line, so the keyboard comes back to it. */
let returns = false
folded.onclick = () => {
  returns = true
  if (top) void flab.show(top)
}
// The browser forgets where it was in a tool that had lost the keyboard.
addEventListener('focus', () => {
  if (returns && document.activeElement === document.body) folded.focus({ preventScroll: true })
  returns = false
})
addEventListener('pointerdown', () => {
  returns = false
})
function showAgents(rows: readonly AgentRow[], behind?: string) {
  // Without them, the line says that they are missing, and not that there are none.
  const counted = countWords(rows)
  const words = [counted, counted && behind, runsMissing && 'its runs can’t be read']
    .filter(Boolean)
    .join(' · ')
  folded.hidden = words === ''
  setText(folded, words)
}
/** What the page begins with, where it isn't all of it. */
const pastLine = make('p')
pastLine.id = 'past'
pastLine.hidden = true
const wantedAgo = make('span', 'quiet')
const whole = make('button', '', 'Show all of it')
whole.type = 'button'
pastLine.append(wantedAgo, ' ', whole)
whole.onclick = () => {
  const place = [...inView()][0]
  reading.hold(() => folding?.showAll(), place ? { place } : {})
  // The button is gone.
  main.focus({ preventScroll: true })
}
talk.append(keep, head, pastLine, main, folded, hint, toEnd)
document.body.append(lastOnes, talk)

/** A screen reader has no text of what the browser skips. */
function keepText(isOn: boolean) {
  main.classList.toggle('keeps', isOn)
  keep.setAttribute('aria-pressed', String(isOn))
}
keepText(false)
rememberBreaks(flab.store)
// Without an answer, it stays as it is.
void flab.store.get<boolean>('keep-text').then(
  (isOn) => keepText(isOn === true),
  () => {},
)
keep.onclick = () => {
  const isOn = !main.classList.contains('keeps')
  keepText(isOn)
  // Only for the next visit, so it doesn't matter if Flab can't keep it.
  flab.store.set('keep-text', isOn).catch(() => {})
}

// Staying at the end

let following = true
let lastTop = 0
let lastHeight = 0
/**
 * A conversation whose last turn has ended is opened where that turn begins, if not all of it fits.
 * It stays there until somebody moves, or something new comes.
 */
let isOpening = false
/** Whether that is the place where it is. */
let isAtTurn = false
let folding: ReturnType<typeof withLeftBehind> | undefined
function setFollowing(isOn: boolean) {
  following = isOn
  isOpening = false
  isAtTurn = false
  toEnd.hidden = isOn
}
const isAtEnd = () => main.scrollHeight - main.scrollTop - main.clientHeight < 8
/** What somebody does ends the beginning, wherever they are then. */
function endOpening() {
  if (isAtTurn) setFollowing(isAtEnd())
  isOpening = false
}
for (const type of ['wheel', 'pointerdown', 'keydown'])
  main.addEventListener(type, endOpening, { passive: true })
main.addEventListener(
  'scroll',
  () => {
    const { scrollTop, scrollHeight, clientHeight } = main
    if (isAtTurn) {
      if (Math.abs(scrollTop - lastTop) < 1) return
      endOpening()
    }
    if (scrollHeight - scrollTop - clientHeight < 8) {
      // Nobody did anything yet if the page moved by itself, as when it gets another conversation.
      const isStill = isOpening
      setFollowing(true)
      isOpening = isStill
    }
    // When the part below gets smaller, the browser moves the page too, and nobody scrolled. When it
    // gets larger, the browser moves nothing, so somebody did.
    else if (scrollTop < lastTop && clientHeight <= lastHeight) setFollowing(false)
    lastTop = scrollTop
    lastHeight = clientHeight
  },
  { passive: true },
)
// The scroll event comes a frame later. Until then, new text would pull the page back to the end.
main.addEventListener(
  'wheel',
  ({ deltaY }) => {
    if (deltaY < 0 && main.scrollHeight > main.clientHeight) setFollowing(false)
  },
  { passive: true },
)
/** The entry that somebody was led to, until it is there. */
let wanted: number | undefined
function seek() {
  if (wanted === undefined) return
  const entry = main.querySelector<HTMLElement>(`main > div article[data-n="${wanted}"]`)
  // A page that isn't on the screen can't be scrolled, and comes here again once it is.
  if (!entry || !main.clientHeight) return
  wanted = undefined
  setFollowing(false)
  main.querySelector('article.sought')?.classList.remove('sought')
  entry.classList.add('sought')
  folding?.reveal(entry)
  openRun(entry)
  // One that is higher than the page shows its beginning.
  const show = () =>
    entry.scrollIntoView({ block: entry.offsetHeight < main.clientHeight ? 'center' : 'start' })
  show()
  // What was skipped above it gets its real height only now.
  requestAnimationFrame(show)
}
/** Where the last turn begins, if it has ended and not all of it can be seen at the end. */
function topOfTurn() {
  const last = isOpening ? folding?.last() : undefined
  if (!last) return
  const from = main.getBoundingClientRect().top - main.scrollTop
  const top = last.first.getBoundingClientRect().top - from - 8
  if (main.scrollHeight - top <= main.clientHeight) return
  // A very long message leaves room for the beginning of its answer.
  const answer = (last.answer?.getBoundingClientRect().top ?? 0) - from
  return Math.max(top, answer - main.clientHeight * 0.6)
}
function stay() {
  turns.look()
  seek()
  const top = topOfTurn()
  isAtTurn = top !== undefined
  if (top !== undefined) {
    main.scrollTop = top
    lastTop = main.scrollTop
    lastHeight = main.clientHeight
    toEnd.hidden = isAtEnd()
    return
  }
  if (following) {
    main.scrollTop = main.scrollHeight
    // As it is now. Somebody can go up before the browser says that the page moved, and next to
    // another height that wouldn't look like it.
    lastTop = main.scrollTop
    lastHeight = main.clientHeight
  }
  // At the very top, the browser doesn't keep the place when older ones come.
  // What is known is enough: asking would make it lay out everything with each new word.
  else if (lastTop < 1) main.scrollTop = 1
}
/** The entries in view, from above. */
function inView() {
  const { left, top, width, height } = main.getBoundingClientRect()
  const found = new Set<HTMLElement>()
  for (let y = 4; y < height; y += 16) {
    // A message stands at the right and a step at the left, and a line of text in the middle.
    for (const x of [0.5, 0.25, 0.75]) {
      const at = document.elementFromPoint(left + width * x, top + y)
      // Not those of another agent, which are in its line.
      const all = at?.closest('main > div > .box > article')
      if (all) found.add(all as HTMLElement)
    }
  }
  return found
}
const reading: Reading = {
  goesOn: () => arriving.goesOn(),
  hold(change, { goes, place }) {
    const seen = place ? [place] : [...inView()].filter((one) => !goes?.has(one))
    // At the end, that is the newest thing, and the first one otherwise.
    const kept = following && !place ? seen.at(-1) : seen[0]
    const before = kept?.getBoundingClientRect().top ?? 0
    change()
    if (kept) {
      // With nothing more above that could come down, the page stays at its top, and the answer goes up.
      main.scrollTop += kept.getBoundingClientRect().top - before
    }
    lastTop = main.scrollTop
    lastHeight = main.clientHeight
    if (place) setFollowing(isAtEnd())
  },
  isReading(elements) {
    const now = document.activeElement
    for (const one of elements) {
      if (one.contains(now) || one.querySelector('details[open]')) return true
    }
    return !following && [...inView()].some((one) => elements.has(one))
  },
}
/** The messages of the person that this page knew to wait. Missing until it knows the conversation. */
let waited: Set<string> | undefined
/** Who sends something wants to see it and the answer, wherever they were reading. */
function sent() {
  setFollowing(true)
  stay()
}
/** One that was sent at the field below brought the end already. Who goes up after that reads on. */
let isBrought = false
/** One that waits for its turn brings the end when it is sent, and not again when it is its turn. */
function hearWaiting({ waiting = [] }: Conversation) {
  const mine = waiting.filter(({ by }) => isPerson(by)).map(({ id }) => id)
  const isNew = waited && mine.some((id) => !waited?.has(id))
  waited = new Set([...(waited ?? []), ...mine])
  if (isNew) {
    pending.clear()
    if (!isBrought) sent()
    isBrought = false
  }
}
toEnd.onclick = () => {
  setFollowing(true)
  stay()
  main.focus({ preventScroll: true })
}
// The part below gets larger when an agent asks something, and a line can open.
new ResizeObserver(stay).observe(main)

// From message to message

main.addEventListener('keydown', (event) => {
  if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
  if (event.key !== 'n' && event.key !== 'p') return
  // What is written into a form of an answer.
  if (document.activeElement?.matches('input, textarea, select')) return
  const now = document.activeElement?.closest<HTMLElement>('article')
  const next = now ? neighbour(now, event.key === 'n' ? 1 : -1) : inTheMiddle(main)
  if (!next) return
  event.preventDefault()
  setFollowing(false)
  // A line of steps is there to be pressed.
  const press = next.querySelector<HTMLElement>(':scope:is(.fold, .run) > button') ?? next
  // What was selected belongs to the one before.
  getSelection()?.removeAllRanges()
  press.focus({ preventScroll: true })
  next.scrollIntoView({ block: 'nearest' })
})

/** What a press does something with, or what takes keys. */
const pressed = 'a, button, input, textarea, select, label, summary, audio, video, [role="button"]'
/** A browser selects a word at the second press only in a page that has the keyboard already. */
const secondPress = 400
let goesOn: ReturnType<typeof setTimeout> | undefined
// Flab's field has the next letter, and no key has to be told to it. What was selected is for copying.
addEventListener('click', ({ target, button, detail, defaultPrevented }) => {
  if (defaultPrevented || button !== 0 || detail === 0) return
  if (target instanceof Element && target.closest(pressed)) return
  const place = document.activeElement
  clearTimeout(goesOn)
  goesOn = setTimeout(() => {
    const isThere = document.hasFocus() && document.activeElement === place
    if (isThere && (getSelection()?.isCollapsed ?? true)) flab.goOn()
  }, secondPress)
})
addEventListener('pointerdown', () => clearTimeout(goesOn))

// Finding words, and putting a passage at the field

const find = finder({
  talk,
  main,
  folding: () => folding,
  inside: async (agent, before) => {
    if (!current || !lastView) throw new Error('Nothing is shown.')
    return lastView.entries(current, {
      agent,
      limit: 200,
      ...(before !== undefined && { before }),
    })
  },
  stand: () => setFollowing(false),
  inView,
  done: () => flab.goOn(),
  leave() {
    const wasFollowing = following
    const place = [...inView()][0]
    const before = place?.getBoundingClientRect().top ?? 0
    return () => {
      if (wasFollowing || !place?.isConnected) {
        setFollowing(wasFollowing)
        return stay()
      }
      const back = () => {
        main.scrollTop += place.getBoundingClientRect().top - before
        lastTop = main.scrollTop
      }
      back()
      // What was skipped above it gets its real height only now.
      requestAnimationFrame(back)
    }
  },
})
flab.onFind(find.begin)
const passages = quotes(talk, main)
/** Comments on passages that aren't at the field yet. */
const unsent = writing<Written>(flab.store, 'writes')
/** Also an entry that isn't read yet: then it goes there when it comes. */
function goTo(n: number) {
  wanted = n
  setFollowing(false)
  seek()
}
flab.onGo(goTo)
const turns = turnMarks(main, goTo)
talk.append(turns.element)

// Not with `:has()`, because the browser would look at it again with each new word.
const showKeys = () => {
  hint.classList.toggle('shown', main.contains(document.querySelector(':focus-visible')))
}
main.addEventListener('focusin', showKeys)
main.addEventListener('focusout', () => setTimeout(showKeys))

// What is shown

let current: Ref<'flab/conversation'> | null = null
/** What was read last with it. */
let lastView: View | undefined
let isKnown = false
let showing: AbortController | undefined
let products: { ref: Ref<'flab/product'> | null; view: View } | undefined

/** What was read last with no input, for the blocks that ask. A change asks them again. */
let asking: View | undefined
let blocks: Lives | undefined
/** The steps that say something that is only in the conversation, such as the title of a tool. */
const hearHead = new Set<(now: Conversation) => void>()
/** The names of files in the answers, which lead to their change. */
let links: ReturnType<typeof fileLinks> | undefined
/** When the change was read last, which is once for each turn and once at its end. */
let changedIn: string | undefined

/** The conversation that the person began just now, before the input points at it. */
let begunHere: string | undefined
// They follow it, also if its turn ended before a slow page read it.
flab.onSent((id) => {
  if (current?.id === id) sent()
  else begunHere = id
})

/** What is on its way to the conversation that it says. */
let sending: Sending | null = null
const pending = onItsWay(main)
function showPending() {
  const isHere = sending !== null && sending.conversation === (current?.id ?? null)
  // The first one of a new conversation is there before the conversation is.
  talk.hidden = current === null && !isHere
  lastOnes.hidden = current !== null || isHere || !hasList
  if (sending && isHere) pending.show(sending)
  else pending.clear()
}
flab.onSending((message) => {
  const isNext = message !== null && message.at !== sending?.at
  sending = message
  if (current === undefined) return
  showPending()
  if (!isNext) return
  isBrought = true
  sent()
})

// With a conversation that is known already, this calls `begin` at once: all that it sets is above.
flab.watch('conversation', (ref, view) => {
  isKnown = true
  current = ref
  lastView = view
  lastOnes.hidden = ref !== null || !hasList
  talk.hidden = ref === null
  if (!ref) {
    showing?.abort()
    showing = undefined
    find.reset()
    passages.show(undefined, goTo)
    main.replaceChildren()
    showPending()
    void loadList()
    return
  }
  // Another one, or another place in this one, which ends what was followed. An update leads nowhere:
  // the person may have gone on since they were led to the place.
  if (!view.isUpdate) {
    begin(ref, view)
    wanted = ref.at
    if (wanted !== undefined) setFollowing(false)
  }
  void loadHead(ref, view)
})
flab.watch((_, view) => {
  asking = view
  if (view.isUpdate) blocks?.changed()
})

/** Answers that came after this one in the conversation itself, not those of another agent. */
function isOld(element: Element) {
  const all = [...main.querySelectorAll('article.answer')].filter(
    (one) => !one.parentElement?.closest('article'),
  )
  const at = all.indexOf(element.closest('article.answer') as Element)
  return at >= 0 && all.length - 1 - at >= oldAfter
}

flab.watch('product', (ref, view) => {
  products = { ref, view }
  if (isKnown && !current) void loadList()
})

function begin(ref: Ref<'flab/conversation'>, view: View) {
  showing?.abort()
  showing = new AbortController()
  const { signal } = showing
  blocks?.stop()
  find.reset()
  const own = lives({
    // Set as soon as the tool starts.
    ask: (query) => (asking as View).query(query),
    isOld,
    async keep(title, query, show) {
      const values = { title, query: JSON.stringify(query), show: JSON.stringify(show) }
      const answer = await flab.request('flab/panel.make', ref, values)
      return answer.result === 'done' || answer.result === 'declined' ? undefined : answer.reason
    },
  })
  blocks = own
  main.replaceChildren()
  showPending()
  readRuns.stop()
  lastHead = undefined
  hearHead.clear()
  runsMissing = false
  runs = []
  top = undefined
  showAgents([])
  title.textContent = ''
  about.textContent = ''
  notices.replaceChildren()
  setFollowing(true)
  isOpening = ref.id !== begunHere
  begunHere = undefined
  waited = undefined
  isBrought = false
  arriving = arrivals()
  pastLine.hidden = true
  const short = {
    isShort,
    onPast(isThere: boolean, at = '') {
      pastLine.hidden = !isThere
      const ago = agoOf(Date.parse(at) || 0, Date.now())
      setText(wantedAgo, / (min|h)$/.test(ago) ? `You wanted this ${ago} ago.` : '')
    },
  }
  const undo = (back: string) => flab.request('flab/conversation.back', ref, { undo: back })
  folding = withLeftBehind(foldings(reading, short), reading, undo)
  begun = begunFrom(
    (from) => view.read(from),
    (from) => void flab.show(from),
  )
  /** What the last press put into the field, which the next one may take the place of. */
  const putKey = `put ${ref.connection} ${ref.id}`
  let put: string | undefined
  // Also after a reload, as long as the field still has it.
  const kept = flab.store.get(putKey).then(
    (text) => {
      put ??= typeof text === 'string' ? text : undefined
    },
    () => {},
  )
  links = fileLinks(main, (file) => void flab.show({ ...ref, file }))
  changedIn = undefined
  const uses = {
    arrivals: arriving,
    files: links,
    replies,
    asking: {
      async put(text: string) {
        await kept
        const values = { text, ...(put !== undefined && { instead: put }) }
        const answer = await flab.request('flab/conversation.draft', ref, values)
        if (answer.result === 'done') {
          put = text
          // Without it, a press after a reload only goes into an empty field.
          void flab.store.set(putKey, text).catch(() => {})
        }
        return answer
      },
    },
    live: own,
    view,
    picture: (id: string) => view.picture(ref, id),
    signal,
    elsewhere: ref.connection !== 'local',
    keep: ref.connection === 'local' ? keepDecision : undefined,
    goes:
      ref.connection === 'local'
        ? {
            back: (values: { before: string; text: string }) =>
              flab.request('flab/conversation.back', ref, values),
            aside: (values: { before: string; text: string }) =>
              flab.request('flab/conversation.aside', ref, values),
          }
        : undefined,
    open: (address: string) => void flab.open(address),
    stop:
      ref.connection === 'local'
        ? (agent: string) => flab.request('flab/conversation.stop_agent', ref, { agent })
        : undefined,
    head(hear: (now: Conversation) => void) {
      hearHead.add(hear)
      if (lastHead) hear(lastHead)
    },
    agent: (place: HTMLElement, id: string, inside: AbortSignal) =>
      void showAgent(place, ref, id, uses, AbortSignal.any([signal, inside])),
  }
  const came = (entry: Entry) => {
    pending.sees(entry, true)
    // Whoever reads the last answer goes on reading it.
    if (isAtTurn) setFollowing(isAtEnd())
    isOpening = false
    if (entry.type === 'message' && isPerson(entry.by) && !waited?.has(entry.id)) sent()
  }
  const read = (entry: Entry) => pending.sees(entry, false)
  // One that goes on elsewhere has no field here.
  quoteHint.hidden = ref.connection !== 'local'
  passages.show(
    ref.connection !== 'local'
      ? undefined
      : {
          async put(values) {
            const answer = await flab.request('flab/conversation.comment', ref, values)
            if (answer.result === 'done') return
            return answer.result === 'refused' ? answer.reason : 'It didn’t work.'
          },
          written: () => unsent.get(ref.id),
          keep: (written) => unsent.set(ref.id, written),
        },
    goTo,
  )
  showAll(main, ref, uses, signal, stay, came, read, folding, begun.element, pending.place).catch(
    (error: Error) => {
      if (signal.aborted) return
      main.setAttribute('aria-busy', 'false')
      main.append(make('p', 'problem', `The messages can’t be read. ${error.message}`))
    },
  )
}

/** Flab's form for a new decision of the product, which only the person commits. */
async function keepDecision(question: string, options: string[], answer: string) {
  const id = `+${lastHead?.product ?? ''}`
  const target = { connection: 'local', kind: 'flab/note' as const, id }
  const result = await flab.request('flab/note.edit', target, {
    title: question.slice(0, 120),
    question: question.slice(0, 1_000),
    options: options.join('\n'),
    answer,
  })
  if (result.result === 'refused') {
    notices.replaceChildren(make('p', 'problem', `That didn’t happen. ${result.reason}`))
  }
}

async function loadHead(ref: Ref<'flab/conversation'>, view: View) {
  try {
    const now = await view.read(ref)
    showHead(now)
    // The runs come after, so that nobody waits for them to read.
    readRuns.ask({ ref, view })
    void readThere(now, view)
    void readChange(now, view)
  } catch (error) {
    notices.replaceChildren(
      make('p', 'problem', `This conversation can’t be read. ${(error as Error).message}`),
    )
  }
}

async function readChange({ ref, turns, state }: Conversation, view: View) {
  const isBusy = state === 'working' || state === 'asking'
  const now = `${turns} ${isBusy}`
  if (ref.connection !== 'local' || now === changedIn) return
  changedIn = now
  const mine = links
  // The tree of a turn can come a moment after it ended, and what it changed only with it.
  for (const seconds of [0, 1, 2, 4, 8]) {
    if (seconds > 0) await new Promise((done) => setTimeout(done, seconds * 1_000))
    if (mine !== links || now !== changedIn) return
    // Without an answer, the names are only names.
    const changes = await view.changes(ref).catch(() => undefined)
    if (mine !== links || !changes) return
    if (changes.files.length > 0) mine?.know(changes.files.map(({ path }) => path))
    if (isBusy || !changes.behind) return
  }
}

function showHead(now: Conversation) {
  lastHead = now
  hearWaiting(now)
  for (const hear of hearHead) hear(now)
  // What a service lists is whole, or was cut there. Nothing of it still arrives.
  const goes = now.ref.connection === 'local' && (now.state === 'working' || now.state === 'asking')
  arriving.head(goes, now.turn)
  // What ends while somebody looks is read at the end, where it came.
  if (goes) isOpening = false
  folding?.hear()
  folding?.tell(now)
  begun?.hear(now)
  // An answer that nothing more comes to can be drawn in another way, and get longer.
  if (following) stay()
  const { unsure = [] } = now
  setText(title, plain(now.title))
  showMap(now)
  talk.classList.toggle('there', now.there !== undefined)
  // Flab says the rest around the tool: its title above, and what it does now at the field.
  setText(about, now.there ? aboutThere(now) : '')
  const words = noticesOf(now)
  if (now.backs?.at(-1)?.state === 'going') words.push('It goes back, and puts the files back.')
  if (unsure.length > 0)
    words.push('Nobody knows whether your last message arrived. Look before you send it again.')
  const old = [...notices.children].map(({ textContent }) => textContent)
  // The same words stay as they are, so that nobody loses what they selected.
  if (JSON.stringify(old) === JSON.stringify(words)) return
  notices.replaceChildren(...words.map((notice) => make('p', 'notice small', notice)))
}

function showMap({ ref, agents = [] }: Conversation) {
  const elsewhere = there.id === ref.id ? there.rows : []
  const rows = [...mapRows(agents, ref, runs), ...elsewhere]
  const [first] = rows
  // With runs only, the map still begins at the agent that you talk to.
  top =
    agents[0]?.ref ??
    (first && { connection: ref.connection, kind: 'flab/agent', id: `${ref.id}/main` })
  showAgents(rows, there.id === ref.id ? there.behind : undefined)
}

async function loadList() {
  if (!products || !hasList) return
  const { ref: product, view } = products
  try {
    const all = await view.list('flab/conversation')
    // Those of other products only if somebody has to answer, so that nobody overlooks them.
    const mine = all.filter(
      (one) => !product || !one.product || one.state === 'asking' || one.product === product.id,
    )
    talks.change({ product: product?.id })
    talks.show(mine)
  } catch (error) {
    talks.fail(`The conversations can’t be read. ${(error as Error).message}`, '', loadList)
  }
}
