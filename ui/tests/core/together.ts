/** Two tools by different authors. They share the kind `acme/note`, and neither knows the other. */
import type { Bench } from './bench.ts'

/** One author keeps notes, and says what a note is. */
const writer = {
  'extension.yaml': `kind: tool
title: Writer
selects: { note: acme/note }
reads: [acme/note]
writes: [acme/note]
requests: [acme/note.send, acme/note.burn]
events: [acme/note.finished]
kinds:
  acme/note: { title: Note, row: [text, mood] }
actions:
  acme/note.send: { title: Send, run: send }
  acme/note.burn: { title: Burn, run: burn, confirm: true }
  acme/note.pass: { title: Pass on, run: pass }
commands:
  send: bash send.sh {id} {text}
  burn: bash burn.sh {text}
  pass: bash send.sh {to} {text}
`,
  'main.ts': `import { connect, type SharedRecord } from '@forkline/flab-tool'
import '@forkline/flab-tool/base.css'

const flab = await connect<{ selects: { note: 'acme/note' } }>()
const field = document.body.appendChild(document.createElement('input'))
field.setAttribute('aria-label', 'New note')
const list = document.body.appendChild(document.createElement('ul'))
const said = document.body.appendChild(document.createElement('p'))
let current: SharedRecord | undefined
const say = (answer: { result: string; reason?: string }) => {
  said.textContent = answer.result + (answer.reason ? ': ' + answer.reason : '')
}
const button = (name: string, press: () => Promise<unknown>) => {
  const made = document.createElement('button')
  made.textContent = name
  made.onclick = () => press().catch((error) => say({ result: 'error', reason: error.message }))
  document.body.append(made)
}
button('Add', async () => say(await flab.create('acme/note', { text: field.value, mood: 'calm' })))
button('Change', async () => {
  if (current) say(await flab.change(current.ref, current.revision, { ...current.data, text: field.value }))
})
button('Change an old one', async () => {
  if (current) say(await flab.change(current.ref, 1, { text: 'Lost?' }))
})
button('Remove', async () => {
  if (current) say(await flab.remove(current.ref, current.revision))
})
button('Finish', async () => {
  if (current) await flab.publish('acme/note.finished', current.ref, { text: current.data.text })
})
button('Send', async () => {
  if (current) say(await flab.request('acme/note.send', current.ref))
})
button('Burn', async () => {
  if (current) say(await flab.request('acme/note.burn', current.ref))
})
flab.watch(async (_, view) => {
  const notes = await view.list('acme/note')
  if (current) current = notes.find(({ ref }) => ref.id === current?.ref.id)
  list.replaceChildren(
    ...notes.map((note) => {
      const item = document.createElement('li')
      const open = item.appendChild(document.createElement('button'))
      open.textContent = String(note.data.text)
      open.onclick = () => {
        current = note
        flab.select('note', note.ref as never)
      }
      return item
    }),
  )
})
`,
  'send.sh': `printf '[%s][%s]\\n' "$1" "$2" >> "$HOME/sent"\n`,
  'burn.sh': `echo "There is no fire." >&2; exit 3\n`,
}

/** What `send.sh` got, for a test to read. */
export const sent = 'home/sent'

/** Another one shows how many there are, and what it heard. It can't write any. */
const reader = {
  'extension.yaml': `kind: tool
title: Reader
inputs: { note: acme/note }
reads: [acme/note]
requests: [acme/note.pass]
listens: [acme/note.finished]
`,
  'main.ts': `import { connect } from '@forkline/flab-tool'
import '@forkline/flab-tool/base.css'

const flab = await connect<{ inputs: { note: 'acme/note' } }>()
const line = (name: string) => {
  const made = document.body.appendChild(document.createElement('p'))
  made.className = name
  return made
}
const [count, shown, heard, said] = ['count', 'shown', 'heard', 'said'].map(line) as HTMLElement[]
let current: { connection: string; kind: string; id: string } | null = null
let times = 0
flab.watch(async (_, view) => {
  count.textContent = (await view.list('acme/note')).length + ' notes'
})
flab.watch('note', async (ref, view) => {
  current = ref
  if (!ref) {
    shown.textContent = 'No note'
    return
  }
  const about = await flab.describe('acme/note')
  const note = await view.read(ref).catch(() => undefined)
  shown.textContent = (about?.title ?? 'Something') + ': ' + (note?.data.text ?? 'gone')
})
flab.on('acme/note.finished', ({ data }) => {
  heard.textContent = 'Heard ' + ++times + ': ' + data.text
})
const attempts: Record<string, () => Promise<unknown>> = {
  'Pass on': () => flab.request('acme/note.pass', current as never, { to: 'kim' }),
  'Burn it': () => flab.request('acme/note.burn', current as never),
  Write: () => flab.create('acme/note', { text: 'Mine' }),
  Tell: () => flab.publish('acme/note.finished', current as never),
  Before: async () => ({ result: (await flab.events()).map(({ data }) => data.text).join(', ') }),
}
for (const [name, attempt] of Object.entries(attempts)) {
  const made = document.body.appendChild(document.createElement('button'))
  made.textContent = name
  made.onclick = async () => {
    const answer = (await attempt().catch((error) => error)) as Record<string, string>
    said.textContent = answer.message ?? [answer.result, answer.reason].filter(Boolean).join(': ')
  }
}
`,
}

/** Follows a run and selects the same one, so that two of them could follow each other. */
const mirror = {
  'extension.yaml':
    'kind: tool\ntitle: Mirror\ninputs: { run: flab/run }\nselects: { same: flab/run }\nreads: [flab/run]\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { run: 'flab/run' }; selects: { same: 'flab/run' } }>()
flab.watch('run', async (ref, view) => {
  document.body.textContent = ref ? (await view.read(ref)).title : 'No run'
  flab.select('same', ref)
})
`,
}

/** Shows one note, as its page. */
const page = {
  'extension.yaml': 'kind: tool\ntitle: Note page\ninputs: { it: acme/note }\nreads: [acme/note]\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { it: 'acme/note' } }>()
flab.watch('it', async (ref, view) => {
  document.body.textContent = ref ? 'Page of ' + (await view.read(ref)).data.text : 'Nothing'
})
`,
}

const tools = { writer, reader, mirror, page }

export function writeTool(bench: Bench, name: keyof typeof tools, change = (text: string) => text) {
  for (const [file, text] of Object.entries(tools[name]))
    bench.write(`flab/tools/${name}/${file}`, change(text))
}
