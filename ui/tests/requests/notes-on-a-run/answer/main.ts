import '@forkline/flab-tool/base.css'
import { connect, form, list, type Ref } from '@forkline/flab-tool'

interface Note {
  run: string
  text: string
  at: string
}

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
let run: Ref | null = null

const notes = list<Note>(document.body, {
  label: 'Notes',
  title: 'text',
  note: 'at',
  noteFormat: { format: 'time' },
  empty: 'There are no notes yet.',
})
const add = form(document.body, {
  label: 'A new note',
  submit: 'Add the note',
  fields: [{ name: 'text', label: 'Note', required: true }],
  onSubmit: async ({ text }) => {
    if (!run) return { text: 'Choose a run first.' }
    const note = { run: run.id, text, at: new Date().toISOString() }
    const answer = await flab.create('notes/note', note)
    if (answer.result !== 'done') return { text: answer.reason ?? 'It wasn’t saved.' }
    add.show({ text: '' })
  },
})
add.show({ text: '' })

flab.watch('run', async (selected, view) => {
  run = selected
  notes.change({ empty: selected ? 'There are no notes yet.' : 'Choose a run.' })
  const all = await view.list('notes/note')
  notes.show(all.map(({ data }) => data as unknown as Note).filter((note) => note.run === run?.id))
})
