import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  type Facts,
  factsIn,
  list,
  type Need,
  needsYou,
  type Reason,
  type Ref,
  readFacts,
  type Tone,
  type View,
} from '@forkline/flab-tool'

/** What the person reads on the right of each row. Only somebody who waits has a colour. */
const states: Record<Reason, string> = {
  asks: 'Asks you',
  review: 'Review',
  stopped: 'Stopped',
  look_again: 'Look again',
  checks: 'Checks failed',
}
const tones: Record<string, Tone> = { 'Asks you': 'attention', 'Checks failed': 'quiet' }
/** The rest is one press away. Forty rows would look like an alarm. */
const first = 5
/** Longer questions are cut here, and are in full where you answer them. */
const longest = 1_000

interface Row {
  key: string
  title: string
  note: string
  state: string
  need: Need
}

const flab = await connect<{ inputs: { repository: 'flab/repository' } }>()
const count = document.createElement('p')
count.setAttribute('role', 'status')
const place = document.createElement('div')
const gapsLine = document.createElement('p')
gapsLine.id = 'gaps'
gapsLine.className = 'small quiet'
gapsLine.setAttribute('role', 'status')
document.body.append(count, place, gapsLine)

const rows = list<Row>(place, {
  label: 'Needs you',
  id: 'key',
  tones,
  first,
  onSelect: ({ need }) => {
    // It's a way to go there and not a choice, so nothing stays selected.
    rows.change({ selected: null })
    void (need.url ? flab.open(need.url) : flab.show(need.ref))
  },
})
place.hidden = true
count.textContent = 'Loading…'

let facts: Facts = {}
let gaps = ''
let isLoaded = false
/** What the agents of conversations ask for, by the id of the conversation. */
const questions = new Map<string, string>()

flab.watch('repository', async (repository, view) => {
  const read = await readFacts(view, [
    'flab/work',
    'flab/run',
    'flab/conversation',
    'flab/ticket',
    'flab/connection',
  ])
  facts = factsIn(read.facts, repository?.id)
  gaps = read.gaps
  isLoaded = true
  draw()
  await askConversations(view)
  draw()
})
asTimePasses(() => isLoaded && draw())

function draw() {
  const needs = needsYou(facts, Date.now())
  count.textContent = summaryOf(needs.length)
  gapsLine.textContent = gaps
  gapsLine.hidden = !gaps
  place.hidden = needs.length === 0
  rows.show(needs.map(rowOf))
}

function summaryOf(count: number) {
  if (count === 0) return gaps ? 'Flab knows of nothing that needs you.' : 'Nothing needs you.'
  const words = 'One Two Three Four Five Six Seven Eight Nine Ten'.split(' ')
  return `${words[count - 1] ?? count} ${count === 1 ? 'thing needs' : 'things need'} you.`
}

function rowOf(need: Need): Row {
  const { key, title, reason, why, others, ref } = need
  const question = need.question ?? questions.get(ref.id)
  const also = others.length ? ` · Also: ${others.join(', ')}` : ''
  return {
    key,
    title: whole(title),
    note: whole(`${why}${question ? `: ${cut(question)}` : ''}${also}`),
    state: need.unsent ? 'Not sent' : states[reason],
    need,
  }
}

/** A line doesn’t break inside `--phone`: after each of its hyphens stands a word joiner. */
const whole = (text: string) =>
  text.replace(/(?<=^|\s)-+(?=\w)/g, (hyphens) => hyphens.replaceAll('-', '-\u2060'))

const cut = (text: string) => (text.length > longest ? `${text.slice(0, longest)}…` : text)

/** The list of conversations doesn't say what their agents ask. */
async function askConversations(view: View) {
  const asking = (facts.conversations ?? []).filter(({ state }) => state === 'asking')
  const reads = asking.slice(0, first).map(async ({ ref }) => {
    const { entries } = await view.entries(ref as Ref<'flab/conversation'>, {
      limit: 20,
      agent: 'all',
    })
    const open = entries.findLast(
      (entry) => (entry.type === 'permission' || entry.type === 'form') && entry.state === 'open',
    )
    if (open && 'title' in open && open.title) questions.set(ref.id, open.title)
    else questions.delete(ref.id)
  })
  // Without it, the row still says that somebody waits.
  await Promise.allSettled(reads)
}
