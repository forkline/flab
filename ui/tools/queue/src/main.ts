/**
 * In Flab's own Queue, Flab draws this panel itself, with what the person was done with, put off or
 * pinned, which no tool can read. This is what a copy of it begins with: the same order, without that.
 */
import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  type Conversation,
  connect,
  list,
  queue,
  queueWords,
  type Ref,
} from '@forkline/flab-tool'

interface Row {
  key: string
  title: string
  state: string
  ref: Ref<'flab/conversation'>
}

const flab = await connect<{
  inputs: { repository: 'flab/repository' }
  selects: { conversation: 'flab/conversation' }
}>()

function part(label: string) {
  const title = document.createElement('h2')
  const place = document.createElement('div')
  document.body.append(title, place)
  const rows = list<Row>(place, {
    label,
    id: 'key',
    onSelect: ({ ref }) => flab.select('conversation', ref),
  })
  return (all: Row[]) => {
    title.textContent = `${label} ${all.length}`
    rows.show(all)
  }
}

const problem = document.createElement('p')
problem.setAttribute('role', 'status')
document.body.append(problem)
const waiting = part('Needs you')
const working = part('At work')

let all: Conversation[] = []
let isLoaded = false

flab.watch('repository', async (repository, view) => {
  try {
    const found = await view.list('flab/conversation', repository ?? undefined)
    all = found as Conversation[]
    problem.textContent = ''
    isLoaded = true
    draw()
  } catch (error) {
    problem.textContent = `The conversations can’t be read. ${(error as Error).message}`
  }
})
asTimePasses(() => isLoaded && draw())

const rowOf = ({ ref, title }: Conversation, state: string): Row => ({
  key: ref.id,
  title,
  state,
  ref,
})

function draw() {
  const needs = queue(all, () => undefined, Date.now())
  waiting(needs.map(({ one, reason }) => rowOf(one, queueWords[reason])))
  working(all.filter(({ state }) => state === 'working').map((one) => rowOf(one, 'Works')))
}
