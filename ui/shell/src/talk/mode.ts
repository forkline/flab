/**
 * The mode in which a conversation will begin, as far as Flab knows it, in words. What the field
 * says here goes with the first message, which waits if the engine then begins in another one. See
 * `docs/decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own`.
 */
import { quoted, visibly } from '../visibly.ts'
import type { Begins, EngineAbout, Mode, NewPlace, ShownMode, Where } from './source.ts'

const ASKS: Record<string, string> = {
  changes: 'Asks before changes',
  files: 'Changes files without asking',
  never: 'Never asks',
}

const nameOf = ({ mode, name }: Mode) => name ?? mode

/**
 * How much the engine asks, always in words of Flab. An engine or a repository gives a mode its name,
 * which could read like one of these, so a name alone never stands for them.
 */
export function lastModeOf(mode: Mode) {
  const { asks = '' } = mode
  return Object.hasOwn(ASKS, asks) ? ASKS[asks] : `${unsaid} (its mode ${quoted(nameOf(mode))})`
}

export const unsaid = 'Unknown how much it asks'

/** The mode of the engine’s own settings. `isHere` if it began so in this place, and not elsewhere. */
export interface OwnMode {
  /** Missing if Flab never heard it. */
  begins: Begins | undefined
  isHere: boolean
}

/** What counts is the last session in the same place, and then the one without any project. */
export function ownModeOf(
  engine: string,
  about: EngineAbout | undefined,
  type: NewPlace['type'] | undefined,
  where: Where | undefined,
): OwnMode {
  const known = about?.begins
  const inRepository = where?.begins?.[engine]
  const here =
    type === 'empty'
      ? known?.empty
      : type === 'copy'
        ? inRepository?.copy
        : type && inRepository?.folder
  return { begins: here || (known?.empty ?? known?.last), isHere: !!here }
}

/** How much a mode asks, as the field says it. */
export const plainly = (mode: Mode) =>
  mode.asks === 'never' ? 'Asks nothing' : (lastModeOf(mode) ?? '')

const DOES: Record<string, string> = {
  changes: 'Asks you before it changes something',
  files: 'Changes files by itself, and asks before the rest',
  never: 'Does everything by itself, without a question',
}

/**
 * What a mode does, in one line: in Flab's words if the engine says how much it asks, and else in the
 * engine's. Those stand in quotes, because they are no promise of Flab.
 */
export function doesIn({ asks = '', description }: Mode) {
  if (Object.hasOwn(DOES, asks)) return DOES[asks] as string
  return description ? quoted(description) : unsaid
}

/** The engine says how much it asks in it, in a way that Flab has words for. */
export const saysHowMuch = ({ asks = '' }: Pick<Mode, 'asks'>) => Object.hasOwn(ASKS, asks)

/** On the button that sends what waits, with the name to tell modes apart that ask the same. */
export function sendsIn(mode: Mode, messages: number) {
  const what = messages === 1 ? 'Send it' : messages === 2 ? 'Send both' : `Send all ${messages}`
  const name = Array.from(nameOf(mode))
  const cut = name.length > 30 ? `${name.slice(0, 29).join('')}…` : name.join('')
  const says = saysHowMuch(mode) ? plainly(mode) : unsaid
  const asks = says.charAt(0).toLowerCase() + says.slice(1)
  const isSaid = saysHowMuch(mode) && cut.toLowerCase() === asks
  return `${what} in ${quoted(cut)}${isSaid ? '' : ` (${asks})`}`
}

/** What goes with the first message. */
export function shownOf({ begins }: OwnMode): ShownMode {
  if (!begins) return { type: 'unknown' }
  const { mode } = begins
  if (!mode) return { type: 'none' }
  return {
    type: 'mode',
    mode: mode.mode,
    ...(mode.asks !== undefined && { asks: mode.asks }),
    words: plainly(mode),
  }
}

/** The same in the field. */
export function wordsOf(shown: ShownMode) {
  if (shown.type === 'unknown') return 'Mode not known yet'
  return shown.type === 'none' ? 'No modes' : visibly(shown.words)
}

/** Where “Mode” stands before it and the whole of it below. */
export function shortly(shown: ShownMode) {
  if (shown.type === 'unknown') return 'not known yet'
  if (shown.type === 'none') return 'none'
  return saysHowMuch(shown) ? visibly(shown.words) : unsaid.toLowerCase()
}

/** The words again, which a narrow list can cut above, how sure they are, and what if they are wrong. */
export function sureness(engine: string, shown: ShownMode, isHere: boolean) {
  const words = wordsOf(shown)
  if (shown.type === 'unknown')
    return `${words}: Flab hears it when ${engine} starts. If ${engine} then says that it doesn’t always ask before changes, your message waits for you. If it doesn’t say how much any of its modes asks, your message goes.`
  const what = shown.type === 'none' ? 'it had none' : 'it began so'
  const where = isHere
    ? 'here the last time.'
    : 'the last time that Flab heard it, in another place. A project can have settings of its own.'
  return `${words}: ${what} ${where} If it begins in another mode, your message waits for you.`
}
