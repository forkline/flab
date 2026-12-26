/**
 * What came out since the person last looked, here and elsewhere, one row for each thing. What needs
 * them isn't here: it is in the other list. See `docs/decisions/0019-today.md#since-you-looked`.
 */
import { type Facts, needsYou } from './attention.ts'
import { checkedHere, isOnlyChecks } from './checked.ts'
import { links, pullsOf, type Tree } from './links.ts'
import { madeBy } from './made-by.ts'
import type { ConnectionAgents, Ref, Run, RunSummary, Ticket, Work } from './model.ts'
import { visibly } from './visibly.ts'
import { readWhen } from './when.ts'

export interface SinceFacts extends Facts {
  /** The runs that ended, as far as they were read: their branch and checks are only in there. */
  details?: ReadonlyMap<string, Run>
}

/** One thing that came out. A pull request, the agent that reported it, its run and item are one. */
export interface Outcome {
  /** As the `Need` of the same thing would have it. */
  key: string
  title: string
  /** When the last of it happened, in milliseconds since 1970. */
  at: number
  /** What happened, and who says so. */
  said: string[]
  /** One word for how it ended. */
  state: string
  /** Where the person reads it. `flab.show` goes there. */
  ref: Ref
  /** If that is somewhere else, its address for `flab.open`. */
  url?: string
  work?: Ref<'flab/work'>
  /** A run of it may have finished its work item. */
  closable?: Ref<'flab/work'>
}

export interface Since {
  /** The newest first. */
  rows: Outcome[]
  /** Those that left nothing: no branch, no pull request and no answer. */
  nothing: Outcome[]
}

/** How much a part says about the thing: the word of the first one counts, and so does its place. */
const ranks = { pull: 0, run: 1, conversation: 2, agent: 3 }

interface Part {
  kind: keyof typeof ranks
  title: string
  at: number
  said: string[]
  state: string
  ref: Ref
  url?: string
  left: boolean
  closable?: Ref<'flab/work'>
}

const timeOf = (time: string | number | null | undefined) =>
  typeof time === 'number' ? time : (readWhen(time ?? undefined)?.start ?? 0)

export function sinceYouLooked(facts: SinceFacts, since: number, now: number): Since {
  const { works = [], runs = [], conversations = [], tickets = [], agents = [] } = facts
  const linked = links(facts)
  const needed = new Set(needsYou(facts, now).map(({ key }) => key))
  const parts = new Map<string, Part[]>()
  const add = (key: string, part: Part) => {
    if (needed.has(key)) return
    const known = parts.get(key)
    if (known) known.push(part)
    else parts.set(key, [part])
  }
  const byId = new Map(works.map((work) => [work.ref.id, work]))

  const ended = runs
    .filter((run) => run.state === 'finished' && timeOf(run.ended) > since)
    .toSorted((a, b) => timeOf(b.ended) - timeOf(a.ended))
  // Several tries at one thing are one part, with the last result.
  for (const [key, [last, ...before]] of Map.groupBy(ended, (run) => linked.run(run))) {
    if (last) add(key, ofRun(last, before.length + 1, facts.details?.get(last.ref.id), byId))
  }

  for (const conversation of conversations) {
    const { ref, title, answered, opened, files } = conversation
    const at = timeOf(answered)
    if (at <= since || timeOf(opened) >= at) continue
    const changed = files ? `${files} ${files === 1 ? 'file' : 'files'} changed` : ''
    const said = [changed ? `Answered, ${changed}` : 'Answered']
    add(linked.conversation(conversation), {
      kind: 'conversation',
      title,
      at,
      said,
      state: 'Answered',
      ref,
      left: true,
    })
  }

  const listed = new Set<string>()
  for (const ticket of tickets) {
    const part = ofPull(ticket, since)
    if (!part) continue
    listed.add(ticket.url.toLowerCase())
    add(linked.url(ticket.url), part)
  }

  for (const connection of agents) {
    for (const tree of linked.trees(connection.agents ?? [])) {
      const part = ofAgent(connection, tree, since, listed)
      if (part) add(tree.key, part)
    }
  }

  const all = [...parts].map(([key, found]) => {
    const sorted = found.toSorted((a, b) => ranks[a.kind] - ranks[b.kind] || b.at - a.at)
    const [first] = sorted as [Part, ...Part[]]
    const work = key.startsWith('work ') ? byId.get(key.slice(5)) : undefined
    const outcome: Outcome = {
      key,
      title: work?.title ?? first.title,
      at: Math.max(...sorted.map(({ at }) => at)),
      said: sorted.flatMap(({ said }) => said),
      state: first.state,
      ref: first.ref,
    }
    if (first.url) outcome.url = first.url
    if (work) outcome.work = work.ref
    const closable = sorted.find((part) => part.closable)?.closable
    if (closable) outcome.closable = closable
    return { outcome, left: sorted.some((part) => part.left) }
  })
  const newest = all.toSorted((a, b) => b.outcome.at - a.outcome.at)
  return {
    rows: newest.filter(({ left }) => left).map(({ outcome }) => outcome),
    nothing: newest.filter(({ left }) => !left).map(({ outcome }) => outcome),
  }
}

