import { text } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const answer = text(place)
  answer.show(
    'Rounding happens **once**, on the final amount. See [the issue](https://example.com/issues/41).',
  )
  return answer
}
