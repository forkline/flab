import '@forkline/flab-tool/base.css'
import './style.css'
import { connect, form, log, type Ref } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { pod: 'k8s/pod' } }>()
let pod: Ref | null = null

const lines = log(document.body, { label: 'Log', keep: 50_000 })
const note = form(document.body, {
  label: 'Tell the other tools',
  submit: 'Tell the others',
  fields: [
    { name: 'text', label: 'What do you see?', hint: 'Or select it in the log.', required: true },
  ],
  onSubmit: async ({ text }) => {
    if (!pod) return { text: 'Select a pod first.' }
    await flab.publish('k8s/pod.noticed', pod, { text })
    note.show({ text: '' })
  },
})
note.show({ text: '' })

document.addEventListener('selectionchange', () => {
  const selection = getSelection()
  const text = selection?.toString().trim()
  if (text && lines.element.contains(selection?.anchorNode ?? null)) note.show({ text })
})

flab.watch('pod', async (selected, view) => {
  pod = selected
  lines.change({ empty: selected ? 'It hasn’t printed anything.' : 'Select a pod.' })
  if (!selected) return lines.show([])
  lines.loading()
  // When another pod is selected, this command ends, and nothing of it arrives any more.
  const answer = await view.run('logs', { pod: selected.id }, { onText: lines.add })
  if (answer.result === 'done') lines.add('\nThis is the end of the log.\n')
  else lines.fail('The log can’t be followed any more.', answer.reason)
})
