/**
 * The trees of all that works on a work item and on those below it: the conversations here, the runs,
 * and what a link names on a connection that Flab knows.
 */
import {
  type AgentRow,
  type ConnectionAgents,
  keyOf,
  type Link,
  mapRows,
  type Ref,
  type Run,
  type RunRow,
  runRows,
  runsFrom,
  type View,
  visibly,
} from '@forkline/flab-tool'

/** As many trees as are read for one map. */
const most = 20
/** What ended longer ago than this isn't on the map any more. */
const lately = 2 * 86_400_000

const isRecent = (at?: string) => at !== undefined && Date.now() - Date.parse(at) < lately

export async function workingOnWork(
  view: View,
  work: Ref<'flab/work'>,
  finished: Map<string, Run>,
) {
  const [item, below, conversations, summaries] = await Promise.all([
    view.read(work),
    view.list('flab/work', work),
    view.list('flab/conversation', work),
    view.list('flab/run'),
  ])
  const items = [item, ...below]
  const ids = new Set(items.map(({ ref }) => ref.id))
  // One that an engine still works for hasn't ended, however long ago somebody said something.
  const talks = conversations.filter(
    ({ state, runner, changed }) =>
      runner || state === 'working' || state === 'asking' || isRecent(changed),
  )
  const runs = summaries.filter(
    (run) => run.work && ids.has(run.work.id) && (run.state !== 'finished' || isRecent(run.ended)),
  )
  const links = items.flatMap(({ links = [] }) => links)

  const trees = await Promise.all(
    talks.slice(0, most).map(async ({ ref }) => {
      const { agents = [] } = await view.read(ref)
      const made = await runsFrom(view, ref.id, finished)
      return { runs: made, rows: mapRows(agents, ref, made) }
    }),
  )
  const there = new Set(trees.flatMap((tree) => tree.runs.map(({ ref }) => ref.id)))
  const others = runs.filter(({ ref }) => !there.has(ref.id))
  const alone: Run[] = await Promise.all(
    others.slice(0, Math.max(0, most - trees.length)).map(({ ref }) => view.read(ref)),
  )
  const linked = await elsewhere(view, links)

  const more = talks.length + others.length - trees.length - alone.length
  const lines = [
    more > 0 ? `${more} more aren’t here.` : '',
    ...linked.unseen.map(({ title }) => `Flab can’t see inside “${visibly(title)}”.`),
  ].filter(Boolean)
  return {
    runs: [...trees.flatMap((tree) => tree.runs), ...alone],
    rows: [
      ...trees.flatMap((tree) => tree.rows),
      ...alone.flatMap((run) => runRows(run)),
      ...linked.rows,
    ] as RunRow[],
    lines,
  }
}

/** Connections are asked only for what a link on this map names. */
async function elsewhere(view: View, links: Link[]) {
  const names = [...new Set(links.flatMap(({ connection }) => connection ?? []))]
  const answers = new Map<string, ConnectionAgents>()
  await Promise.all(
    names.map(async (id) => {
      const ref: Ref<'flab/connection'> = { connection: id, kind: 'flab/connection', id }
      const found = await view.read(ref).catch(() => undefined)
      if (found) answers.set(id, found)
    }),
  )
  const rows = new Map<string, AgentRow>()
  const unseen: Link[] = []
  for (const link of links) {
    const all = answers.get(link.connection ?? '')?.agents ?? []
    const top = all.find(({ ref }) => ref?.id === link.id)
    if (!top) {
      unseen.push(link)
      continue
    }
    // It and everything below it. What is above it isn't part of this work.
    const tree = new Set([keyOf(top)])
    rows.set(keyOf(top), { ...top, parent: null })
    for (let grew = true; grew; ) {
      grew = false
      for (const agent of all) {
        const { parent } = agent
        const above =
          typeof parent === 'string' ? parent : parent && `${parent.connection}/${parent.id}`
        if (!above || !tree.has(above) || tree.has(keyOf(agent))) continue
        tree.add(keyOf(agent))
        rows.set(keyOf(agent), agent)
        grew = true
      }
    }
  }
  return { rows: [...rows.values()], unseen }
}
