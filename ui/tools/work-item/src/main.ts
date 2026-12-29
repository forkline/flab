import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type Actions,
  type ConversationSummary,
  connect,
  list,
  type Product,
  type ProductNoteSummary,
  type Ref,
  type RunSummary,
  readWhen,
  text,
  type View,
  visibly,
  type Work,
  type WorkChange,
} from '@forkline/flab-tool'
import { around } from './around.ts'
import { drafts } from './drafts.ts'
import { edit, type News } from './edit.ts'
import { type Looked, look, notesParts, type Shown } from './notes.ts'
import { by, changes, time, waiting } from './words.ts'

const flab = await connect<{ inputs: { work: 'flab/work' } }>()

const written = drafts(flab.store)

/** What is on the screen. */
let shown: {
  work: Work
  runs: RunSummary[]
  productNotes: ProductNoteSummary[]
  products: Product[]
  history: WorkChange[]
  above: Work | undefined
  below: Work[]
  talks: ConversationSummary[]
  all: Work[]
  notes: Shown['notes']
  older: Shown['older']
  unread: string | undefined
  looked: Looked | undefined
  /** Of it and of those below it. */
  runsBelow: RunSummary[]
}
/** The conversation that added the item, if it works on another one. */
let madeBy: ConversationSummary | undefined
/** Whether the panel is on the screen. Nobody has looked at what isn't. */
let isSeen = false
let isEditing = false
/** The item for which it was decided whether its form is open. */
let opened: string | undefined
/** Those who were refused, and want to know what was changed. */
let waiters: (Refused & { hear(news: News): void })[] = []

/** A change of these fields was refused, because one of them changed after `revision`. */
interface Refused {
  id: string
  revision: number
  fields: string[]
  /** The revision that it was refused against. */
  refusedAt: number
}

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, words = '', className = '') => {
  const element = document.createElement(tag)
  element.textContent = words
  element.className = className
  return element
}
const button = (words: string, onclick: () => unknown) => {
  const element = make('button', words)
  element.type = 'button'
  element.onclick = onclick
  return element
}

const message = make('p', '', 'quiet')
message.setAttribute('role', 'status')
const item = make('article')
item.id = 'item'
document.body.append(message, item)

const title = make('h2', '', 'panel-title')
const state = make('span', 'Closed', 'label')
const made = make('p', '', 'small quiet')
const source = make('p', '', 'small')
const header = make('header')
header.append(title, state, made, source)

const problems = make('div', '', 'notice')
const suggestion = make('div', '', 'notice good')
/** Why something that the person pressed didn't happen. */
const failure = make('div', '', 'notice')
failure.setAttribute('role', 'alert')
const away = make('div', '', 'notice')
away.append(
  make('p', 'You didn’t save what you wrote.'),
  button('Get it back', () => {
    written.getBack(shown.work.ref.id)
    isEditing = true
    draw()
  }),
)

const change = button('Change', () => {
  isEditing = true
  draw()
})
const buttons = make('div', '', 'buttons')
const facts = make('dl')
facts.id = 'facts'
const form = make('div')
const body = make('div')
const words = text(body, { label: 'What is to be done', onLink: (address) => flab.open(address) })
const runsPart = make('section')
runsPart.append(make('h3', 'Runs'))
const runs = list<RunSummary & { id: string; note: string; now: string }>(runsPart, {
  label: 'Runs of this work item',
  state: 'now',
  empty: 'No runs yet.',
  onSelect: ({ ref }) => void flab.show(ref),
})
const others = around({
  show: (ref) => void flab.show(ref),
  open: (address) => void flab.open(address),
  addBelow: () => flab.newWork(shown.work.ref),
  changeLinks: () => void ask('flab/work.link', shown.work.ref),
  changeAttached: () => void ask('flab/work.attach', shown.work.ref),
  start: () => void ask('flab/conversation.start', shown.work.ref),
})
const noted = notesParts({
  show: (ref) => void flab.show(ref),
  form: (show) => void askNotes(show),
})
const past = make('details')
past.id = 'history'
const pastTitle = make('summary')
const pastList = make('ol')
past.append(pastTitle, pastList)
header.append(others.above)
item.append(
  header,
  noted.news,
  problems,
  suggestion,
  failure,
  away,
  buttons,
  facts,
  form,
  body,
  noted.notes,
  others.element,
  runsPart,
  past,
)

