/** What the popup in the field says of an engine beside its models. */
import { visibly } from '../visibly.ts'
import type { Says } from './says.ts'
import type { Described, EngineAbout } from './source.ts'

export interface EngineShown {
  /** By its name in `settings.json`. */
  name: string
  /** As people know it. */
  title: string
  /** Its program, if that isn't on this computer. */
  missing?: string | undefined
  /** The program in which a person signs in, if nobody is. */
  signIn?: string | undefined
  /** Its version and who is signed in, unless its program is missing. */
  says?: Says | undefined
  denied: Denied[]
}

export interface Denied {
  what: string
  why: string
}

/** What a harness can say of itself, in the words of a person. */
const OPERATIONS = {
  continue_session: 'Take up an earlier conversation again',
  delete_session: 'Delete its own copy of a conversation',
  say_if_working: 'Say whether it still works',
  show_agents: 'Show what its agents do',
  choose_model: 'Let you choose the model',
  choose_mode: 'Let you choose the mode',
  take_pictures: 'Take pictures in a message',
  list_tasks: 'Show a list of its tasks',
  tell_summaries: 'Say when it shortens what it remembers',
  tell_limits: 'Say that a limit is reached',
  add_to_turn: 'Take a message while it works',
  go_back: 'Go back to an earlier message',
  go_aside: 'Go on from a message in a second conversation',
}

/** What it says that it can't do. One that this page has no words for is left out. */
function deniedBy(harness: Described | undefined): Denied[] {
  return Object.entries(OPERATIONS).flatMap(([name, what]) => {
    const { state, reason = '' } = harness?.operations?.[name] ?? {}
    return state === 'cannot' ? [{ what, why: reason }] : []
  })
}

/** Why it takes no pictures, if it says that. Nothing while nobody knows. */
export function noPicturesWith(harness: Described | undefined) {
  const { state, reason } = harness?.operations?.take_pictures ?? {}
  if (state !== 'cannot') return undefined
  const why = visibly(reason ?? '').trim()
  return `This engine takes no pictures${why ? `: ${why.replace(/[.\s]+$/, '')}` : ''}.`
}

/** It says that it takes a message into the turn that works. */
export const canAddTo = (harness: Described | undefined) =>
  harness?.operations?.add_to_turn?.state === 'can'

/** It can go on in a second conversation, with what was said so far. */
export const canGoAside = (harness: Described | undefined) =>
  harness?.operations?.go_aside?.state === 'can'

/** `harness` is what the session of a conversation says, which can be older than the engine. */
export const shownAs = (
  name: string,
  about: EngineAbout | undefined,
  says: Says | undefined,
  harness = about?.harness,
): EngineShown => ({
  name,
  title: about?.title ?? name,
  missing: about?.missing,
  signIn: typeof says === 'object' && says.signed_in === false ? says.sign_in_with : undefined,
  says: about?.missing === undefined ? says : undefined,
  denied: deniedBy(harness),
})
