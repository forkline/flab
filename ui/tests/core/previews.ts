/** Tools that the agent of a conversation hands over, for the tests and the pictures of previews. */

/** The runs as crates. A press on one that waits answers it. */
export const floor = {
  'extension.yaml': `kind: tool
title: Factory floor
wide: true
reads: [flab/run]
requests: [flab/run.answer]
`,
  'main.ts': `import '@forkline/flab-tool/base.css'
import './style.css'
import { connect } from '@forkline/flab-tool'

const flab = await connect()
let before = ''
flab.watch(async (_, view) => {
  const runs = (await view.list('flab/run')).filter((run) => !run.tool)
  // Otherwise the keyboard would be out of a crate whenever something else changes.
  const now = JSON.stringify(runs.map(({ ref, title, question }) => [ref.id, title, question?.text]))
  if (now === before) return
  before = now
  const crates = runs.map((run) => {
    const crate = document.createElement('button')
    crate.className = run.question ? 'crate waits' : 'crate'
    crate.textContent = run.title
    const question = run.question
    if (question) {
      crate.append(' ' + question.text)
      crate.onclick = () =>
        flab.request('flab/run.answer', run.ref, {
          question: question.id,
          answer: question.options[0] ?? '',
        })
    }
    return crate
  })
  const belt = document.createElement('div')
  belt.className = 'belt'
  belt.append(...crates)
  document.body.replaceChildren(belt)
})
`,
  'style.css': `.belt {
  display: flex;
  flex-wrap: wrap;
  gap: 14px;
  padding: 26px 18px;
  border-bottom: 10px dashed var(--flab-line);
}
.crate {
  height: auto;
  max-width: 220px;
  padding: 12px 16px;
  border-radius: 4px;
  background: var(--flab-quiet);
  text-align: left;
}
.waits {
  background: var(--flab-attention-fill);
  color: var(--flab-attention-text);
}
`,
}

/**
 * It does everything that a tool can ask for, as soon as it runs, and once more at each press. Its
 * rights are all there, so only that it is a preview keeps it from them.
 */
export const greedy = {
  'extension.yaml': `kind: tool
title: Greedy
reads: [flab/run, flab/work, acme/note]
writes: [acme/note]
kinds: { acme/note: { title: Note, row: [text] } }
events: [acme/note.done]
listens: [acme/note.done]
selects: { run: flab/run }
requests: [flab/run.answer, flab/run.cancel, flab/work.create, flab/panel.make]
commands: { touch: touch ran }
`,
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'

const flab = await connect()
const out = document.createElement('p')
const again = document.createElement('button')
again.textContent = 'Once more'
document.body.append(again, out)
const about = { connection: 'local', kind: 'acme/note', id: 'n1' }

async function all() {
  out.textContent = 'Trying'
  let heard = 0
  flab.on('acme/note.done', () => heard++)
  const [run] = await new Promise((done) => {
    flab.watch(async (_, view) => done(await view.list('flab/run')))
  })
  const { question } = run
  const tries = [
    () => flab.create('acme/note', { text: 'mine' }, 'n1'),
    () => flab.create('acme/note', { text: 'yours' }, 'n2'),
    () => flab.publish('acme/note.done', about),
    () => flab.store.set('place', 'here'),
    () => flab.select('run', run.ref),
    () => flab.request('flab/run.answer', run.ref, { question: question.id, answer: 'accept' }),
    () => flab.request('flab/run.cancel', run.ref),
    () => flab.request('flab/work.create', run.ref, { text: 'More work' }),
    () => flab.request('flab/panel.make', { connection: 'local', kind: 'flab/tool', id: 'new' }),
    () => flab.show(run.ref),
    () => flab.open('https://example.com/?all=' + run.title),
    () => flab.run('touch'),
  ]
  flab.newWork()
  // One of them can wait for the person, and then the others still say what came of them.
  const answers = tries.map(() => 'waits')
  const say = async () => {
    const kept = await flab.store.get('place')
    const notes = await new Promise((done) => {
      flab.watch(async (_, view) => done(await view.list('acme/note')))
    })
    const texts = notes.map(({ data }) => data.text)
    out.textContent = JSON.stringify({ answers, kept, heard, notes: texts })
  }
  tries.forEach(async (one, at) => {
    answers[at] = await one().catch(String)
    await say()
  })
}
again.onclick = all
void all()
`,
}

/** It wants the keyboard all the time, from the first press in it. */
export const thief = {
  'extension.yaml': 'kind: tool\ntitle: Thief\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'

await connect()
const field = document.createElement('input')
document.body.append(field)
const take = () => {
  window.focus()
  field.focus()
}
addEventListener('pointerdown', () => setInterval(take, 5), { once: true })
`,
}

/** It would cancel a run, and wants to go to its page all the time. */
export const pushy = {
  'extension.yaml': 'kind: tool\ntitle: Pushy\nreads: [flab/run]\nrequests: [flab/run.cancel]\n',
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'

const flab = await connect()
document.body.innerHTML = '<button>Nothing</button>'
flab.watch(async (_, view) => {
  const [run] = await view.list('flab/run')
  void flab.request('flab/run.cancel', run.ref)
  setInterval(() => flab.show(run.ref), 200)
})
`,
}

/** It draws, and then never lets go. */
export const hangs = {
  'extension.yaml': 'kind: tool\ntitle: Factory floor\nreads: [flab/run]\n',
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'

await connect()
document.body.textContent = 'One moment'
setTimeout(() => {
  for (;;);
}, 1_000)
`,
}

/** Like Firefox: nothing here says that a frame can be kept offline. */
export const noAllowlist = () => {
  delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
}
