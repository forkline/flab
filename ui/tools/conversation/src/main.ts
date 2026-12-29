import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type AgentRow,
  type Conversation,
  type ConversationSummary,
  connect,
  countWords,
  format,
  list,
  mapRows,
  plain,
  type Ref,
  type Run,
  runsFrom,
  type Tone,
  type View,
  visibly,
} from '@forkline/flab-tool'
import { type Lives, lives, oldAfter } from '@forkline/flab-tool/answer'
import { arrivals } from './arriving.ts'
import { inTheMiddle, neighbour, showAgent, showAll } from './entries.ts'
import { gathered } from './gather.ts'
import { make, setText } from './make.ts'
import { replies } from './replies.ts'
import { aboutThere, noticesOf, stateOf } from './words.ts'

const flab = await connect<{
  inputs: { conversation: 'flab/conversation'; product: 'flab/product' }
}>()

// Without a conversation: the last ones

const tones: Record<string, Tone> = {
  'Asks you': 'attention',
  Works: 'running',
  Interrupted: 'attention',
  'Your turn': 'quiet',
  'Can’t be read': 'bad',
}
const urgent = Object.keys(tones)

interface Row {
  id: string
  ref: Ref<'flab/conversation'>
  title: string
  note: string
  state: string
}

const lastOnes = make('section')
lastOnes.id = 'last'
const talks = list<Row>(lastOnes, {
  label: 'Conversations',
  tones,
  empty: 'No conversations yet. Write the first message below, and one begins.',
  onSelect: ({ ref }) => void flab.show(ref),
})

// One conversation

const talk = make('div')
talk.id = 'talk'
const head = make('header')
const title = make('h1')
const about = make('p', 'small quiet')
const notices = make('div')
notices.id = 'notices'
head.append(title, about, notices)

const keep = make('button', '', 'Keep the text of all messages')
keep.type = 'button'
keep.id = 'keep'
const hint = make('p', 'small quiet')
hint.id = 'keys'
hint.append(
  'In the messages: ',
  make('kbd', '', 'n'),
  ' next one, ',
  make('kbd', '', 'p'),
  ' previous one',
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
talk.append(keep, head, main, folded, hint, toEnd)
document.body.append(lastOnes, talk)

/** A screen reader has no text of what the browser skips. */
function keepText(isOn: boolean) {
  main.classList.toggle('keeps', isOn)
  keep.setAttribute('aria-pressed', String(isOn))
}
keepText(false)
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
function setFollowing(isOn: boolean) {
  following = isOn
  toEnd.hidden = isOn
}
main.addEventListener(
  'scroll',
  () => {
    const { scrollTop, scrollHeight, clientHeight } = main
    if (scrollHeight - scrollTop - clientHeight < 8) setFollowing(true)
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
  if (!entry) return
  wanted = undefined
  setFollowing(false)
  main.querySelector('article.sought')?.classList.remove('sought')
  entry.classList.add('sought')
  // One that is higher than the page shows its beginning.
  const show = () =>
    entry.scrollIntoView({ block: entry.offsetHeight < main.clientHeight ? 'center' : 'start' })
  show()
  // What was skipped above it gets its real height only now.
  requestAnimationFrame(show)
}
function stay() {
  seek()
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
  next.focus({ preventScroll: true })
  next.scrollIntoView({ block: 'nearest' })
})

// Not with `:has()`, because the browser would look at it again with each new word.
const showKeys = () => {
  hint.classList.toggle('shown', main.contains(document.querySelector(':focus-visible')))
}
main.addEventListener('focusin', showKeys)
main.addEventListener('focusout', () => setTimeout(showKeys))

// What is shown

let current: Ref<'flab/conversation'> | null = null
let isKnown = false
let showing: AbortController | undefined
let products: { ref: Ref<'flab/product'> | null; view: View } | undefined

flab.watch('conversation', (ref, view) => {
  const isOther = !isKnown || ref?.id !== current?.id || ref?.connection !== current?.connection
  isKnown = true
  current = ref
  lastOnes.hidden = ref !== null
  talk.hidden = ref === null
  if (!ref) {
    showing?.abort()
    showing = undefined
    main.replaceChildren()
    void loadList()
    return
  }
  if (isOther) begin(ref, view)
  wanted = ref.at
  if (wanted !== undefined) {
    setFollowing(false)
    seek()
  }
  void loadHead(ref, view)
})
/** What was read last with no input, for the blocks that ask. A change asks them again. */
let asking: View | undefined
let blocks: Lives | undefined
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
  readRuns.stop()
  lastHead = undefined
  runsMissing = false
  runs = []
  top = undefined
  showAgents([])
  title.textContent = ''
  about.textContent = ''
  notices.replaceChildren()
  setFollowing(true)
  arriving = arrivals()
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
  const uses = {
    arrivals: arriving,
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
    elsewhere: ref.connection !== 'local',
    keep: ref.connection === 'local' ? keepDecision : undefined,
    open: (address: string) => void flab.open(address),
    agent: (place: HTMLElement, id: string, inside: AbortSignal) =>
      void showAgent(place, ref, id, uses, AbortSignal.any([signal, inside])),
  }
  showAll(main, ref, uses, signal, { isAtEnd: () => following, stay }).catch((error: Error) => {
    if (signal.aborted) return
    main.setAttribute('aria-busy', 'false')
    main.append(make('p', 'problem', `The messages can’t be read. ${error.message}`))
  })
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
  } catch (error) {
    notices.replaceChildren(
      make('p', 'problem', `This conversation can’t be read. ${(error as Error).message}`),
    )
  }
}

