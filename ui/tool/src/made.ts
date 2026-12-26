/**
 * What was made from a conversation, and its runs as branches of the map of agents. The list below a
 * conversation, the line of its agents and their map all ask here, so that they never differ.
 */

import type { AgentRow, AgentRowState, AgentSpan } from './blocks/agents-tree.ts'
import type { Agent, Listed, Ref, Run, RunSummary, Visit, Work } from './model.ts'

/** The part of a view that this needs. A tool has `flab/work` and `flab/run` in its `reads`. */
interface Lists {
  list<K extends string>(kind: K): Promise<Listed<K>[]>
}

export interface Made {
  work: Work
  runs: RunSummary[]
}

/**
 * The work items that say that they came from this conversation, each with its runs, also those
 * that were started later.
 */
export async function madeFrom(reader: Lists, conversation: string): Promise<Made[]> {
  const works = (await reader.list('flab/work')) as Work[]
  const mine = works.filter(
    ({ source }) => source?.kind === 'flab/conversation' && source.id === conversation,
  )
  if (mine.length === 0) return []
  const runs = (await reader.list('flab/run')) as RunSummary[]
  return mine.map((work) => ({ work, runs: runs.filter((run) => run.work?.id === work.ref.id) }))
}

/** A row of the map that belongs to a run: the run, a stage, or an agent of one. */
export type RunRow = AgentRow & Partial<Pick<Agent, 'cannot'>>

const results = { succeeded: 'done', failed: 'failed', cancelled: 'stopped' } as const

function stateOfRun({ state, result }: RunSummary): AgentRowState {
  if (state === 'running') return 'working'
  if (state === 'waiting') return 'asking'
  if (state === 'finished') return result ? results[result] : 'unknown'
  return state
}

function stateOfStep({ state, outcome }: Visit, run: RunSummary): AgentRowState {
  if (state === 'running') return 'working'
  if (state === 'waiting') return 'waiting'
  if (outcome !== undefined) return 'done'
  return run.result === 'cancelled' ? 'stopped' : 'unknown'
}

/** The time from `from` to `to`, without the stretches in which a question of the run was open. */
function without(asked: Run['asked'], from: string, to: string | undefined): AgentSpan[] {
  const spans: AgentSpan[] = []
  const time = (value: string) => Date.parse(value)
  let at = from
  for (const question of asked ?? []) {
    if (question.to !== undefined && time(question.to) <= time(at)) continue
    if (to !== undefined && time(question.from) >= time(to)) break
    if (time(question.from) > time(at)) spans.push({ state: 'there', from: at, to: question.from })
    // Still open, so nothing of the stage comes after it.
    if (question.to === undefined) return spans
    at = question.to
  }
  if (to === undefined || time(to) > time(at)) spans.push({ state: 'there', from: at, to })
  return spans
}

/**
 * The rows of one run: itself below `parent`, its stages below it, and the agents of a stage below
 * that. Only the run holds the question, so that it counts once.
 */
export function runRows(run: Run, parent?: Ref<'flab/agent'>): RunRow[] {
  const { connection, id } = run.ref
  const top = { connection, id }
  const rows: RunRow[] = [
    {
      id,
      ref: top,
      parent: parent ?? null,
      kind: 'run',
      title: run.title,
      state: stateOfRun(run),
      asks: run.question?.text,
      why: run.reason,
      started: run.created,
      ended: run.ended,
      cost: run.usage?.cost,
      ...(run.asked?.length && {
        spans: run.asked.map((span) => ({ ...span, state: 'asking' as const })),
      }),
    },
  ]
  const times = new Map<string, number>()
  for (const visit of run.visits) {
    const number = (times.get(visit.stage) ?? 0) + 1
    times.set(visit.stage, number)
    const [stage, ...others] = visit.agents ?? []
    if (stage) {
      const { started, ended } = stage
      rows.push(
        {
          ...stage,
          kind: 'stage',
          parent: top,
          // It isn't at work while a person is asked about the run.
          spans: stage.spans ?? (started ? without(run.asked, started, ended) : undefined),
        },
        ...others,
      )
      continue
    }
    const asks = run.stages.find((one) => one.name === visit.stage)?.type === 'ask'
    const step = `${id}/${visit.stage}/${number}`
    rows.push({
      id: step,
      ref: { connection, id: step },
      parent: top,
      kind: 'step',
      title: number > 1 ? `${visit.stage} (${number})` : visit.stage,
      state: stateOfStep(visit, run),
      started: visit.started,
      ended: visit.ended,
      // A person decides here, and nothing works.
      ...(asks && { spans: [] }),
    })
  }
  return rows
}

/** The whole map of a conversation: its agents, and below the main one the runs made from it. */
export function mapRows(
  agents: readonly Agent[],
  conversation: Ref<'flab/conversation'>,
  runs: readonly Run[],
): RunRow[] {
  const main = agents[0]?.ref ?? {
    connection: conversation.connection,
    kind: 'flab/agent' as const,
    id: `${conversation.id}/main`,
  }
  return [...agents, ...runs.flatMap((run) => runRows(run, main))]
}

interface Reads extends Lists {
  read<K extends string>(ref: Ref<K>): Promise<unknown>
}

/**
 * The runs that were made from a conversation, whole. One that can't be read is there without its
 * stages. What has finished doesn't change, so `kept` holds on to it.
 */
export async function runsFrom(
  reader: Reads,
  conversation: string,
  kept: Map<string, Run>,
): Promise<Run[]> {
  const made = await madeFrom(reader, conversation)
  const found = made.flatMap(({ runs }) => runs)
  found.sort((a, b) => (a.created ?? '').localeCompare(b.created ?? ''))
  return Promise.all(
    found.map(async (summary) => {
      const { id } = summary.ref
      const before = kept.get(id)
      if (before) return before
      try {
        const run = (await reader.read(summary.ref)) as Run
        if (run.state === 'finished') kept.set(id, run)
        return run
      } catch {
        return { ...summary, stages: [], visits: [] } as unknown as Run
      }
    }),
  )
}