function ofRun(
  run: RunSummary,
  tries: number,
  detail: Run | undefined,
  works: ReadonlyMap<string, Work>,
): Part {
  const { ref, title, result = 'unknown', reason, ended, tool, work, of } = run
  const branch = detail?.branch?.name
  const outcome = result === 'succeeded' ? 'The run succeeded' : `The run ${result}`
  // A run that only checked says what the checks said, and not that it succeeded.
  const onlyChecks = isOnlyChecks(run)
  const said = [
    of && ofCheck(run, of),
    !onlyChecks && (result !== 'succeeded' && reason ? `${outcome}: ${reason}` : outcome),
    branch && `branch ${visibly(branch)}`,
    !of && detail && passedChecks(detail) && 'Flab’s checks passed',
    tool && 'a tool for Flab',
    tries > 1 && `the last of ${tries} runs`,
  ]
  const item = work && works.get(work.id)
  const mayClose = item?.state === 'open' && item.closing_suggested_by?.id === ref.id
  return {
    kind: 'run',
    title,
    at: timeOf(ended),
    said: said.filter((words) => typeof words === 'string').filter(Boolean),
    state: onlyChecks ? (run.checked_here ?? 'unknown') : result,
    ref,
    // Without the run itself, nobody knows that it left no branch.
    left: !!of || result === 'failed' || !detail || !!branch,
    ...(mayClose && { closable: item.ref }),
  }
}

/** What your checks said, and about what. “Here” keeps it apart from the checks on the server. */
function ofCheck({ checked_here = 'unknown' }: RunSummary, of: NonNullable<RunSummary['of']>) {
  const { url, opened_by, from, ref } = of
  const whose =
    from === 'you' ? 'your' : opened_by ? `${visibly(opened_by)}’s` : url ? 'a' : undefined
  const about = whose
    ? `${whose} pull request`
    : `the branch ${visibly(ref.replace(/^refs\/heads\//, ''))}`
  return `${checkedHere[checked_here]}, of ${about}`
}

/** Every stage with checks that the run went through ended with them passing, and there was one. */
function passedChecks({ stages, visits, result }: Run) {
  if (result !== 'succeeded') return false
  const checked = stages.filter((stage) => stage.type === 'worker' && stage.checks.length > 0)
  const last = checked.flatMap(({ name }) => visits.findLast(({ stage }) => stage === name) ?? [])
  return last.length > 0 && last.every(({ outcome }) => outcome === 'passed')
}

/** A pull request that was opened, merged or closed since then. */
function ofPull(ticket: Ticket, since: number): Part | undefined {
  const { ref, type, title, url, state, opened, changed, changes, id } = ticket
  if (type !== 'change') return
  const [change] = changes ?? []
  const closed = ticket.more?.github?.closed ?? ticket.more?.forgejo?.closed
  const isOver = state === 'closed'
  const at = isOver ? timeOf(typeof closed === 'string' ? closed : changed) : timeOf(opened)
  if (at <= since) return
  const isMerged = change ? change.state === 'merged' : ticket.reason === 'done'
  const word = !isOver ? 'Opened' : isMerged ? 'Merged' : 'Closed'
  const said = [
    `${visibly(id)} was ${word.toLowerCase()}`,
    madeBy(ticket),
    change?.checks === 'passed' && `Checks passed on ${providerOf(url)}`,
  ]
  return {
    kind: 'pull',
    title,
    at,
    said: said.filter((words) => typeof words === 'string').filter(Boolean),
    state: word,
    ref,
    url,
    left: true,
  }
}

function providerOf(url: string) {
  const host = URL.canParse(url) ? new URL(url).hostname : ''
  return host === 'github.com'
    ? 'GitHub'
    : host === 'codeberg.org'
      ? 'Codeberg'
      : host || 'its host'
}

const words = { done: 'done', failed: 'failed', stopped: 'stopped' }

/** A run or a task of a connection's own that ended, with what it says it left. */
function ofAgent(
  connection: ConnectionAgents,
  { root, all }: Tree,
  since: number,
  listed: ReadonlySet<string>,
): Part | undefined {
  const { state, ended, id, ref, title, why } = root
  if (!Object.hasOwn(words, state) || timeOf(ended) <= since) return
  const service = visibly(connection.title)
  const pulls = [...new Set(all.flatMap(pullsOf))]
  const unlisted = pulls.filter((url) => !listed.has(url.toLowerCase()))
  const result = root.reports?.find(({ what }) => what === 'result')?.text
  const answer = result ? visibly(result).split('\n')[0]?.slice(0, 200) : ''
  const how = words[state as keyof typeof words]
  const said = [
    `${service} says ${how}${why && state !== 'done' ? `: ${visibly(why)}` : ''}`,
    pulls.length > 1 && `${pulls.length} pull requests`,
    pulls.length === 1 && unlisted.length === 1 && `a pull request, ${visibly(unlisted[0] ?? '')}`,
    answer,
  ]
  return {
    kind: 'agent',
    title: title ? visibly(title) : 'An agent',
    at: timeOf(ended),
    said: said.filter((words) => typeof words === 'string').filter(Boolean),
    state: how,
    ref: {
      connection: ref?.connection ?? connection.ref.id,
      kind: 'flab/conversation',
      id: ref?.id ?? id,
    },
    ...(unlisted.length === 1 && pulls.length === 1 && { url: unlisted[0] }),
    // What found nothing to do and said nothing about it.
    left: state === 'failed' || pulls.length > 0 || !!answer,
  }
}
