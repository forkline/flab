/**
 * Where each conversation stands in the list beside the conversation, and what its row says. See
 * `docs/decisions/0061-a-conversation.md#the-list-beside-the-conversation`.
 */
import type { ConversationSummary } from '@forkline/flab-tool'
import { startOfDay } from '@forkline/flab-tool/when'
import type { Attended } from '../api.ts'
import type { Looked } from '../opened.ts'
import { visibly } from '../visibly.ts'
import { partsOf } from '../where.ts'
import type { Loses } from './source.ts'

/** In the order of the page. */
export const groups = ['Pinned', 'Needs you', 'New', 'At work', 'Earlier', 'Later', 'Done'] as const
export type Group = (typeof groups)[number]

export interface Listed {
  one: ConversationSummary
  group: Group
  /** An answer or a failure that the person hasn't had on the screen. Also of a pinned one. */
  isNew: boolean
  /** Until when it was put off, if that has passed and nobody opened or left it since. */
  cameBack?: number | undefined
  attended: Attended
  /** Since when it is in its state, or back in the list. 0 if nobody knows. */
  since: number
  /** It went on from the one above it. */
  isAside?: boolean
}

const timeOf = (text: string | undefined) => (text && Date.parse(text)) || 0

/** Nobody can say what is in it, so nobody can have been done with it. */
export const isUnread = ({ state }: ConversationSummary) => state === undefined

/** Something waits for an answer, so there is nothing to be done with. */
export const waits = (one: ConversationSummary) =>
  one.state === 'asking' || one.held !== undefined || isUnread(one)

/** A message that can't be sent needs the person more than the work before it. */
export const works = (one: ConversationSummary) => one.state === 'working' && one.held === undefined

/** Whether nothing came since. The mark of one that can't be read is 0, which would hide it for good. */
export const isUpTo = (one: ConversationSummary, fact: { seen: number } | undefined) =>
  fact !== undefined && !isUnread(one) && fact.seen >= one.mark

/** When what was put off comes back by itself, or `undefined`. */
const untilOf = ({ later }: Attended) => (later?.until ? timeOf(later.until) : undefined)

/** Whether something came on `at` that the person hasn't had on the screen since. */
function seesNew(id: string, at: number, { opened, on, since }: Looked) {
  const began = on[id]
  // While they look at it, what comes isn't new. What was new before they came stays so.
  if (began !== undefined && at > timeOf(began)) return false
  const last = opened[id]
  // Of those that were opened long ago, nobody kept when.
  return at > timeOf(last ?? since)
}

function placeOf(
  one: ConversationSummary,
  attended: Attended,
  looked: Looked,
  now: number,
): Listed {
  const since = timeOf(one.since ?? one.changed ?? one.started)
  const until = untilOf(attended)
  const isLeft = isUpTo(one, attended.later)
  const back = isLeft && until !== undefined && until <= now ? until : undefined
  // Unlike an answer that comes while they look at it: they asked to be told at that time.
  const wasLooked = back !== undefined && timeOf(looked.opened[one.ref.id] ?? looked.since) >= back
  const cameBack = wasLooked ? undefined : back
  const isNew =
    one.state === 'ready' && (cameBack !== undefined || seesNew(one.ref.id, since, looked))
  const group = (): Group => {
    if (works(one)) return 'At work'
    if (isUpTo(one, attended.done)) return 'Done'
    if (isLeft && (until === undefined || until > now)) return 'Later'
    if (one.state !== 'ready' || one.held !== undefined) return 'Needs you'
    return isNew ? 'New' : 'Earlier'
  }
  const own = group()
  const isPinned = attended.pinned !== undefined && own !== 'Later' && own !== 'Done'
  return {
    one,
    group: isPinned ? 'Pinned' : own,
    isNew,
    cameBack,
    attended,
    // Looking at one that needs them doesn't end that, so it stays where it came back.
    since: (own === 'Needs you' ? back : cameBack) ?? since,
  }
}

/**
 * One that went on from another one stands directly below that, as long as both are in the same group.
 * One that only waits for the next message goes along to where the other one is.
 */
