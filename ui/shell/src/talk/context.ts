/** How full the context of a conversation is, in words. See `docs/decisions/0061-a-conversation.md`. */
import type { ConversationSummary } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'

export type ContextUse = NonNullable<ConversationSummary['usage']['context']>

/** From this share on, in percent, Flab says it by itself. */
const GETS_FULL = 80

const tokens = (count: number) =>
  `${count.toLocaleString('en')} ${count === 1 ? 'token' : 'tokens'}`

/**
 * Whether what the engine last said of it can be from before the latest turn: one works, was cut off
 * or failed, or ended without the engine saying it again.
 */
export const isOldIn = ({
  state,
  failed,
  usage,
}: Pick<ConversationSummary, 'state' | 'failed'> & Partial<Pick<ConversationSummary, 'usage'>>) =>
  state !== 'ready' || failed !== undefined || usage?.context?.earlier === true

/** In percent, rounded down. Nothing if nobody knows it for sure. */
export function shareOf(context: ContextUse | undefined): number | undefined {
  if (!context || context.size_unsure || context.size <= 0) return
  return Math.min(100, Math.floor((context.used * 100) / context.size))
}

/** What stands there when somebody looks: the main thing, and what there is to know about it. */
export function contextOf(context: ContextUse | undefined, engine: string, isOld: boolean) {
  const name = visibly(engine)
  if (!context || context.size <= 0) {
    return {
      main: 'Context: not known',
      more: `If ${name} says how full it is, that comes after a turn.`,
    }
  }
  const { used, size } = context
  const share = shareOf(context)
  const said =
    share === undefined
      ? `How much room there is isn’t certain. ${name} can say ${size.toLocaleString('en')} without knowing it.`
      : `${name} says that ${used.toLocaleString('en')} of ${tokens(size)} are used.`
  return {
    main: share === undefined ? `Context: ${tokens(used)} used` : `Context: ${share}% full`,
    more: isOld
      ? `${said} That is from when ${name} last said it, and can have changed since.`
      : said,
  }
}

/** The line that comes by itself. Nothing until the context gets full. The old one is the longer. */
export function fullLine(context: ContextUse | undefined, engine: string, isOld: boolean) {
  const share = shareOf(context)
  if (share === undefined || share < GETS_FULL) return
  const name = visibly(engine)
  const now = isOld
    ? `The context was ${share}% full when ${name} last said it.`
    : `The context is ${share}% full.`
  return `${now} ${name} may soon sum up what was said earlier, and details can get lost.`
}