function say(words: string) {
  message.textContent = words
  message.hidden = !words
  item.hidden = words !== ''
}

/** The last one, so that a late answer about the list doesn't replace what is shown by then. */
let latest: View

/** An empty list has nothing to choose from. */
async function sayNone(view: View) {
  const all = await view.list('flab/work').catch(() => undefined)
  if (view !== latest) return
  say(
    all?.length === 0
      ? 'No work items yet. Press Ctrl+I to write down the first one.'
      : 'Choose a work item in the list, or press Ctrl+I to write down a new one.',
  )
}

flab.watch('work', (ref, view) => {
  latest = view
  if (!ref) return void sayNone(view)
  if (!view.isUpdate) {
    say('Loading…')
    failure.hidden = true
    isEditing = false
    opened = undefined
    form.replaceChildren()
    past.open = false
  }
  void load(ref, view)
})

async function load(ref: Ref<'flab/work'>, view: View) {
  try {
    const [work, runsOfIt, products, history, below, talks, all, productNotes] = await Promise.all([
      view.read(ref),
      view.list('flab/run', ref),
      view.list('flab/product'),
      view.history(ref),
      view.list('flab/work', ref),
      view.list('flab/conversation', ref),
      view.list('flab/work'),
      // Without a Flab repository there are none.
      view.list('flab/note').catch(() => []),
      written.recall(ref.id),
    ])
    const above = work.part_of ? await view.read({ ...ref, id: work.part_of }) : undefined
    const noted = await readNotes(view, ref, work)
    // The conversation that added it works on the goal above, not on this one.
    const adder = addedBy(work)
    if (adder && !talks.some((one) => one.ref.id === adder)) {
      const theirs: Ref<'flab/conversation'> = { ...ref, kind: 'flab/conversation', id: adder }
      madeBy = await view.read(theirs).catch(() => undefined)
    } else madeBy = undefined
    shown = {
      work,
      runs: runsOfIt,
      products,
      history,
      above,
      below,
      talks,
      all,
      productNotes,
      ...noted,
    }
    // What somebody wrote and didn't save is still there when they come back.
    if (opened !== ref.id) isEditing = written.isUnsaved(ref.id)
    opened = ref.id
    say('')
    draw()
    waiters = waiters.filter(({ hear, ...refused }) => {
      const news = newsFor(refused)
      if (news) hear(news)
      return !news
    })
  } catch (error) {
    say(`This work item can’t be read. ${(error as Error).message}`)
  }
}

/** What only a goal has, so that nothing is asked for anything else. */
async function readNotes(view: View, ref: Ref<'flab/work'>, work: Work) {
  const none = { notes: undefined, older: [], looked: undefined, runsBelow: [], unread: undefined }
  if (!work.below && !work.notes) return none
  let unread: string | undefined
  const [notes, kept, runs] = await Promise.all([
    view.notes(ref).catch((error: Error) => {
      unread = error.message
      return undefined
    }),
    flab.store.get<Looked>(`looked:${ref.id}`).catch(() => undefined),
    view.list('flab/run'),
  ])
  const before = looked.get(ref.id) ?? kept ?? undefined
  // Further back, until what was seen is there. A few times at most.
  const older: Shown['older'] = []
  let more = notes?.more
  const since = notes ? look(before, notes.revision).since.revision : 0
  for (let times = 0; notes && more && times < 3; times++) {
    const last = (older.at(-1) ?? notes.versions?.at(-1))?.revision
    if (last === undefined || last <= since) break
    const next = await view.notes(ref, last)
    older.push(...(next.versions ?? []))
    more = next.more
  }
  const ids = new Set([ref.id, ...(await view.list('flab/work', ref)).map((one) => one.ref.id)])
  return {
    unread,
    notes: notes && { ...notes, more },
    older,
    looked: before,
    runsBelow: runs.filter((run) => run.work && ids.has(run.work.id)),
  }
}

/** What was kept here last, because the store answers later. */
const looked = new Map<string, Looked>()

/** Keeps that the person saw it, and gives back what was new to them. */
function see() {
  const { work, notes } = shown
  if (!notes) return undefined
  const id = work.ref.id
  const next = look(shown.looked, notes.revision)
  if (isSeen && !isEditing) {
    const before = shown.looked
    // Only when there is something to keep, and not at each small change on the screen.
    if (
      !before ||
      before.day !== next.day ||
      before.seen.revision !== next.seen.revision ||
      next.seen.at - before.seen.at > 60_000
    ) {
      shown.looked = next
      looked.set(id, next)
      void flab.store.set(`looked:${id}`, next).catch(() => {})
    }
  }
  return next
}

