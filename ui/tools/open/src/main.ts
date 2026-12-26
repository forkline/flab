import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  type Facts,
  factsIn,
  list,
  madeBy,
  type Ref,
  readFacts,
  visibly,
} from '@forkline/flab-tool'

interface Row {
  key: string
  title: string
  note: string
  state: string
  ref: Ref
  url?: string
}

/** The rest is one press away. */
const first = 10

const flab = await connect<{ inputs: { repository: 'flab/repository' } }>()
const summary = document.createElement('p')
summary.setAttribute('role', 'status')
const place = document.createElement('div')
const gapsLine = document.createElement('p')
gapsLine.id = 'gaps'
gapsLine.className = 'small quiet'
gapsLine.setAttribute('role', 'status')
document.body.append(summary, place, gapsLine)

const rows = list<Row>(place, {
  label: 'Open',
  id: 'key',
  first,
  onSelect: ({ ref, url }) => {
    rows.change({ selected: null })
    void (url ? flab.open(url) : flab.show(ref))
  },
})
place.hidden = true
summary.textContent = 'Loading…'

let facts: Facts = {}
let gaps = ''
let isLoaded = false

flab.watch('repository', async (repository, view) => {
  const read = await readFacts(view, ['flab/ticket', 'flab/work'])
  facts = factsIn(read.facts, repository?.id)
  gaps = read.gaps
  isLoaded = true
  draw()
})
asTimePasses(() => isLoaded && draw())

/** Pull requests first, because somebody waits for them, then issues, then your work items. */
function open(): Row[] {
  const tickets = (facts.tickets ?? []).filter(({ state }) => state === 'open')
  const pulls = tickets.filter(({ type }) => type === 'change')
  const issues = tickets.filter(({ type }) => type !== 'change')
  const rowOf =
    (word: string) =>
    (ticket: (typeof tickets)[number]): Row => {
      const { ref, id, title, url } = ticket
      const note = [visibly(id), madeBy(ticket)].filter(Boolean).join(' · ')
      return { key: `ticket ${ref.connection} ${ref.id}`, title, note, state: word, ref, url }
    }
  return [
    ...pulls.map(rowOf('Pull request')),
    ...issues.map(rowOf('Issue')),
    ...(facts.works ?? [])
      .filter(({ state }) => state === 'open')
      .map(({ ref, title, next_step }): Row => {
        return {
          key: `work ${ref.id}`,
          title,
          note: next_step ? `Next: ${next_step}` : '',
          state: 'Work item',
          ref,
        }
      }),
  ]
}

function draw() {
  const all = open()
  summary.textContent = all.length
    ? `${all.length} open.`
    : gaps
      ? 'Flab knows of nothing that is open.'
      : 'Nothing is open.'
  gapsLine.textContent = gaps
  gapsLine.hidden = !gaps
  place.hidden = all.length === 0
  rows.show(all)
}
