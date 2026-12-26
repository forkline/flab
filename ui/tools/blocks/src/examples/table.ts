import { table } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const pods = table(place, { label: 'Pods', columns: ['name', 'restarts'] })
  pods.show([
    { name: 'billing-api', restarts: 0 },
    { name: 'billing-worker', restarts: 7 },
    { name: 'webhook-sender', restarts: null },
  ])
  return pods
}
