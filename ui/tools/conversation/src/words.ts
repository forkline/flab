import { type Asker, type Conversation, calm, type Entry, format, plain } from '@forkline/flab-tool'

type Of<T extends Entry['type']> = Extract<Entry, { type: T }>

export const toolStates: Record<Of<'tool'>['state'], string> = {
  pending: 'Not started',
  in_progress: 'Running',
  completed: 'Done',
  failed: 'Failed',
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
  allowed: 'Allowed',
  refused: 'Not allowed',
  answered: 'Answered',
  skipped: 'Skipped',
  cancelled: 'Not needed any more',
  lost: 'Nobody can answer it any more',
}

export function requestState(entry: Of<'permission' | 'form'>) {
  if (entry.state === 'open') return 'Asks you'
  if ('remembered' in entry && entry.remembered) return 'Allowed before'
  return requestStates[entry.state] ?? entry.state
}

/** Whose message it is. */
export function nameOf(by: Asker | undefined) {
  if (by?.who === 'agent') return 'An agent'
  if (by?.who === 'tool') return `The tool ${plain(by.claimed_name)}`
  return by?.who === 'flab' ? 'Flab' : 'You'
}

export function noteOf({ what, text, by }: Of<'note'>) {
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
      return `Model${more}`
    case 'branch':
      return `A branch was made${more}`
    case 'branch_failed':
      return `No branch was made${more}`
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

/** The state in a list, the most urgent first. */
export function stateOf({ state }: Pick<Conversation, 'state'>) {
  if (state === 'asking') return 'Asks you'
  if (state === 'working') return 'Works'
  if (state === 'interrupted') return 'Interrupted'
  return state === 'ready' ? 'Your turn' : 'Can’t be read'
}

/** What somebody has to know before they read or write. */
export function noticesOf(talk: Conversation): string[] {
  const { place, state, reason, held, lost, waiting = [], problems } = talk
  const messages = waiting.length === 1 ? '1 message' : `${waiting.length} messages`
  const why = (text: string) => plain(text).replace(/[.\s]+$/, '')
  const notices: (string | false | undefined)[] = [
    place?.type === 'folder' && `It works in your own folder, ${plain(place.path)}.`,
    lost && `It can’t go on: the engine couldn’t load it again. ${why(lost)}.`,
    state === 'interrupted' && `Interrupted: ${why(reason ?? 'nobody knows why')}.`,
    waiting.length > 0 &&
      (held && held !== lost
        ? `${messages} can’t be sent: ${why(held)}.`
        : `${messages} ${waiting.length === 1 ? 'waits' : 'wait'} to be sent.`),
    ...problems.map(plain),
  ]
  return notices.filter((notice) => typeof notice === 'string')
}
