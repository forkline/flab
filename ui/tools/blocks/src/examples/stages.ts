import { stages } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const factory = stages(place, { label: 'feature' })
  factory.show({
    start: 'build',
    stages: {
      build: {
        worker: 'builder',
        checks: ['test', 'lint'],
        next: { passed: 'review', failed: 'build' },
      },
      review: { worker: 'reviewer', next: { approved: 'ship', changes: 'build' } },
      ship: { ask: 'Accept this change?', next: { accept: 'done', reject: 'build' } },
    },
  })
  return factory
}
