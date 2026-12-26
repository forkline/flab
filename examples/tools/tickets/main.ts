import '@forkline/flab-tool/base.css'
import './style.css'
import {
  board,
  connect,
  format,
  type RunSummary,
  type Ticket,
  type TicketConnection,
  type View,
  type Work,
} from '@forkline/flab-tool'
import { columnOf, orderOf, type Way, ways } from './columns.ts'
import { type Progress, progressOf, shortId } from './progress.ts'

interface Settings {
  way: Way
  prefix: string
  /** The name of the only connection to show. Empty for all. */
  connection: string
  /** Only tickets with these words. */
  words: string
}
interface Card {
  id: string
  title: string
  note: string
  column: string
  state: string
  progress: Progress
  ticket: Ticket
  /** What was made from it in Flab. */
  work: Work | undefined
}

const flab = await connect<{ selects: { ticket: 'flab/ticket' } }>()
const settings: Settings = {
  way: 'progress',
  prefix: 'status/',
  connection: '',
  words: '',
  ...(await flab.store.get<Partial<Settings>>('settings')),
}

function make<Tag extends keyof HTMLElementTagNameMap>(tag: Tag, words = '', className = '') {
  const element = document.createElement(tag)
  element.textContent = words
  element.className = className
  return element
}
function button(words: string, press: () => unknown) {
  const element = make('button', words)
  element.type = 'button'
  element.onclick = press
  return element
}
function labelled(words: string, field: HTMLElement) {
  const label = make('label')
  label.append(make('span', words, 'small quiet'), field)
  return label
}

// What to show.

const only = make('select')
const words = make('input')
words.type = 'search'
words.spellcheck = false
const way = make('select')
way.append(...Object.entries(ways).map(([value, words]) => new Option(words, value)))
const prefix = make('input')
prefix.spellcheck = false
const onlyField = labelled('Tickets of', only)
const prefixField = labelled('Label starts with', prefix)
const bar = make('div', '', 'bar')
/** On a phone, the choice is closed until somebody wants another one. */
const choice = make('details')
const chosen = make('summary')
choice.append(chosen, bar)
const wide = matchMedia('(width >= 600px)')
const setOpen = () => {
  choice.open = wide.matches
}
wide.onchange = setOpen
setOpen()
bar.append(
  onlyField,
  labelled('With these words', words),
  labelled('A column for each', way),
  prefixField,
)

function showSettings() {
  way.value = settings.way
  prefix.value = settings.prefix
  if (document.activeElement !== words) words.value = settings.words
  prefixField.hidden = settings.way !== 'label'
  onlyField.hidden = connections.length < 2
  only.replaceChildren(
    new Option('All connections', ''),
    ...connections.map(({ name, title }) => new Option(title, name)),
  )
  only.value = shownConnection()
  const title = connections.find(({ name }) => name === shownConnection())?.title
  chosen.textContent = `${title ?? 'All tickets'}, by ${ways[settings.way].toLowerCase()}`
}

function choose(changes: Partial<Settings>) {
  Object.assign(settings, changes)
  void flab.store.set('settings', settings)
  showSettings()
  draw()
}

/** One that is gone must not hide all the others. */
const shownConnection = () =>
  connections.some(({ name }) => name === settings.connection) ? settings.connection : ''

only.onchange = () => choose({ connection: only.value })
words.oninput = () => choose({ words: words.value.trim() })
way.onchange = () => choose({ way: way.value as Way })
prefix.onchange = () => choose({ prefix: prefix.value.trim() })

// The board.

let all: Ticket[] | undefined
/** How many Flab has besides these. */
let left = 0
let connections: readonly TicketConnection[] = []
let cards: Card[] = []
/** The work items that were made from tickets, by the address of the ticket. */
let works = new Map<string, Work>()
let runs = new Map<string, RunSummary[]>()
let selected: string | null = null

