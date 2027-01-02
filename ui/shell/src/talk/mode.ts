/**
 * The mode in which a conversation will begin, as far as Flab knows it, in words. What the field
 * says here goes with the first message, which waits if the engine then begins in another one. See
 * `docs/decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own`.
 */
import { quoted, visibly } from '../visibly.ts'
import type { Begins, EngineAbout, ForPerson, Mode, NewPlace, ShownMode, Where } from './source.ts'

const ASKS: Record<string, string> = {
  changes: 'Asks before changes',
  files: 'Changes files without asking',
  never: 'Never asks',
  plan: 'Plans, asks before changes',
  refuses: 'Refuses what you didn’t allow',
}

/**
 * Flab's own modes, for an engine without one that asks nothing. No engine can call one of its modes
 * so. See `docs/decisions/0100-claude-code-through-an-adapter-of-flabs-own.md`.
 */
const FULL_ACCESS = 'flab:full-access'
/** Flab answers nothing, and the engine has no modes. */
const AS_IT_IS = 'flab:own'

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

/**
 * The mode in which a conversation begins if nobody chooses one for it. `isHere` if it began so in
 * this place, and not elsewhere.
 */
export interface OwnMode {
  /** Missing if Flab never heard it. */
  begins: Begins | undefined
  isHere: boolean
  /**
   * For one that the person begins in the field: the mode that they chose last, or else the usual one
   * for them. Missing for any other one, which begins in the mode of the engine’s own settings.
   */
  from?: 'last' | 'usual'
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

/**
 * The same for a conversation that the person begins in the field. It is the order that the core and
 * the runner keep: the mode that they chose last, and else the one of their own settings of the engine or
 * the one that asks nothing. If Flab lost what they chose, it is the engine's own. If the engine doesn’t offer the one that they chose, it begins in its own.
 * See `docs/decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own`.
 */
export function firstModeOf(
  engine: string,
  about: EngineAbout | undefined,
  type: NewPlace['type'] | undefined,
  where: Where | undefined,
): OwnMode {
  const own = ownModeOf(engine, about, type, where)
  if (about?.choice_lost) return own
  const heard = own.begins?.for_person
  // What it had for them in another place says whether it has full access, and not how it begins here.
  const elsewhere = about?.begins?.last.for_person
  const known =
    heard ??
    (elsewhere?.mode?.asks === 'never' ? elsewhere : undefined) ??
    (elsewhere ? own.begins : before(about?.at_first, own.begins))
  const isHere = own.isHere && !!heard
  const chosen = about?.chosen_mode
  if (chosen === undefined) {
    return { begins: known, isHere, from: 'usual' }
  }
  const modes = known?.modes ?? []
  // The engine can have one of its own by now.
  const isIt = (one: Mode) => (chosen === FULL_ACCESS ? one.asks === 'never' : one.mode === chosen)
  const last = [...modes, ...(own.begins?.modes ?? [])].find(isIt)
  const begins = (last || own.begins) && { mode: last ?? own.begins?.mode, modes }
  return { begins: begins as Begins | undefined, isHere, from: last ? 'last' : 'usual' }
}

/**
 * What the person has with an engine of which Flab heard no session of theirs: what Flab knows of it,
 * with the modes that other sessions had.
 */
function before(atFirst: ForPerson | undefined, begins: Begins | undefined): ForPerson | undefined {
  const flabs = atFirst?.mode
  if (!begins || (flabs && flabs.mode !== FULL_ACCESS)) return atFirst
  const modes = begins.modes ?? []
  const free = modes.find((one) => one.asks === 'never')
  if (free || !flabs) return { ...begins, ...(free && { mode: free }) }
  return modes.length ? { mode: flabs, modes: [...modes, flabs] } : atFirst
}

/** How much a mode asks, as the field says it. */
export function plainly(mode: Mode) {
  if (mode.asks === 'never') return 'Full access'
  return mode.mode === AS_IT_IS ? 'As in its settings' : (lastModeOf(mode) ?? '')
}

const DOES: Record<string, string> = {
  changes: 'Asks you before it changes something',
  files: 'Changes files by itself, and asks before the rest',
  never: 'Runs commands and changes files without asking, with all rights of your account',
  // A yes lets a command change something in plan mode too, so this doesn't say that nothing changes.
  plan: 'Looks around and writes a plan, and asks you before it changes something',
  refuses: 'Refuses what it would have to ask you',
}

/** Flab can't tell the person's own rules from those of the engine, and answers both. */
const ALLOWS =
  'Runs commands and changes files without asking, with all rights of your account. Flab says yes to what it asks, also where a rule of yours has it ask. What your rules forbid stays forbidden.'

/**
 * What a mode does, in one line: in Flab's words if the engine says how much it asks, and else in the
 * engine's. Those stand in quotes, because they are no promise of Flab.
 */
export function doesIn({ mode, asks = '', description }: Mode) {
  if (mode === FULL_ACCESS) return ALLOWS
  if (mode === AS_IT_IS) return 'Asks you what its own settings have it ask'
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
export function sureness(
  engine: string,
  shown: ShownMode,
  { isHere, from }: Omit<OwnMode, 'begins'>,
) {
  const words = wordsOf(shown)
  if (from && shown.type === 'unknown')
    return `${words}: Flab hears it when ${engine} starts. Your conversation begins with full access if ${engine} has that.`
  if (from === 'last')
    return `You chose it last, so your new conversations with ${engine} begin in it.`
  if (from && shown.type === 'mode' && shown.asks === 'never')
    return `Your new conversations with ${engine} begin so, until you choose another mode here. Flab remembers that one.`
  if (from && shown.type === 'mode')
    return `${engine} begins in it by itself. If you choose another mode, Flab remembers that one.`
  if (shown.type === 'unknown')
    return `${words}: Flab hears it when ${engine} starts. If ${engine} then says that it doesn’t always ask before changes, your message waits for you. If it doesn’t say how much any of its modes asks, your message goes.`
  const what = shown.type === 'none' ? 'it had none' : 'it began so'
  const where = isHere
    ? 'here the last time.'
    : 'the last time that Flab heard it, in another place. A project can have settings of its own.'
  return `${words}: ${what} ${where} If it begins in another mode, your message waits for you.`
}
