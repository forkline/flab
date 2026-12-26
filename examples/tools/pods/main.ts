import '@forkline/flab-tool/base.css'
import { connect, list, type Ref } from '@forkline/flab-tool'

interface Pod {
  metadata: { name: string }
  status: { phase: string; startTime?: string }
}
interface Row {
  id: string
  state: string
  started: string | undefined
}

const flab = await connect<{ selects: { pod: 'k8s/pod' } }>()
const again = document.createElement('button')
again.textContent = 'Look again'
again.onclick = () => look()

const pods = list<Row>(document.body, {
  label: 'Pods',
  title: 'id',
  note: 'started',
  noteFormat: { format: 'time' },
  tones: { Running: 'good', Succeeded: 'quiet', Pending: 'attention', Failed: 'bad' },
  empty: 'There are no pods here.',
  actions: [{ name: 'restart', title: 'Restart' }],
  onSelect: (row) => select(row.id),
  onAction: (_, row) => restart(refOf(row.id)),
})
document.body.style.padding = 'var(--flab-space-frame)'
document.body.append(again)

const refOf = (id: string): Ref<'k8s/pod'> => ({ connection: 'local', kind: 'k8s/pod', id })

function select(id: string) {
  pods.change({ selected: id })
  void flab.select('pod', refOf(id))
}

async function look() {
  const answer = await flab.run('pods')
  if (answer.result !== 'done') return pods.fail('The pods can’t be read.', answer.reason, look)
  const { items } = JSON.parse(answer.output) as { items: Pod[] }
  pods.show(
    items.map(({ metadata, status }) => ({
      id: metadata.name,
      state: status.phase,
      started: status.startTime,
    })),
  )
}

/** Flab asks the person first. Whatever made the pod, such as a Deployment, then makes a new one. */
async function restart(pod: Ref<'k8s/pod'>): Promise<void> {
  const answer = await flab.request('k8s/pod.restart', pod)
  if (answer.result === 'declined') return
  if (answer.result !== 'done') {
    return pods.fail(`${pod.id} may not have been restarted.`, answer.reason ?? '', look)
  }
  await flab.publish('k8s/pod.restarted', pod)
  await look()
}

await look()
