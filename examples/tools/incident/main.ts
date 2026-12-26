import '@forkline/flab-tool/base.css'
import { connect, form, format, list, type Published, type SharedRecord } from '@forkline/flab-tool'

/** What this tool saves. Another tool could have written one too, so nothing in it is certain. */
interface Entry {
  at: string
  text: string
  about?: string
  isWork?: boolean
}
interface Row {
  id: string
  title: string
  note: string
  state: string | undefined
  isOpen: boolean
  entry: SharedRecord
}

const flab = await connect()
const problem = document.createElement('p')
problem.setAttribute('role', 'alert')
document.body.style.padding = 'var(--flab-space-frame)'

const entry = form(document.body, {
  label: 'New entry',
  submit: 'Add',
  fields: [{ name: 'text', label: 'What happened?', required: true }],
  onSubmit: async ({ text }) => {
    await add({ at: new Date().toISOString(), text: String(text) })
    entry.show({ text: '' })
  },
})
entry.show({ text: '' })
document.body.append(problem)
const entries = list<Row>(document.body, {
  label: 'What happened',
  empty: 'Nothing yet. What other tools tell appears here too.',
  tones: { 'Work item': 'good' },
  actions: [{ name: 'work', title: 'Make a work item', when: 'isOpen' }],
  onAction: (_, row) => makeWork(row),
})

async function add(entry: Entry, id?: string) {
  const answer = await flab.create('ops/entry', { ...entry }, id)
  if (answer.result !== 'done') throw new Error(answer.reason)
}

flab.watch(async (_, view) => {
  const all = await view.list('ops/entry')
  const newestFirst = all.toSorted((a, b) => String(b.data.at).localeCompare(String(a.data.at)))
  entries.show(newestFirst.map(rowOf))
})

function rowOf(entry: SharedRecord): Row {
  const { at, text, about, isWork } = entry.data
  const when = format(at, { format: 'time' })
  return {
    id: entry.ref.id,
    title: String(text),
    note: about ? `${when}, ${about}` : when,
    state: isWork ? 'Work item' : undefined,
    isOpen: !isWork,
    entry,
  }
}

/** Flab shows the person the whole text first. */
async function makeWork({ entry, title, note }: Row) {
  const answer = await flab.request('flab/work.create', entry.ref, { text: `${title}\n\n${note}` })
  problem.textContent = 'reason' in answer ? (answer.reason ?? '') : ''
  if (answer.result === 'done') {
    await flab.change(entry.ref, entry.revision, { ...entry.data, isWork: true })
  }
}

const happened: Record<string, string> = {
  'k8s/pod.restarted': 'Restarted by hand',
  'k8s/pod.noticed': 'Noticed',
}

/** The entry gets the id of the event, so it's there only once, however many of this tool are open. */
async function hear({ id, at, event, about, data }: Published) {
  const text = data.text ? `${happened[event]}: ${data.text}` : `${happened[event]}`
  // It's refused if it is there already.
  await add({ at, text, about: about.id }, id).catch(() => {})
  await flab.store.set('heard', at)
}

for (const event of Object.keys(happened)) flab.on(event, hear)
// What happened while this tool was closed.
const heard = (await flab.store.get<string>('heard')) ?? ''
for (const event of await flab.events()) if (event.at > heard) await hear(event)
