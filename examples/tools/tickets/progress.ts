import type { RunSummary, Ticket, TicketChange } from '@forkline/flab-tool'

export const names = ['To do', 'In progress', 'Needs you', 'In review', 'Done'] as const

export interface Progress {
  name: (typeof names)[number]
  /** What put it there, and what that means. */
  fact: string
  tone: 'good' | 'attention' | 'bad' | 'running' | 'quiet'
  /** The pull request or the run that the fact is about. */
  change?: TicketChange
  run?: RunSummary
}

/** `runs` are those of the work item that was made from the ticket. */
type Line = (ticket: Ticket, runs: readonly RunSummary[]) => Progress | undefined

/** The first line that fits counts. Another source of facts is one more line. */
const lines: Line[] = [
  ({ state, reason }) => {
    if (state !== 'closed') return
    const fact = reason === 'not_planned' ? 'Closed as not planned' : 'Closed'
    return { name: 'Done', fact, tone: 'quiet' }
  },
  aboutRuns('Needs you', 'attention', ({ state }) => {
    if (state === 'waiting') return 'A run asks you something'
    if (state === 'unknown') return 'A run stopped half way'
  }),
  about('Needs you', 'attention', ({ asks_me }) => (asks_me ? 'Review wanted' : undefined)),
  about('Needs you', 'bad', ({ mine, checks }) =>
    mine && checks === 'failed' ? 'Checks failed' : undefined,
  ),
  about('In review', 'running', ({ draft, checks, review }) => {
    if (draft) return
    if (checks === 'failed') return 'Checks failed'
    if (review === 'changes_wanted') return 'Changes wanted'
    if (draft === undefined) return 'Not known if it’s a draft'
    if (review === 'approved') return 'Approved'
    if (checks === 'passed') return 'Checks passed'
    return review === 'waiting' ? 'Waits for a review' : 'Review not known'
  }),
  aboutRuns('In progress', 'running', ({ state }) => {
    if (state === 'running' || state === 'queued') return 'A run works on it'
  }),
  about('In progress', 'quiet', ({ draft }) => (draft ? 'Draft' : undefined)),
]

/** A line about the first open pull request that `say` has something to say about. */
function about(
  name: Progress['name'],
  tone: Progress['tone'],
  say: (change: TicketChange) => string | undefined,
): Line {
  return (ticket) => {
    for (const change of ticket.changes ?? []) {
      const fact = change.state === 'open' ? say(change) : undefined
      if (fact) return { name, fact: `${fact}: ${shortId(change.id, ticket)}`, tone, change }
    }
  }
}

/** The same for the first run. */
function aboutRuns(
  name: Progress['name'],
  tone: Progress['tone'],
  say: (run: RunSummary) => string | undefined,
): Line {
  return (_, runs) => {
    for (const run of runs) {
      const fact = say(run)
      if (fact) return { name, fact, tone, run }
    }
  }
}

/** `#318` for `acme/shop#318`, where the repository is said anyway. */
export const shortId = (id: string, { container }: Ticket) =>
  container && id.startsWith(container) ? id.slice(container.length) || id : id

export function progressOf(ticket: Ticket, runs: readonly RunSummary[] = []): Progress {
  for (const line of lines) {
    const found = line(ticket, runs)
    if (found) return found
  }
  const fact = ticket.changes ? 'No open pull request' : 'Pull requests not known'
  return { name: 'To do', fact, tone: 'quiet' }
}
