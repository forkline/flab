import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  type Day,
  type DayTask,
  list,
  type Ref,
  readWhen,
  type Work,
} from '@forkline/flab-tool'

interface Row {
  id: string
  title: string
  state: string
  /** It's the selected one, and can become a work item. */
  canAdd: boolean
  task: DayTask
  work?: Work
}

const flab = await connect()
const make = <T extends keyof HTMLElementTagNameMap>(tag: T, id: string, className = '') => {
  const element = document.createElement(tag)
  element.id = id
  element.className = className
  document.body.append(element)
  return element
}
const words = make('p', 'words', 'quiet')
words.textContent = 'Loading…'
const agenda = make('ul', 'day')
agenda.setAttribute('aria-label', 'Agenda')
const heading = make('h2', 'tasks-title')
heading.textContent = 'Tasks'
const place = make('div', 'tasks')
const hint = make('p', 'hint', 'small quiet')
const problem = make('p', 'problem', 'small')
problem.setAttribute('role', 'status')

const tasks = list<Row>(place, {
  label: 'Tasks',
  first: 8,
  actions: [{ name: 'add', title: 'Make it a work item', when: 'canAdd' }],
  onSelect: ({ id, work }) => {
    selected = id
    if (work) void flab.show(work.ref)
    draw()
  },
  onAction: (_, { task }) => add(task),
})

let day: Day | undefined
let works: Work[] = []
let selected: string | undefined
const today: Ref<'flab/day'> = { connection: 'local', kind: 'flab/day', id: 'today' }

flab.watch(async (_, view) => {
  // Without the work items, the day is still worth reading.
  const reads = [view.read(today), view.list('flab/work').catch(() => [])] as const
  try {
    ;[day, works] = await Promise.all(reads)
    draw()
  } catch (error) {
    day = undefined
    draw()
    words.textContent = `The day can’t be read. ${(error as Error).message}`
  }
})
// What is over becomes quiet.
asTimePasses(() => day && draw())

function draw() {
  const { agenda: entries = [], tasks: all = [] } = day ?? {}
  words.textContent = day ? wordsFor(day) : ''
  words.hidden = !words.textContent
  drawAgenda(entries)

  const open = all.filter(({ done }) => !done)
  const done = all.length - open.length
  heading.hidden = all.length === 0
  place.hidden = open.length === 0
  const rows = open.map(rowOf)
  tasks.show(rows)
  tasks.change({ selected: selected ?? null })
  const canAdd = rows.some(({ work }) => !work)
  hint.textContent = [
    all.length > 0 && done > 0 && `${done} ${done === 1 ? 'task is' : 'tasks are'} done.`,
    canAdd && 'Choose an open task to make it a work item.',
    day?.left_out && `${day.left_out} more lines aren’t shown.`,
  ]
    .filter(Boolean)
    .join(' ')
  hint.hidden = !hint.textContent
}

function wordsFor({ state, problem, agenda, tasks, has_agenda, has_tasks }: Day) {
  if (state === 'unset') return 'Flab can show the agenda and the tasks from your own daily file.'
  if (state === 'missing') return 'Nothing is written down for today.'
  if (state === 'unreadable')
    return `Flab can’t use your daily file: ${problem ?? 'nobody knows why'}.`
  if (!has_agenda && !has_tasks) return 'Your daily file has no heading “Agenda” or “Tasks” yet.'
  if (agenda.length > 0) return ''
  return tasks.length > 0 ? 'No appointments today.' : 'Nothing is planned for today.'
}

function drawAgenda(entries: Day['agenda']) {
  const now = Date.now()
  agenda.hidden = entries.length === 0
  agenda.replaceChildren(
    ...entries.flatMap(({ title, start, end }) => {
      const begins = readWhen(start)?.start
      if (begins === undefined) return []
      const ends = readWhen(end)?.start
      const line = document.createElement('li')
      const time = document.createElement('time')
      time.textContent = ends === undefined ? clock(begins) : `${clock(begins)}–${clock(ends)}`
      const text = document.createElement('span')
      text.textContent = title
      line.append(time, text)
      if (begins <= now) {
        const isNow = ends !== undefined && now < ends
        line.className = isNow ? 'now' : 'over'
        const state = document.createElement('span')
        state.className = 'flab-hidden-words'
        state.textContent = isNow ? ' (now)' : ' (over)'
        text.append(state)
      }
      return [line]
    }),
  )
}

const clock = (at: number) =>
  new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(at)

function rowOf(task: DayTask): Row {
  const { ref, title } = task
  // Somebody can write the same task on the next day too. It's the same work while that is open.
  const work = works.find(
    ({ source, state }) =>
      source?.kind === 'flab/day' && state === 'open' && wordsOf(source.id) === wordsOf(ref.id),
  )
  const canAdd = !work && ref.id === selected
  return {
    id: ref.id,
    title,
    state: work ? 'In your work' : '',
    canAdd,
    task,
    ...(work && { work }),
  }
}

/** Without the date before it. */
const wordsOf = (id: string) => id.slice(id.indexOf('/') + 1)

async function add({ ref, title }: DayTask) {
  problem.textContent = ''
  const done = await flab.request('flab/work.create', ref, { text: title })
  if (done.result === 'refused') problem.textContent = done.reason
  if (done.result === 'unknown') problem.textContent = done.reason ?? 'Nobody knows if that worked.'
}
