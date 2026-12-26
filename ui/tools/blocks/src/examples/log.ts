import { log } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const output = log(place, { label: 'just test' })
  output.add('running 47 tests\n46 passed, ')
  output.add('1 failed\n')
  return output
}
