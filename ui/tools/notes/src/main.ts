import '@forkline/flab-tool/base.css'
import './style.css'
import { connect, list, type ProductNoteSummary, type Tone, type View } from '@forkline/flab-tool'

type Row = ProductNoteSummary & { id: string; line: string; state: string }

const flab = await connect<{
  inputs: { product: 'flab/product'; repository: 'flab/repository' }
  selects: { note: 'flab/note' }
}>()

const search = document.createElement('input')
search.type = 'search'
search.placeholder = 'Search the notes'
search.setAttribute('aria-label', 'Search the notes')
const add = document.createElement('button')
add.type = 'button'
add.textContent = 'New note'
add.addEventListener('click', () => {
  const id = `+${product ?? ''}`
  void flab.request('flab/note.edit', { connection: 'local', kind: 'flab/note', id })
})
const place = document.createElement('div')
const problems = document.createElement('p')
problems.className = 'small quiet'
document.body.append(search, place, add, problems)

const tones: Record<string, Tone> = { Mistakes: 'bad', 'Not committed': 'quiet', Open: 'attention' }
const nothing =
  'No notes yet. A note is a Markdown file in products/<product>/notes/ of your Flab repository.'
const notes = list<Row>(place, {
  label: 'Notes',
  title: 'title',
  note: 'line',
  state: 'state',
  tones,
  empty: nothing,
  onSelect: ({ ref }) => void select(ref.id),
})

let product: string | undefined
let repository: string | undefined
let view: View | undefined
let selected: string | undefined
let asked = 0

flab.watch('product', (ref, now) => {
  product = ref?.id
  view = now
  void load()
})
flab.watch('repository', (ref) => {
  repository = ref?.id
  void load()
})
flab.onSelected('note', (ref) => {
  selected = ref?.id
  notes.change({ selected: selected ?? null })
})

let waiting: ReturnType<typeof setTimeout> | undefined
search.addEventListener('input', () => {
  clearTimeout(waiting)
  waiting = setTimeout(load, 200)
})

async function load() {
  if (!view) return
  const mine = ++asked
  const words = search.value.trim()
  try {
    const of = words ? { connection: 'local', kind: 'flab/search', id: words } : undefined
    const found = await view.list('flab/note', of)
    if (mine !== asked) return
    const rows = found
      .filter((note) => !product || note.product === product)
      .filter((note) => !repository || note.repository.includes(repository))
      .map(row)
    notes.change({
      selected: selected ?? null,
      empty: words
        ? 'No note has all of these words.'
        : repository
          ? 'No product with notes names this repository.'
          : nothing,
    })
    notes.show(rows)
    problems.textContent = ''
  } catch (error) {
    if (mine !== asked) return
    notes.fail(`The notes can’t be read. ${(error as Error).message}`, '', load)
  }
}

function row(note: ProductNoteSummary): Row {
  const { question, answer, about, mistakes, uncommitted } = note
  const what = question
    ? answer
      ? `Decided: ${answer}`
      : 'An open question'
    : about?.length
      ? `About ${about.join(', ')}`
      : ''
  const { files_changed: changed } = note
  const since = changed
    ? `${changed} ${changed === 1 ? 'file' : 'files'} changed since confirmed`
    : ''
  const line = [note.product, what, since].filter(Boolean).join(' · ')
  const state = mistakes
    ? 'Mistakes'
    : uncommitted
      ? 'Not committed'
      : question && !answer
        ? 'Open'
        : ''
  return { ...note, id: note.ref.id, line, state }
}

async function select(id: string) {
  selected = id
  const ref = { connection: 'local', kind: 'flab/note' as const, id }
  await flab.select('note', ref)
  // Where nothing follows the selection, the note gets its page.
  await flab.show(ref)
}
