import type { There } from '@forkline/flab-tool'

const states = {
  queued: 'Queued',
  starting: 'Starting',
  working: 'Works',
  waiting: 'Waits',
  asking: 'Asks you',
  done: 'Finished',
  failed: 'Failed',
  stopped: 'Stopped',
  unknown: 'Nobody knows what it does',
} as const

/** In Flab's word, and the service's own where that says more. Where it is, the line below says. */
export function stateOfThere({ state, word, hold }: There, cancelAsked: boolean) {
  if (cancelAsked) return 'Asked to cancel'
  if (word === 'cancelled') return 'Cancelled'
  if (hold) return 'On hold'
  if (word === 'stopped') return 'Stopped'
  return state ? states[state] : ''
}

/** The time of day, or the day too if it was another one. */
export function since(time: string) {
  const then = new Date(time)
  const clock = then.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
  if (then.toDateString() === new Date().toDateString()) return clock
  return `${then.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })}, ${clock}`
}
