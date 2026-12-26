import { timeline } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const today = timeline(place, { label: 'Runs today', now: '2026-12-23T10:30' })
  today.show([
    {
      title: 'Fix rounding',
      start: '2026-12-23T09:02',
      end: '2026-12-23T09:16',
      state: 'succeeded',
    },
    {
      title: 'Retry webhooks',
      start: '2026-12-23T09:40',
      end: '2026-12-23T10:05',
      state: 'failed',
    },
    { title: 'Split module', start: '2026-12-23T10:10', state: 'running' },
  ])
  return today
}
