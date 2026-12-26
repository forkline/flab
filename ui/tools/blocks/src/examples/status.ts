import { status } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const state = status(place)
  state.show('waiting')
  return state
}