function withAsides(found: Map<Group, Listed[]>) {
  const groupOf = new Map<string, Group>()
  for (const [group, rows] of found) for (const { one } of rows) groupOf.set(one.ref.id, group)
  const below = new Map<string, Listed[]>()
  for (const [group, rows] of found) {
    const stays = rows.filter((row) => {
      const from = row.one.aside_of?.conversation
      const there = from === undefined ? undefined : groupOf.get(from)
      const goes = there === group || (group === 'Earlier' && there !== 'Done' && there !== 'Later')
      if (from === undefined || from === row.one.ref.id || there === undefined || !goes) return true
      below.set(from, [...(below.get(from) ?? []), { ...row, isAside: true }])
      return false
    })
    found.set(group, stays)
  }
  if (below.size === 0) return found
  const withThose = (row: Listed): Listed[] => [
    row,
    ...(below.get(row.one.ref.id) ?? []).flatMap(withThose),
  ]
  for (const [group, rows] of found) found.set(group, rows.flatMap(withThose))
  return found
}

/** All of them, by group and in the order of each. */
export function listed(
  all: readonly ConversationSummary[],
  known: Record<string, Attended>,
  looked: Looked,
  now: number,
): Map<Group, Listed[]> {
  const found = new Map(groups.map((group): [Group, Listed[]] => [group, []]))
  for (const one of all) {
    const row = placeOf(one, known[one.ref.id] ?? {}, looked, now)
    found.get(row.group)?.push(row)
  }
  const newest = (a: Listed, b: Listed) => b.since - a.since
  for (const rows of found.values()) rows.sort(newest)
  // Only something new brings back what has no time, so it is last.
  found
    .get('Later')
    ?.sort(
      (a, b) =>
        (untilOf(a.attended) ?? Infinity) - (untilOf(b.attended) ?? Infinity) || newest(a, b),
    )
  found.get('Pinned')?.sort((a, b) => timeOf(a.attended.pinned) - timeOf(b.attended.pinned))
  return withAsides(found)
}

/** When the next one comes back, if one does. */
export function nextBack(known: Record<string, Attended>, now: number) {
  const times = Object.values(known).flatMap((one) => untilOf(one) ?? [])
  const coming = times.filter((time) => time > now)
  return coming.length > 0 ? Math.min(...coming) : undefined
}

/** `15:00`, `tomorrow 09:00`, `Mon 09:00` or `Mon 11 Jan 09:00`. */
export function atTime(time: number, now: number) {
  const at = new Date(time)
  const clock = at.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
  if (time >= startOfDay(now) && time < startOfDay(now, 1)) return clock
  if (time >= startOfDay(now, 1) && time < startOfDay(now, 2)) return `tomorrow ${clock}`
  const isNear = Math.abs(time - now) < 6 * 86_400_000
  const day = at.toLocaleDateString('en-GB', {
    weekday: 'short',
    ...(!isNear && { day: 'numeric', month: 'short' }),
  })
  return `${day.replace(',', '')} ${clock}`
}

/** In the words of the line in the conversation. */
const limitOf = (until: string | undefined, now: number) =>
  until === undefined ? 'Limit reached' : `Limit until ${atTime(Date.parse(until), now)}`

const stateOf = ({ one, isNew, cameBack }: Listed, now: number) => {
  if (one.closing === 'delete') return 'Being deleted'
  if (one.state === 'asking') return 'Asks you'
  if (one.held !== undefined) return 'Your message wasn’t sent'
  if (one.state === undefined) return 'Can’t be read'
  if (one.state === 'interrupted') return 'Stopped half way'
  if (one.state === 'working') return 'Works'
  if (one.failed !== undefined) return one.limit ? limitOf(one.limit.until, now) : 'Failed'
  if (cameBack !== undefined) return `Put off until ${atTime(cameBack, now)}`
  return isNew ? 'New' : undefined
}

/**
 * The second line, with what matters most first, because a narrow list cuts the end. What is the same
 * in every row says nothing there: that it is your turn below "Earlier", and the product and the
 * repository of a list that has only one, which is `isOneOnly`.
 */
