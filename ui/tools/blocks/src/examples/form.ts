import { form } from '@forkline/flab-tool'

export default (place: HTMLElement) => {
  const item = form(place, {
    label: 'New work item',
    fields: [
      { name: 'title', required: true },
      { name: 'limit', label: 'Limit in USD', type: 'number' },
    ],
    submit: 'Add',
    onSubmit: ({ title }) => (title === 'Test' ? { title: 'Say what should change.' } : undefined),
  })
  item.show({ limit: 5 })
  return item
}
