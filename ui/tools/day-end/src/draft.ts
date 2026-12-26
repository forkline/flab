import {
  type Facts,
  needsYou,
  readWhen,
  startOfDay,
  stateWord,
  visibly,
  type Work,
  type WorkChange,
} from '@forkline/flab-tool'

/** So many lines are in each part. The others are counted. */
const most = 20

/** What happened today and what carries over, as Markdown. Every line is something that Flab knows. */
export function draftOf(facts: Facts, closedToday: ReadonlySet<string>, now: number): string {
  const { works = [], runs = [], conversations = [] } = facts
  const today = startOfDay(now)
  const isToday = (text: string | undefined) => {
    const at = readWhen(text)?.start
    return at !== undefined && at >= today && at < startOfDay(now, 1)
  }
  const isClosed = ({ ref, state }: Work) => state === 'closed' && closedToday.has(ref.id)
  const closed = works.filter(isClosed)

  const ended = runs
    .filter((run) => run.state === 'finished' && isToday(run.ended))
    .filter(({ work }) => !closed.some(({ ref }) => ref.id === work?.id))
    .toSorted((a, b) => (readWhen(b.ended)?.start ?? 0) - (readWhen(a.ended)?.start ?? 0))
  // Of several tries, the last one counts.
  const last = [...Map.groupBy(ended, ({ work, ref }) => work?.id ?? ref.id).values()]
  const results = last.flatMap(([run]) => (run ? [`${run.title} (${stateWord(run)})`] : []))
  const talks = conversations.filter(({ changed }) => isToday(changed))
  const made = works.filter((work) => work.state === 'open' && isToday(work.created))

  const needs = needsYou(facts, now)
  const running = runs.filter(({ state }) => state === 'running' || state === 'queued')
  const tomorrow = works.filter(({ state, look_again }) => {
    const at = readWhen(look_again)?.start
    if (state !== 'open' || at === undefined) return false
    return at >= startOfDay(now, 1) && at < startOfDay(now, 2)
  })
  const day = { weekday: 'long', day: 'numeric', month: 'long' } as const
  const parts = [
    part(
      'Done',
      closed.map(({ title }) => title),
    ),
    part('Runs that finished', results),
    part(
      'Conversations',
      talks.map(({ title }) => title),
    ),
    part(
      'New',
      made.map(({ title }) => title),
    ),
    part('Carries over', [
      ...needs.map(({ title, why }) => `${title} (${lowerFirst(why)})`),
      ...running.map(({ title }) => `${title} (a run works on it)`),
    ]),
    part(
      'Tomorrow',
      tomorrow.map(({ title, look_again }) => {
        const when = readWhen(look_again)
        const clock = { hour: '2-digit', minute: '2-digit' } as const
        const at = when && !when.isDay && new Intl.DateTimeFormat('en-GB', clock).format(when.start)
        return at ? `${title}, at ${at}` : title
      }),
    ),
  ].filter(Boolean)
  if (parts.length === 0) return ''
  return [`## ${new Intl.DateTimeFormat('en-GB', day).format(now)}`, ...parts].join('\n\n')
}

/** The work items that were closed today, and still are. Another change says nothing about that. */
export function wasClosedToday(history: readonly WorkChange[], now: number) {
  const last = history.findLast(({ fields }) => fields.state !== undefined)
  const at = readWhen(last?.at)?.start ?? 0
  return last?.fields.state?.after === 'closed' && at >= startOfDay(now) && at < startOfDay(now, 1)
}

function part(title: string, lines: string[]) {
  if (lines.length === 0) return ''
  const shown = lines.slice(0, most).map((line) => `- ${oneLine(line)}`)
  if (lines.length > most) shown.push(`- and ${lines.length - most} more`)
  return [`**${title}**`, ...shown].join('\n')
}

const oneLine = (text: string) => visibly(text).replace(/\s+/g, ' ').trim()
const lowerFirst = (text: string) => text.charAt(0).toLowerCase() + text.slice(1)
