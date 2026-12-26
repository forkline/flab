import { number } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const cost = number(place, { label: 'Cost today', format: 'money', currency: 'USD' })
  cost.show(3.05)
  return cost
}
