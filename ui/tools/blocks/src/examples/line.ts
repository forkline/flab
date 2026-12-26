import { line } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const cost = line(place, { label: 'Cost per day', format: 'money', currency: 'USD' })
  cost.show([
    { time: '2026-12-17', value: 1.4 },
    { time: '2026-12-18', value: 2.1 },
    { time: '2026-12-19', value: null },
    { time: '2026-12-20', value: 1.9 },
    { time: '2026-12-21', value: 3.6 },
    { time: '2026-12-22', value: 3.05 },
  ])
  return cost
}
