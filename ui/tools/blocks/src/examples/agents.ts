import { agents } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const map = agents(place, { label: 'Agents' })
  map.show([
    { id: '1', title: 'Foreman', state: 'waiting' },
    { id: '2', parent: '1', title: 'Find callers', state: 'done' },
    { id: '3', parent: '1', title: 'Change shop', state: 'working', doing: 'Edit checkout.ts' },
    { id: '4', parent: '3', title: 'Run tests', state: 'working', doing: 'pnpm test shop' },
    { id: '5', parent: '1', title: 'Change billing', state: 'asking', asks: 'Run pnpm migrate?' },
  ])
  return map
}