export function lineOf(row: Listed, now: number, isOneOnly = false, hasDraft = false) {
  const { one, attended } = row
  const until = untilOf(attended)
  const state = stateOf(row, now)
  const [repository] = one.repository ?? []
  return [
    row.group === 'Later' &&
      (until === undefined ? 'Until something new comes' : `Until ${atTime(until, now)}`),
    state,
    hasDraft && 'Draft',
    !isOneOnly && (one.product ? visibly(one.product) : repository && partsOf(repository).path),
    one.folder && 'in your own folder',
    one.makes && 'makes a tool',
    one.aside_of && (one.aside_of.before ? 'went on from another' : 'on the side'),
  ]
    .filter(Boolean)
    .join(' · ')
}

/** What is one and the same for all of them can stay out of each row. */
export const areOneOnly = (all: readonly ConversationSummary[]) =>
  new Set(all.map(({ product, repository }) => product ?? repository?.[0] ?? '')).size <= 1

/**
 * The rows where they stood in `was`, with what is known of each now, so that none moves under a
 * pointer. What came since has no place yet.
 */
export function asBefore(now: Map<Group, Listed[]>, was: Map<Group, Listed[]>) {
  const known = new Map([...now.values()].flat().map((row) => [row.one.ref.id, row]))
  const stays = (rows: Listed[]) => rows.flatMap(({ one }) => known.get(one.ref.id) ?? [])
  return new Map([...was].map(([group, rows]) => [group, stays(rows)]))
}

/** What the mark before the title is for. The words say the same. */
export function markOf({ one, isNew }: Listed) {
  if (one.state === 'asking') return 'asks'
  if (one.held !== undefined || one.state === 'interrupted' || one.state === undefined)
    return 'stopped'
  if (one.state === 'working') return 'works'
  if (one.failed !== undefined) return 'failed'
  return isNew ? 'new' : undefined
}

export interface Choice {
  words: string
  /** Missing for "when something new comes". */
  until?: number
}

/** Until when one can be put off. Each says its time, so nobody has to guess what "evening" is. */
export function choices(now: number): Choice[] {
  const at = new Date(now)
  const on = (days: number, hour: number) =>
    new Date(at.getFullYear(), at.getMonth(), at.getDate() + days, hour).getTime()
  const hour = at.getHours()
  const evening = hour < 17 ? 18 : 21
  // On a Sunday, the next Monday is tomorrow.
  const monday = (8 - at.getDay()) % 7 || 7
  return [
    { words: 'In 1 hour', until: now + 3_600_000 },
    ...(hour < 20 ? [{ words: 'This evening', until: on(0, evening) }] : []),
    { words: 'Tomorrow', until: on(1, 9) },
    { words: 'Next week', until: on(monday === 1 ? 8 : monday, 9) },
    { words: 'When something new comes' },
  ]
}

const count = (number: number, one: string, many = `${one}s`) =>
  `${number} ${number === 1 ? one : many}`

export interface CopyWords {
  kept?: string | undefined
  lost?: string | undefined
  /** Flab doesn't know all that would be lost, so only the whole form can ask. */
  unsure: boolean
}

/** What goes with the private copy, in one line. The form of "Remove the copy" names each. */
export function copyWords({ copy, own_unsure, own_files, others, ...more }: Loses): CopyWords {
  const of = (some: unknown[] | undefined, rest = 0) => (some?.length ?? 0) + rest
  const changed = of(copy?.files, copy?.more_files)
  const lost = [
    [of(copy?.commits, copy?.more_commits), 'commit'],
    [of(copy?.stashes, copy?.more_stashes), 'stash entry', 'stash entries'],
    [of(copy?.tags, copy?.more_tags), 'tag'],
    [of(copy?.staged, copy?.more_staged), 'staged version'],
    [of(copy?.repositories, copy?.more_repositories), 'repository inside', 'repositories inside'],
    [
      of(copy?.worktrees, copy?.more_worktrees),
      'file in other working copies',
      'files in other working copies',
    ],
    [of(copy?.ignored, copy?.more_ignored), 'file that Git ignores', 'files that Git ignores'],
    [of(own_files, more.more_own_files) + of(others, more.more_others), 'other file'],
  ] as [number, string, string?][]
  const words = lost.filter(([many]) => many > 0).map(([many, one, all]) => count(many, one, all))
  return {
    kept: changed > 0 ? count(changed, 'changed file') : undefined,
    lost: words.length > 0 ? words.join(', ') : undefined,
    unsure: !copy || copy.problem !== undefined || copy.unsure !== null || own_unsure !== undefined,
  }
}
