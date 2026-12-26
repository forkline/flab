import '@forkline/flab-tool/base.css'
import { connect, table } from '@forkline/flab-tool'

interface Row {
  stage: string
  cost: number
  part: number | null
}

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const stages = table<Row>(document.body, {
  label: 'Cost by stage',
  id: 'stage',
  columns: [
    { field: 'stage', title: 'Stage' },
    { field: 'cost', title: 'Cost', format: 'money', currency: 'USD' },
    { field: 'part', title: 'Of the whole', format: 'percent' },
  ],
  empty: 'Choose a run in which an agent has worked.',
})

flab.watch('run', async (run, view) => {
  if (!run) return stages.show([])
  if (!view.isUpdate) stages.loading()
  const { visits } = await view.read(run)
  // A stage can have several visits.
  const costs = new Map<string, number>()
  for (const { stage, usage } of visits) {
    if (usage?.cost) costs.set(stage, (costs.get(stage) ?? 0) + usage.cost.amount)
  }
  const whole = [...costs.values()].reduce((sum, cost) => sum + cost, 0)
  stages.show(
    [...costs].map(([stage, cost]) => ({ stage, cost, part: whole ? cost / whole : null })),
  )
})
