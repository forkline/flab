/** What a conversation is doing, in words. */
import type { Conversation } from '@forkline/flab-tool'
import { readWhen } from '@forkline/flab-tool/when'
import { visibly } from '../visibly.ts'
import type { FoundIn } from './source.ts'

export const sizeOf = (bytes: number | undefined) => {
  if (bytes === undefined) return 'gone'
  if (bytes < 1_000) return `${bytes} bytes`
  if (bytes < 1_000_000) return `${Math.round(bytes / 1_000)} kB`
  return bytes < 1e9 ? `${(bytes / 1e6).toFixed(1)} MB` : `${(bytes / 1e9).toFixed(1)} GB`
}

export const works = ({ state }: Conversation) => state === 'working' || state === 'asking'

/** A turn runs, or what one began. Not while Flab only starts the engine for what waits. */
export const hasTurn = ({ agents, runs_on }: Conversation) => {
  const main = agents?.find((one) => !one.parent)?.state
  return main === 'working' || main === 'waiting' || main === 'asking' || !!runs_on?.by_itself
}

/** The core's reasons begin with a small letter and have no full stop. */
export const reasonOf = (text: string) => visibly(text).replace(/[.\s]+$/, '')

/** Whether the runner holds a message because the engine doesn't take the chosen model. */
export const refusesModel = (reason: string | undefined) =>
  reason?.startsWith("the engine doesn't take the model ") ?? false

/** The same for the level of effort that it is to take. */
export const refusesEffort = (reason: string | undefined) =>
  reason?.startsWith("the engine doesn't take the effort ") ?? false

const refusesMode = (reason: string | undefined) =>
  /^the engine doesn't (take|go back to) the mode /.test(reason ?? '')

/** The message waits, because the field said something else about the mode. */
export const beganOtherwise = (reason: string | undefined) =>
  reason?.startsWith('the engine began in the mode ') ?? false

/** The same, and there is no mode any more to send it in. */
const hasNoModesNow = (reason: string | undefined) =>
  reason?.startsWith('the engine has no modes now') ?? false

/** The engine opened a session and then something was refused, so what it offers is known. */
export const hasJustSaid = (reason: string | undefined) =>
  hasNoModesNow(reason) || refusesMode(reason) || refusesModel(reason) || refusesEffort(reason)

/**
 * What a person can do about an engine that doesn't start, lets nobody in or lacks a model.
 * `hasModes`: there is a list of modes beside the model. `isPicked`: they chose one for what waits,
 * which a model doesn't send then.
 */
export function helpFor(reason: string, hasModes: boolean, isPicked: boolean) {
  if (beganOtherwise(reason))
    return `The button says in which mode it goes.${hasModes ? ' You can first choose another one beside the model.' : ''}`
  if (hasNoModesNow(reason) || (refusesMode(reason) && !hasModes))
    return 'Take it back, and begin a new conversation with it.'
  if (refusesModel(reason))
    return isPicked
      ? 'Choose another model in the field, and then press the button that names the mode.'
      : 'Choose another model in the field, and your message goes with that one.'
  if (refusesEffort(reason))
    return isPicked
      ? 'Choose another effort in the list of the model, and then press the button that names the mode.'
      : 'Choose another effort in the list of the model, and your message goes with that one.'
  if (refusesMode(reason))
    return 'Choose a mode beside the model, and then send your message in that one.'
  if (/could not start/i.test(reason))
    return 'Flab starts the engine with a command from settings.json. Is it installed, and does the command work in a terminal?'
  if (/sign(ed)?.?in|log(ged)?.?in|auth|credential|api.?key|unauthor|\b401\b/i.test(reason))
    return 'You may have to sign in. Start the engine in a terminal, sign in there, and send your message again.'
}

/** What a person said that this version of Flab can't read is still in the file. */
export const unreadOf = (lines: number) =>
  `${lines === 1 ? 'One line' : `${lines} lines`} of what was said here can’t be read, so Flab neither shows nor sends it. It is still in said.jsonl.`

/** Whether the page around it says the state already, so that a sentence about it is only for the ear. */
export const saysNothing = ({ state, closing, held, lost, runs_on, turn = 0 }: Conversation) =>
  state !== undefined &&
  !closing &&
  !held &&
  !lost &&
  (state !== 'working' || (turn > 0 && !runs_on?.by_itself && !runs_on?.commands.length))

export function statusOf(talk: Conversation): string {
  const { state, runner, turn = 0, reason, held, lost, waiting = [], place, open = [] } = talk
  if (talk.closing === 'delete') return 'It is being deleted.'
  if (talk.closing === 'remove_copy')
    return 'Its private copy was removed. You can read it, but not go on.'
  if (state === undefined) return 'Flab can’t read the folder of this conversation.'
  if (state === 'asking')
    return open.length === 1 ? 'It waits for your answer.' : `It waits for ${open.length} answers.`
  if (state === 'working') {
    const { runs_on } = talk
    if (runs_on?.by_itself) return 'It goes on by itself.'
    if (runs_on?.commands.length) {
      const one = runs_on.commands.length === 1
      const what = one ? 'A command still runs' : 'Commands still run'
      const since = readWhen(runs_on.since)?.words
      const from = since === undefined ? '' : `, since ${since}`
      return `${what} in the background${from}: ${runs_on.commands.map(visibly).join(', ')}. “Stop” ends it.`
    }
    if (turn > 0) return 'It works.'
    return place?.type === 'copy'
      ? 'Flab makes the private copy and starts the engine.'
      : 'Flab starts the engine.'
  }
  if (held && waiting.length > 0) {
    const what = waiting.length === 1 ? 'Your message' : 'Your messages'
    if (beganOtherwise(held) || hasNoModesNow(held))
      return `${what} ${waiting.length === 1 ? 'waits' : 'wait'}: ${reasonOf(held)}.`
    return lost
      ? `This conversation can’t go on: ${reasonOf(held)}. You can still read it, and begin a new one.`
      : `${what} can’t be sent: ${reasonOf(held)}.`
  }
  if (state === 'interrupted')
    return `It was interrupted: ${reasonOf(reason ?? 'nobody knows why')}. Your next message starts the engine again.`
  if (lost) return `The engine couldn’t load this conversation again: ${reasonOf(lost)}.`
  if (!runner) return 'It’s your turn. No engine is running, and your next message starts it again.'
  return 'It’s your turn.'
}

type Hit = FoundIn['hits'][number]
const whose = { title: 'Title', message: 'You wrote', answer: 'The engine wrote' }
/** Whose words a search found. */
export const whoWrote = (hit: Hit) =>
  !hit.below ? whose[hit.kind] : hit.by ? `${visibly(hit.by)} wrote` : 'An agent below wrote'

/** The last letters of a text, from the beginning of a word on. */
function endOf(text: string, most: number) {
  const letters = [...text]
  if (letters.length <= most) return text
  if (most === 0) return ''
  const end = letters.slice(-most).join('')
  return end.slice(end.indexOf(' ') + 1)
}

/** How many letters to show before the words that were found, where there is less and less room. */
export const roomBefore = [24, 12, 6, 0] as const

/**
 * What a search found, for one short line: of what is before the words only the end, with so many
 * letters, so that they are on the screen. Nothing in it can look like anything else.
 */
export function nearWords(text: Hit['text'], before: number): { text: string; found: boolean }[] {
  return text.map(({ text, found }, at) => {
    const line = text.replace(/\s+/g, ' ')
    if (at > 0 || found) return { text: visibly(line), found: found === true }
    const end = endOf(line, before)
    return { text: `${end === line ? '' : '…'}${visibly(end)}`, found: false }
  })
}