new IntersectionObserver((entries) => {
  isSeen = entries.at(-1)?.isIntersecting ?? false
  if (isSeen && opened) draw()
}).observe(document.body)

/**
 * The refusal can be here before the news about what was changed, or between the news of two
 * changes. So nothing is said until the item and its history are at the revision that it was refused
 * against. Then the newest of both counts.
 */
function newsFor({ id, revision, fields, refusedAt }: Refused): News | undefined {
  const { work, history } = shown
  if (work.ref.id !== id || work.revision < refusedAt) return
  // The history is read by itself. A line that can't be read is a problem, and it leaves that out.
  if ((history.at(-1)?.revision ?? 0) < work.revision && work.problems.length === 0) return
  const since = history.filter((one) => one.revision > revision && one.revision <= work.revision)
  return { work, changed: fields.filter((name) => since.some((one) => name in one.fields)) }
}

const after = (refused: Refused) =>
  new Promise<News>((hear) => {
    const news = newsFor(refused)
    if (news) hear(news)
    else waiters.push({ ...refused, hear })
  })

function draw() {
  const { work } = shown
  const isOpen = work.state === 'open'
  title.textContent = work.title
  // Nearly all that somebody looks at are open, so that needs no word.
  state.hidden = isOpen
  drawMade(work)
  drawSource(work)
  problems.hidden = work.problems.length === 0
  problems.textContent = work.problems.join('. ')
  drawSuggestion()
  away.hidden = isEditing || !written.isAway(work.ref.id)

  buttons.hidden = isEditing
  const start = button('Start a run', () => ask('flab/run.start', work.ref))
  const close = isOpen
    ? button('Close it', () => ask('flab/work.close', work.ref))
    : button('Open again', () => ask('flab/work.reopen', work.ref))
  // Replacing the button under somebody's finger would take the keyboard away.
  const wanted = isOpen ? [start, change, close] : [close, change]
  const same = [...buttons.children].map((old) => old.textContent).join()
  if (same !== wanted.map((one) => one.textContent).join()) {
    const hadKeyboard = buttons.contains(document.activeElement)
    buttons.replaceChildren(...wanted)
    if (hadKeyboard) wanted.at(-1)?.focus()
  } else {
    wanted.forEach((one, at) => {
      const old = buttons.children[at] as HTMLButtonElement
      if (old !== one) old.onclick = one.onclick
    })
  }

  drawFacts(work)
  facts.hidden = isEditing || !facts.hasChildNodes()
  // Its first line is the title, which is there already.
  const text = work.text.trim()
  const more = text.startsWith(work.title) ? text.slice(work.title.length) : text
  body.hidden = isEditing || !more.trim()
  if (!body.hidden) words.show(more)
  drawForm()
  others.draw(shown)
  noted.news.hidden = noted.notes.hidden = isEditing
  if (!isEditing) {
    noted.draw({ ...shown, looked: see(), runs: shown.runsBelow })
  }

  runsPart.hidden = shown.runs.length === 0
  runs.show(
    shown.runs.map((run) => ({
      ...run,
      id: run.ref.id,
      now: run.result ?? run.state,
      note: [run.state === 'waiting' && run.question?.text, time(run.created)]
        .filter(Boolean)
        .join(', '),
    })),
  )
  drawHistory()
}

/** An item that an agent added says so, with the way to its conversation. */
const addedBy = ({ created_by: by }: Work) =>
  by?.who === 'agent' && 'conversation' in by && by.conversation ? by.conversation : undefined

function drawMade(work: Work) {
  const id = addedBy(work)
  // Who made it otherwise stands in its history.
  made.hidden = !id
  if (!id) return
  const ref: Ref<'flab/conversation'> = { connection: 'local', kind: 'flab/conversation', id }
  const talk = [...shown.talks, ...(madeBy ? [madeBy] : [])].find((one) => one.ref.id === id)
  const sign = `${id} ${work.created} ${talk?.title}`
  if (made.dataset.sign === sign) return
  made.dataset.sign = sign
  const words = talk ? `“${visibly(talk.title)}”` : 'a conversation'
  made.replaceChildren(
    `Added by an agent in ${words}, ${time(work.created)}. It wrote this text. `,
    button('Open the conversation', () => void flab.show(ref)),
  )
}

