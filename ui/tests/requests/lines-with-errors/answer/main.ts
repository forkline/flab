import '@forkline/flab-tool/base.css'
import { connect, log, number } from '@forkline/flab-tool'

const flab = await connect()
const count = number(document.body, { label: 'Lines with “error”' })
const lines = log(document.body, { label: 'Lines', keep: 20_000 })

let errors = 0
/** The start of a line whose end hasn't arrived yet. */
let rest = ''

function add(text: string) {
  lines.add(text)
  const all = (rest + text).split('\n')
  rest = all.pop() ?? ''
  errors += all.filter((line) => /\berror\b/i.test(line)).length
  count.show(errors)
}

flab.watch(async (_, view) => {
  errors = 0
  rest = ''
  count.show(0)
  lines.show([])
  const answer = await view.run('lines', {}, { onText: add })
  if (answer.result !== 'done') lines.fail('The lines can’t be followed any more.', answer.reason)
})
