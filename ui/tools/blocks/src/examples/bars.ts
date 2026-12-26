import { bars } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const cost = bars(place, {
    label: 'Cost today',
    name: 'factory',
    format: 'money',
    currency: 'USD',
  })
  cost.show([
    { factory: 'feature', value: 2.22 },
    { factory: 'solo', value: 0.47 },
    { factory: 'update', value: 0.36 },
  ])
  return cost
}