function drawSource({ source: from, ...work }: Work) {
  // Said once, above.
  source.hidden = !from || (from.kind === 'flab/conversation' && from.id === addedBy(work as Work))
  if (!from || source.hidden) return
  if (from.kind === 'flab/conversation' && from.gone) {
    source.replaceChildren('Made from a conversation that isn’t there any more.')
    return
  }
  if (from.kind === 'flab/conversation') {
    const conversation: Ref<'flab/conversation'> = {
      connection: 'local',
      kind: 'flab/conversation',
      id: from.id,
    }
    const wrote = {
      flab: 'Flab put its text together',
      engine: 'the engine wrote its text',
      person: 'you wrote its text',
    }
    source.replaceChildren(
      from.wrote
        ? `Made from a conversation, and ${wrote[from.wrote]}. `
        : 'Made from a conversation. ',
      button('Open the conversation', () => void flab.show(conversation)),
    )
    return
  }
  // The words of others stay in their place, whichever way they are written.
  const id = make('bdi', from.id)
  source.replaceChildren('Made from ', id, ` (${from.kind}). `)
  const { url } = from
  if (url) source.append(button('Open it on the web', () => flab.open(url)))
}

function drawSuggestion() {
  const { work } = shown
  const run = shown.runs.find(({ ref }) => ref.id === work.closing_suggested_by?.id)
  suggestion.hidden = !run || isEditing
  if (!run || suggestion.dataset.run === run.ref.id) return
  suggestion.dataset.run = run.ref.id
  suggestion.replaceChildren(
    make('p', 'Its last run succeeded. If that was all, you can close this.'),
    button('Close the work item', () => ask('flab/work.close', work.ref)),
  )
}

function drawFacts(work: Work) {
  const again = readWhen(work.look_again)
  const rows: [string, string | undefined][] = [
    ['Next step', work.next_step],
    ['Waiting for', waiting(work.waiting_for)],
    ['Look again', again?.words],
    ['Product', work.product],
  ]
  facts.replaceChildren(
    // What nobody wrote down yet stands in the form, and not here.
    ...rows.flatMap(([name, value]) => (value ? [make('dt', name), make('dd', value)] : [])),
  )
}

function drawForm() {
  if (!isEditing) return form.replaceChildren()
  // It keeps what somebody is writing, whatever else happens to the item.
  if (form.childElementCount > 0) return
  const { work, products } = shown
  edit(form, {
    work,
    products,
    // There are two levels, so an item with others below it can't go below one.
    above: work.below
      ? []
      : shown.all.filter(
          (one) => one.ref.id !== work.ref.id && (one.below || one.ref.id === work.part_of),
        ),
    drafts: written,
    after: (revision, fields, refusedAt) => after({ id: work.ref.id, revision, fields, refusedAt }),
    save: (values) => flab.request('flab/work.change', work.ref, values),
    onDone() {
      isEditing = false
      draw()
      change.focus()
    },
  })
}

function drawHistory() {
  const all = shown.history
  pastTitle.textContent = `History, ${all.length} ${all.length === 1 ? 'entry' : 'entries'}`
  const lines = all.toReversed().map((one) => {
    const line = make('li')
    for (const words of changes(one)) line.append(make('p', words))
    line.append(make('p', `${time(one.at)}, ${by(one.by)}`, 'small quiet'))
    return line
  })
  pastList.replaceChildren(...lines)
}

/** Asks Flab for one of the actions that need nothing else, and says why if it doesn't happen. */
async function ask(
  action:
    | 'flab/run.start'
    | 'flab/work.close'
    | 'flab/work.reopen'
    | 'flab/work.attach'
    | 'flab/work.link'
    | 'flab/conversation.start',
  ref: Ref<'flab/work'>,
) {
  failure.hidden = true
  explain(await flab.request<keyof Actions & typeof action>(action, ref))
}

async function askNotes(show: 'text' | 'writers' | 'versions') {
  failure.hidden = true
  explain(await flab.request('flab/work.notes', shown.work.ref, { show }))
}

function explain(answer: { result: string; reason?: string | undefined }) {
  if (answer.result === 'done' || answer.result === 'declined') return
  failure.textContent = answer.reason ?? 'Flab didn’t answer. It may have happened or not.'
  failure.hidden = false
}
