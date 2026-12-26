import { type Asker, format, readWhen, type Work, type WorkChange } from '@forkline/flab-tool'

/** The names of the fields that a person can change, as they are on the screen. */
export const names: Record<string, string> = {
  text: 'Text',
  product: 'Product',
  next_step: 'Next step',
  waiting_for: 'Waiting for',
  look_again: 'Look again',
  state: 'State',
  part_of: 'Part of',
  links: 'Links',
}

export const time = (at?: string) => format(at, { format: 'time' })

/** Says only what Flab knows about who asked, to go after what was done. */
export function by(asker?: Asker) {
  switch (asker?.who) {
    case 'person':
      return 'on this page'
    case 'tool':
      return `on this page, with the tool ${asker.claimed_name}`
    case 'account':
      return asker.through === 'command' ? 'with a command' : 'by a program with Flab’s token'
    case 'agent':
      return asker.run === undefined
        ? 'by an agent in a conversation'
        : `by the agent of run ${asker.run}`
    case 'flab':
      return 'by Flab'
    default:
      return 'by someone Flab doesn’t know'
  }
}

export function waiting(waits: Work['waiting_for']) {
  if (!waits) return
  if (waits.type === 'date') return readWhen(waits.date)?.words ?? waits.date
  if (waits.type === 'deployment') return `The deployment ${waits.name}`
  return waits.type === 'text' ? waits.text : waits.name
}

/** Any value of a work item in words. A newer Flab can have others. */
export function value(field: string, value: unknown): string {
  if (value === undefined || value === null) return 'nothing'
  if (field === 'links' && Array.isArray(value))
    return value
      .map((link: { title: string; url: string }) => `“${link.title}” (${link.url})`)
      .join(', ')
  if (field === 'part_of') return `the work item ${value}`
  if (field === 'waiting_for') return waiting(value as Work['waiting_for']) ?? 'nothing'
  if (typeof value !== 'string') return JSON.stringify(value)
  if (field === 'look_again') return readWhen(value)?.words ?? value
  return field === 'state' ? value : `“${value}”`
}

/** One line for each field that changed. */
export function changes({ type, fields }: WorkChange): string[] {
  if (type === 'work.created') return ['Made']
  return Object.entries(fields).map(([field, { before, after }]) => {
    if (field === 'state') return after === 'closed' ? 'Closed' : 'Opened again'
    const name = names[field] ?? field
    return `${name}: ${value(field, after)}, before: ${value(field, before)}`
  })
}
