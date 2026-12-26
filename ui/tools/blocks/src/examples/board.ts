import { board } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const runs = board(place, { label: 'Runs', columns: 'state', order: ['running', 'waiting'] })
  runs.show([
    { title: 'Fix receipt rounding', note: 'feature, 14 min', state: 'waiting' },
    { title: 'Retry failed webhooks', note: 'solo, 2 min', state: 'running' },
    { title: 'Update dependencies', note: 'update, 11 min', state: 'failed' },
  ])
  return runs
}
