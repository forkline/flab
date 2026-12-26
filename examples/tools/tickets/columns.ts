/** What makes the columns, and in which one a ticket is. */
import type { Ticket } from '@forkline/flab-tool'
import { names, type Progress } from './progress.ts'

export const ways = {
  progress: 'Progress',
  label: 'Label with a prefix',
  milestone: 'Milestone',
  person: 'Person',
  repository: 'Repository',
  status: 'Status in a GitHub Project',
} as const
export type Way = keyof typeof ways

/** Only GitHub has these, and only if its connection says so. */
interface GitHub {
  status?: string
  statuses?: string[]
}
const gitHub = (ticket: Ticket) => ticket.more?.github as GitHub | undefined

/** What a ticket has of this. With more than one, the first says the column. */
function valuesOf(way: Way, ticket: Ticket, progress: Progress, prefix: string) {
  switch (way) {
    case 'progress':
      return [progress.name]
    case 'label':
      return ticket.labels
        ?.filter((name) => name.startsWith(prefix) && name !== prefix)
        .map((name) => name.slice(prefix.length))
    case 'milestone':
      return ticket.milestone === null ? [] : ticket.milestone && [ticket.milestone]
    case 'person':
      return ticket.people
    case 'repository':
      return ticket.container && [ticket.container]
    case 'status': {
      const status = gitHub(ticket)?.status
      return status ? [status] : []
    }
  }
}

const without: Partial<Record<Way, string>> = {
  label: 'No such label',
  milestone: 'No milestone',
  person: 'Nobody',
  status: 'No status',
}
const unknown = 'Not known'

export function columnOf(way: Way, ticket: Ticket, progress: Progress, prefix: string) {
  const values = valuesOf(way, ticket, progress, prefix) || undefined
  const [column = without[way] ?? unknown, ...others] = values ?? [unknown]
  return { column, others }
}

/** The columns that are always there. The block adds the others after them. */
export function orderOf(way: Way, columns: readonly string[], tickets: readonly Ticket[]) {
  if (way === 'progress') return names
  const first = [unknown, without[way]].filter((name) => name && columns.includes(name)) as string[]
  if (way !== 'status') return first
  // Other projects can have other words.
  return [...new Set([...first, ...tickets.flatMap((ticket) => gitHub(ticket)?.statuses ?? [])])]
}
