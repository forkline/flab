import { type Asker, type Conversation, calm, type Entry, format, plain } from '@forkline/flab-tool'

type Of<T extends Entry['type']> = Extract<Entry, { type: T }>

export const toolStates: Record<Of<'tool'>['state'], string> = {
  pending: 'Not started',
  in_progress: 'Running',
  completed: 'Done',
  failed: 'Failed',
  stopped: 'Stopped',
  unknown: 'Nobody saw its end',
}

export const agentStates: Record<Of<'agent'>['state'], string> = {
  queued: 'Queued',
  starting: 'Starting',
  working: 'Working',
  waiting: 'Waiting',
  asking: 'Asks you',
  done: 'Done',
  failed: 'Failed',
  stopped: 'Stopped',
  unknown: 'Nobody saw its end',
}

const requestStates: Record<string, string> = {
  answered: 'Answered',
  skipped: 'Skipped',
  cancelled: 'Not needed any more',
  lost: 'Nobody can answer it any more',
}

export function requestState(entry: Of<'permission' | 'form'>) {
  if (entry.state === 'open') return 'Asks you'
  if ('remembered' in entry && entry.remembered) return 'Allowed before'
  const name = nameOf(entry.by)
  if (entry.state === 'allowed') return `${name} allowed`
  if (entry.state === 'refused') return `${name} didn’t allow`
  return (requestStates[entry.state] ?? entry.state) + (name === 'You' ? '' : ` by ${name}`)
}

/** Whose message it is. */
export function nameOf(by: Asker | undefined) {
  if (by?.who === 'agent') return 'An agent'
  if (by?.who === 'tool') return `The tool ${plain(by.claimed_name)}`
  return by?.who === 'flab' ? 'Flab' : 'You'
}

/** In the person’s own clock, with the day if it isn’t the one on which it was said. */
function until({ at, until }: Of<'note'>) {
  const end = new Date(until ?? '')
  if (Number.isNaN(end.getTime())) return 'Limit reached'
  const time = end.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
  if (end.toDateString() === new Date(at).toDateString()) return `Limit until ${time}`
  const day = end.toLocaleDateString('en-GB', { day: 'numeric', month: 'short' })
  return `Limit until ${day}, ${time}`
}

export function noteOf(note: Of<'note'>) {
  const { what, text, by } = note
  const more = text ? `: ${plain(text)}` : '.'
  switch (what) {
    case 'turn_failed':
      return `It failed${more}`
    case 'interrupted':
      return `It was interrupted${more}`
    case 'stopped':
      return `${nameOf(by)} stopped it${more}`
    case 'session_lost':
      return `The engine couldn’t load this conversation again${more}`
    case 'no_tools':
      return `The agent began without Flab’s tools${more}.`
    case 'model':
      return `${text ? plain(text) : 'Another model'} from here on`
    case 'branch':
      return `The branch ${text ? plain(text) : ''} was made`
    case 'branch_failed':
      return `No branch was made${more}`
    case 'summary':
      return 'Summarized here'
    case 'limit':
      return until(note)
    case 'task':
      return `What it was given to do${more}`
  }
}

export const seconds = (value: number | undefined) =>
  value === undefined ? undefined : format(calm(value), { format: 'duration' })

/** Under a message that went to a service that hasn't listed it. */
export const marks: Record<NonNullable<Of<'message'>['mark']>, string> = {
  sending: 'Sending…',
  next_turn: 'Read with the next turn',
  unknown: 'Nobody knows whether it arrived',
}

export const reports: Record<Of<'report'>['what'], string> = {
  pull_request: 'pull request',
  result: 'result',
  error: 'error',
}

/** For one that goes on elsewhere, which is never to be taken for one of this computer. */
export function aboutThere({ there }: Pick<Conversation, 'there'>) {
  if (!there) return ''
  const { service, container, seen, word, can } = there
  return [
    `☁ Runs on ${plain(service)}`,
    // Where something can be sent, the line below the conversation says where.
    !can?.length && container && plain(container),
    word && plain(word).replaceAll('_', ' '),
    seen &&
      `as of ${new Date(seen).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })}`,
  ]
    .filter(Boolean)
    .join(' · ')
}

/** What somebody has to know before they read. How it goes on is said at Flab's field. */
export const noticesOf = ({ problems }: Pick<Conversation, 'problems'>) => problems.map(plain)
