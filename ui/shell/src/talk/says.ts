/** What an installed engine says about itself, in words: its version and whether somebody is signed in. */
import { readWhen } from '@forkline/flab-tool/when'
import { visibly } from '../visibly.ts'
import type { EngineCheck } from './source.ts'

/**
 * `asking` before the first answer, `cannot` for an engine that Flab knows no question for, and
 * `unheard` if the last question got no answer.
 */
export type Says = EngineCheck | 'asking' | 'cannot' | 'unheard'

const listed = new Intl.ListFormat('en-GB', { type: 'conjunction' })

/** The version, and how well it was tried. What nobody knows is said as that. */
export function versionOf({ version, tried }: EngineCheck): string {
  if (!version) return 'Its version isn’t known, and so neither is whether Flab was tried with it.'
  const its = `Version ${visibly(version)}`
  if (tried.state === 'tried') return `${its}, which Flab was tried with.`
  if (tried.state === 'other') {
    const others = tried.versions.map(visibly)
    return `${its}. Flab was tried with ${others.length > 0 ? listed.format(others) : 'another one'}, and not with this one.`
  }
  return `${its}. Whether Flab was tried with it isn’t known.`
}

/**
 * Whether somebody is signed in, without how one does that. Somebody can have signed in or out since
 * an answer that Flab kept, so that one is said with its time.
 */
export function signInOf({ signed_in, signed_in_at }: EngineCheck): string {
  if (signed_in === null) return 'Whether somebody is signed in isn’t known.'
  const who = signed_in ? 'somebody' : 'nobody'
  if (signed_in_at === undefined) return `${signed_in ? 'Somebody' : 'Nobody'} is signed in.`
  const when = readWhen(signed_in_at)?.words
  return `When Flab ${when === undefined ? 'last checked' : `checked on ${when}`}, ${who} was signed in.`
}