document.body.append(choice)
const tickets = board<Card>(document.body, {
  label: 'Tickets',
  columns: 'column',
  onSelect({ id, ticket }) {
    selected = id
    void flab.select('ticket', ticket.ref)
    drawSelected()
  },
})
const details = make('section')
details.setAttribute('aria-label', 'Selected ticket')
/** Why there is no work item although the person wanted one. */
const failure = make('p')
failure.setAttribute('role', 'alert')
const fail = (words: string) => {
  failure.textContent = words
  failure.hidden = !words
}
const foot = make('footer', '', 'small quiet')
document.body.append(details, foot)

/** Two trackers can have a ticket with the same id. */
const keyOf = ({ connection, id }: { connection: string; id: string }) => `${connection} ${id}`

function hasWords({ id, title, people = [], labels = [], milestone, container }: Ticket) {
  const text = [id, title, ...people, ...labels, milestone, container].join('\n').toLowerCase()
  return settings.words
    .toLowerCase()
    .split(/\s+/)
    .every((word) => text.includes(word))
}

function draw() {
  if (!all) return
  const { way, prefix } = settings
  const name = shownConnection()
  const mine = connections.filter((one) => !name || one.name === name)
  const known = all.filter(({ connection }) => !name || connection === name)
  if (known.length === 0 && mine.some(({ state }) => state === 'asking')) {
    cards = []
    foot.textContent = ''
    drawSelected()
    return tickets.loading()
  }
  const found = known.filter(hasWords)
  const tones: Record<string, Progress['tone']> = {
    'Needs you': 'attention',
    'In progress': 'running',
  }
  cards = found.map((ticket) => {
    const work = works.get(ticket.url)
    const progress = progressOf(ticket, runs.get(work?.ref.id ?? ''))
    const { column, others } = columnOf(way, ticket, progress, prefix)
    const state = way === 'progress' ? progress.fact : progress.name
    tones[state] ??= way === 'progress' ? progress.tone : 'quiet'
    const also = others.length > 0 ? `also ${others.join(', ')}` : ''
    return {
      id: keyOf(ticket),
      ticket,
      work,
      title: `${shortId(ticket.id, ticket)} ${ticket.title}`,
      note: [ticket.container, also].filter(Boolean).join(', '),
      column,
      state,
      progress,
    }
  })
  const columns = cards.map(({ column }) => column)
  tickets.change({ order: orderOf(way, columns, found), tones, empty: whyEmpty(known, mine) })
  tickets.show(cards)
  drawSelected()
  foot.textContent = say(found, known, mine)
}

/** What it needs is said here, and Flab offers it below. */
function whyEmpty(known: readonly Ticket[], mine: readonly TicketConnection[]) {
  if (known.length > 0) return 'No ticket has these words.'
  if (mine.length === 0) return 'This board needs a connection to your tracker. Set one up below.'
  if (mine.some(({ state }) => state === 'ready')) return 'There are no tickets.'
  if (mine.some(({ state }) => state === 'asks')) return 'Allow a connection below.'
  return 'No connection works right now. Below is why.'
}

function say(found: Ticket[], known: Ticket[], mine: readonly TicketConnection[]) {
  if (known.length === 0) return ''
  const more = left + mine.reduce((sum, { more }) => sum + more, 0)
  const count = found.length < known.length || more > 0 ? `${format(found.length)} of ` : ''
  const sum = known.length + more
  const said = [`${count}${format(sum)} ${sum === 1 ? 'ticket' : 'tickets'}.`]
  const away = mine.filter(({ state }) => state !== 'ready').map(({ title }) => title)
  if (away.length > 0) said.push(`These can be old or not complete: ${away.join(', ')}.`)
  if (settings.way === 'status' && !known.some(({ more }) => more?.github)) {
    said.push('A connection to GitHub gives the status only if it says so. Change it below.')
  }
  return said.join(' ')
}

