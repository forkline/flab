/** What a conversation is doing, in words. */
import { type Conversation, readWhen } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'
import type { EngineCheck } from './source.ts'

export const sizeOf = (bytes: number | undefined) => {
  if (bytes === undefined) return 'gone'
  if (bytes < 1_000) return `${bytes} bytes`
  return bytes < 1_000_000 ? `${Math.round(bytes / 1_000)} kB` : `${(bytes / 1e6).toFixed(1)} MB`
}

const ASKS: Record<string, string> = {
  changes: 'Asks before changes',
  files: 'Changes files without asking',
  never: 'Never asks',
}

/** How much the engine asks, in words, with its own word for the mode behind them. */
export function modeOf({ mode, name, asks = '' }: NonNullable<Conversation['mode']>) {
  return Object.hasOwn(ASKS, asks)
    ? `${ASKS[asks]} (${visibly(mode)})`
    : `Mode: ${visibly(name ?? mode)}`
}

/** The same, without the engine's word, for before it starts. */
export function lastModeOf({ mode, name, asks = '' }: NonNullable<Conversation['mode']>) {
  return Object.hasOwn(ASKS, asks) ? ASKS[asks] : visibly(name ?? mode)
}

/** What differs between engines, before somebody writes to one. */
export function engineWords(kind: string | undefined) {
  if (kind === 'claude')
    return 'Claude Code asks before it changes something, unless its mode or your rules allow it. After “No” it goes on without that. It never asks whether you trust a folder, so the hooks and MCP servers of a repository run. Flab names them above if there are any. Its costs are list prices, also with a subscription. By default it removes its own files of a conversation after 30 days. Then the conversation can’t go on, and its text stays here.'
  if (kind === 'opencode')
    return 'OpenCode asks about very little unless you set it up. “No” ends its turn.'
  return 'The engine decides what it asks you before it does something.'
}

export function checkOf({ version, tried, signed_in }: EngineCheck) {
  if (!version) return 'Flab couldn’t run Claude Code.'
  const parts = [`Claude Code ${visibly(version)}`]
  if (signed_in === false) parts.push('not signed in')
  else parts.push(signed_in ? 'signed in' : 'Flab couldn’t tell whether it is signed in')
  if (!tried.includes(version)) parts.push(`Flab was tried with ${tried.join(', ')}`)
  return parts.join(' · ')
}

export const works = ({ state }: Conversation) => state === 'working' || state === 'asking'

/** A turn runs, or what one began. Not while Flab only starts the engine for what waits. */
export const hasTurn = ({ agents, runs_on }: Conversation) => {
  const main = agents?.find((one) => !one.parent)?.state
  return main === 'working' || main === 'waiting' || main === 'asking' || !!runs_on?.by_itself
}

/** The core's reasons begin with a small letter and have no full stop. */
const reasonOf = (text: string) => visibly(text).replace(/[.\s]+$/, '')

/** Whether the runner holds a message because the engine doesn't take the chosen model. */
export const refusesModel = (reason: string | undefined) =>
  reason?.startsWith("the engine doesn't take the model ") ?? false

/** What a person can do about an engine that doesn't start, lets nobody in or lacks a model. */
export function helpFor(reason: string) {
  if (refusesModel(reason))
    return 'Choose another model in the field, and your message goes with that one.'
  if (/could not start/i.test(reason))
    return 'Flab starts the engine with a command from settings.json. Is it installed, and does the command work in a terminal?'
  if (/sign(ed)?.?in|log(ged)?.?in|auth|credential|api.?key|unauthor|\b401\b/i.test(reason))
    return 'You may have to sign in. Start the engine in a terminal, sign in there, and send your message again.'
}

/** What a person said that this version of Flab can't read is still in the file. */
export const unreadOf = (lines: number) =>
  `${lines === 1 ? 'One line' : `${lines} lines`} of what was said here can’t be read, so Flab neither shows nor sends it. It is still in said.jsonl.`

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
