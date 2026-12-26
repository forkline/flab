import '@forkline/flab-tool/base.css'
import './style.css'
import { asTimePasses, connect, type Facts, readFacts } from '@forkline/flab-tool'
import { listOf, type Row, type StartRow } from './rows.ts'

const flab = await connect<{ inputs: { repository: 'flab/repository' } }>()
const summary = document.createElement('p')
summary.setAttribute('role', 'status')
const place = document.createElement('ul')
place.setAttribute('aria-label', 'What starts by itself')
const gapsLine = document.createElement('p')
gapsLine.id = 'gaps'
gapsLine.className = 'small quiet'
gapsLine.setAttribute('role', 'status')
document.body.append(summary, place, gapsLine)
summary.textContent = 'Loading…'

let facts: Facts = {}
let gaps = ''
let address: string | undefined
let isLoaded = false
let drawn = ''

flab.watch('repository', async (repository, view) => {
  const read = await readFacts(view, ['flab/automation', 'flab/ticket'])
  facts = read.facts
  gaps = read.gaps
  address = repository?.id
  isLoaded = true
  draw()
})
asTimePasses(() => isLoaded && draw())

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text = '', name = '') {
  const it = document.createElement(tag)
  it.textContent = text
  it.className = name
  return it
}

function button(text: string, press: () => void, name = '') {
  const it = element('button', text, name)
  it.type = 'button'
  it.addEventListener('click', press)
  return it
}

function startItem({ at, text, url, ref }: StartRow) {
  const item = element('li')
  const line = `${at}: ${text}`
  if (url) item.append(button(line, () => void flab.open(url), 'start'))
  else if (ref) item.append(button(line, () => void flab.show(ref), 'start'))
  else item.textContent = line
  return item
}

function rowItem(row: Row) {
  const item = element('li', '', 'automation')
  const head = element('div', '', 'head')
  head.append(element('h2', row.title, 'panel-title'))
  const { url, open } = row
  if (url && open) head.append(button(open, () => void flab.open(url)))
  item.append(head, element('p', [row.where, ...row.facts].join(' · '), 'small quiet'))
  if (row.note) item.append(element('p', row.note, 'small'))
  item.append(element('p', row.seen, 'small quiet'))
  if (row.starts.length) {
    const starts = element('ul', '', 'starts')
    starts.append(...row.starts.map(startItem))
    item.append(starts)
  }
  if (row.more) item.append(element('p', row.more, 'small quiet'))
  if (row.pulls) item.append(element('p', row.pulls, 'small'))
  return item
}

const empty =
  'Nothing that Flab knows of starts by itself. What belongs here: a time for your end of the day, ' +
  'set on Today, the routines that a connection reads, and lines under “automations” in a ' +
  'product.yaml.'

function draw() {
  const { rows, hidden } = listOf(facts, address)
  const many = rows.length === 1 ? 'One automation.' : `${rows.length} automations.`
  summary.textContent = rows.length
    ? `${many} Flab starts and changes none of them here.`
    : address
      ? 'Nothing that starts by itself names this repository.'
      : empty
  const rest = [hidden, gaps].filter(Boolean).join(' ')
  gapsLine.textContent = rest
  gapsLine.hidden = !rest
  place.hidden = rows.length === 0
  // Only when something is different, so that the keyboard stays where it is.
  const now = JSON.stringify(rows)
  if (now === drawn) return
  drawn = now
  place.replaceChildren(...rows.map(rowItem))
}