function showHead(now: Conversation) {
  lastHead = now
  // What a service lists is whole, or was cut there. Nothing of it still arrives.
  const goes = now.ref.connection === 'local' && (now.state === 'working' || now.state === 'asking')
  arriving.head(goes, now.turn)
  const { product, model, usage, unsure = [] } = now
  setText(title, plain(now.title))
  showMap(now)
  const used = usage.tokens && `${format(usage.tokens.total, { format: 'compact' })} tokens`
  talk.classList.toggle('there', now.there !== undefined)
  setText(
    about,
    now.there
      ? aboutThere(now)
      : [stateOf(now), product && plain(product), model && plain(model), used, moneyOf(now)]
          .filter(Boolean)
          .join(' · '),
  )
  const words = noticesOf(now)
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

const moneyOf = ({ usage: { cost } }: Conversation) => cost && format(cost)

async function loadList() {
  if (!products) return
  const { ref: product, view } = products
  try {
    const all = await view.list('flab/conversation')
    const mine = product ? await view.list('flab/conversation', product) : []
    // Those of other products only if somebody has to answer, so that nobody overlooks them.
    const others = all.filter(
      (one) => !product || !one.product || one.state === 'asking' || one.product === product.id,
    )
    const each = new Map([...mine, ...others].map((one) => [one.ref.id, one]))
    talks.show([...each.values()].toSorted(byUrgency).map((one) => rowOf(one, product?.id)))
  } catch (error) {
    talks.fail(`The conversations can’t be read. ${(error as Error).message}`, '', loadList)
  }
}

const changedAt = ({ changed, started }: ConversationSummary) =>
  Date.parse(changed ?? started ?? '') || 0

/** Those that ask something first, and then the newest. */
const byUrgency = (a: ConversationSummary, b: ConversationSummary) =>
  Number(b.state === 'asking') - Number(a.state === 'asking') || changedAt(b) - changedAt(a)

function rowOf(one: ConversationSummary, product: string | undefined): Row {
  const at = changedAt(one)
  const note = [
    one.product !== product && one.product && plain(one.product),
    at > 0 && format(at, { format: Date.now() - at < 72_000_000 ? 'time' : 'date' }),
    one.folder && 'in your own folder',
    one.makes && 'makes a tool',
  ]
  const state = stateOf(one)
  return {
    id: one.ref.id,
    ref: one.ref,
    title: plain(one.title),
    note: note.filter(Boolean).join(' · '),
    state: urgent.includes(state) ? state : '',
  }
}
