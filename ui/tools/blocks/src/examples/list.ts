import { list } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const runs = list(place, { label: 'Runs' })
  runs.show([
    { title: 'Fix receipt rounding', note: 'feature, 14 min', state: 'waiting' },
    { title: 'Export invoices as CSV', note: 'solo, 9 min', state: 'succeeded' },
    { title: 'Update dependencies', note: 'update, 11 min', state: 'failed' },
  ])
  return runs
}