function drawSelected() {
  const card = cards.find(({ id }) => id === selected)
  details.hidden = !card
  if (!card) return details.replaceChildren()
  const { progress, ticket, work } = card
  const links = make('div', '', 'links')
  const { change, run } = progress
  links.append(
    work
      ? button('Open the work item', () => flab.show(work.ref))
      : button('Make a work item', () => makeWork(card)),
  )
  if (run) links.append(button('Open the run', () => flab.show(run.ref)))
  links.append(button('Open the ticket', () => flab.open(ticket.url)))
  const { session } = ticket
  // Anybody can write it, so it is only what the pull request says.
  if (session) links.append(button('Open the linked session', () => flab.open(session)))
  if (change) {
    links.append(button(`Open ${shortId(change.id, ticket)}`, () => flab.open(change.url)))
  }
  const at = [...details.querySelectorAll('button')].findIndex(
    (one) => one === document.activeElement,
  )
  const inWork = work && `In your work, ${work.state}${work.next_step ? `: ${work.next_step}` : ''}`
  if (failure.dataset.card !== card.id) fail('')
  details.replaceChildren(
    make('strong', card.title),
    make('p', `${progress.name}. ${progress.fact}`),
    ...(inWork ? [make('p', inWork)] : []),
    make('p', aboutOf(ticket).join(' · '), 'small quiet'),
    links,
    failure,
  )
  // An update must not take the keyboard away.
  if (at >= 0) links.querySelectorAll('button')[at]?.focus()
}

function aboutOf({ people, milestone, labels, changed, connection }: Ticket) {
  const title = connections.find(({ name }) => name === connection)?.title
  return [
    people ? people.join(', ') || 'Nobody has it' : 'Not known who has it',
    ...(milestone === null ? [] : [milestone ?? 'Milestone not known']),
    ...(labels ?? ['Labels not known']),
    changed ? `Changed ${format(changed, { format: 'time' })}` : 'Not known when it changed',
    ...(connections.length > 1 && title ? [title] : []),
  ]
}

/** What the person wants a work item of, until its text is read. */
let wanted: Card | undefined
let now: View | undefined

function makeWork(card: Card) {
  wanted = card
  failure.dataset.card = card.id
  fail('')
  void readWanted()
}

/** News end a view and what it still reads. So the next view reads it again. */
async function readWanted() {
  const card = wanted
  if (!card || !now) return
  const { ref, title, url } = card.ticket
  try {
    const { text: body = '', text_is_cut } = await now.read(ref)
    if (wanted !== card) return
    wanted = undefined
    const more = text_is_cut ? `\n\nThere is more of this text in the ticket: ${url}` : ''
    const text = `${title}\n\n${body}${more}`.trim()
    // Flab shows the person all of the text first. It says itself where it comes from.
    const answer = await flab.request('flab/work.create', ref, { text, url })
    if (answer.result === 'done' || answer.result === 'declined') return
    fail(answer.reason ?? 'Flab didn’t answer. Look at your work before you try again.')
  } catch (error) {
    if (wanted === card) wanted = undefined
    fail(error instanceof Error ? error.message : String(error))
  }
}

flab.watch(async (_, view) => {
  now = view
  void readWanted()
  const [answer, allWork, allRuns] = await Promise.all([
    view.query({ from: 'flab/ticket', limit: 1_000 }),
    view.list('flab/work'),
    view.list('flab/run'),
  ])
  all = answer.rows.map(({ ref, data }) => ({ ref, ...data }) as unknown as Ticket)
  left = answer.more
  connections = answer.connections ?? []
  // Items from before Flab had connections have the other kind. The address is the same.
  const mine = allWork.filter(
    ({ source }) => source?.url && ['flab/ticket', 'tickets/ticket'].includes(source.kind),
  )
  works = new Map(mine.map((work) => [work.source?.url ?? '', work]))
  runs = Map.groupBy(allRuns, ({ work }) => work?.id ?? '')
  showSettings()
  draw()
})
flab.onSelected('ticket', (ref) => {
  selected = ref && keyOf(ref)
  tickets.change({ selected })
  drawSelected()
})
showSettings()
drawSelected()
tickets.loading()
