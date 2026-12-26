/**
 * Which things are one, by the addresses and links that Flab has, and never by a similar title. Both
 * "Needs you" and "Since you looked" ask here, so that what one of them has, the other one hasn't.
 */
import type { AgentRef, AgentRow } from './blocks/agents-tree.ts'
import type { Ref, RunSummary, Ticket, Work } from './model.ts'

/** The address of a thing as two of them are compared. */
export const comparable = (url: string) => url.replace(/\/+$/, '').toLowerCase()

/** An agent of a connection, with the one at the top of its tree and all below that one. */
export interface Tree {
  root: AgentRow
  all: AgentRow[]
}

export interface Links {
  run(run: Pick<RunSummary, 'ref' | 'work' | 'of'>): string
  /** A ticket, a pull request or anything else with an address. */
  url(address: string): string
  conversation(conversation: { ref: Ref; work?: string | Ref }): string
  /** Where the trees of one connection go. */
  trees(agents: readonly AgentRow[]): (Tree & { key: string })[]
}

const idOf = (ref: AgentRef | string | null | undefined) =>
  typeof ref === 'string' || !ref ? ref : `${ref.connection}/${ref.id}`

/** The address of each pull request that an agent says it left. */
export const pullsOf = ({ reports }: AgentRow) =>
  (reports ?? []).flatMap(({ what, url }) => (what === 'pull_request' && url ? [url] : []))

export function links(facts: {
  works?: readonly Work[]
  runs?: readonly RunSummary[]
  tickets?: readonly Ticket[]
}): Links {
  const { works = [], runs = [], tickets = [] } = facts
  const byAddress = new Map<string, Work>()
  const note = (url: string | undefined, work: Work) => {
    if (!url) return
    const at = comparable(url)
    // An open one says more than one that is closed.
    const known = byAddress.get(at)
    if (!known || (known.state !== 'open' && work.state === 'open')) byAddress.set(at, work)
  }
  // What an item was made from counts before what was added to it as a link.
  for (const work of works) note(work.source?.url, work)
  const made = new Set(byAddress.keys())
  for (const work of works) {
    for (const { url } of work.links ?? []) if (!made.has(comparable(url))) note(url, work)
  }
  /** As one connection writes it, so that the same address always gives the same words. */
  const written = new Map<string, string>()
  /** The issue that says that a pull request closes it. */
  const issueOf = new Map<string, string>()
  const runOfPull = new Map<string, string>()
  const pullOfRun = new Map<string, string>()
  for (const { url, type, changes, made_by_run } of tickets) {
    const at = comparable(url)
    if (!written.has(at)) written.set(at, url)
    if (made_by_run) {
      runOfPull.set(at, made_by_run)
      pullOfRun.set(made_by_run, url)
    }
    if (type === 'change') continue
    for (const change of changes ?? []) issueOf.set(comparable(change.url), url)
  }
  const workOfRun = new Map(runs.map(({ ref, work }) => [ref.id, work?.id]))

  function url(address: string): string {
    const at = comparable(address)
    const work = byAddress.get(at)
    if (work) return `work ${work.ref.id}`
    const issue = issueOf.get(at)
    if (issue && comparable(issue) !== at) return url(issue)
    const run = runOfPull.get(at)
    if (run) {
      const itsWork = workOfRun.get(run)
      return itsWork ? `work ${itsWork}` : `run ${run}`
    }
    return `ticket ${written.get(at) ?? address}`
  }

  return {
    url,
    run({ ref, work, of }) {
      if (work) return `work ${work.id}`
      // A check of a pull request is about that one, whatever it left.
      const pull = of?.url ?? pullOfRun.get(ref.id)
      return pull ? url(pull) : `run ${ref.id}`
    },
    conversation({ ref, work }) {
      const id = typeof work === 'string' ? work : work?.id
      return id ? `work ${id}` : `conversation ${ref.id}`
    },
    trees(agents) {
      const nameOf = (row: AgentRow) => idOf(row.ref) ?? row.id
      const byName = new Map(agents.map((row) => [nameOf(row), row]))
      const trees = new Map<string, Tree>()
      for (const row of agents) {
        let root = row
        const seen = new Set([nameOf(row)])
        for (;;) {
          const above = byName.get(idOf(root.parent) ?? '')
          if (!above || seen.has(nameOf(above))) break
          seen.add(nameOf(above))
          root = above
        }
        const tree = trees.get(nameOf(root))
        if (tree) tree.all.push(row)
        else trees.set(nameOf(root), { root, all: [row] })
      }
      return [...trees].map(([name, tree]) => {
        // With several pull requests, it is a thing of its own.
        const keys = new Set(tree.all.flatMap(pullsOf).map(url))
        const [only] = keys
        return { ...tree, key: keys.size === 1 && only ? only : `agent ${name}` }
      })
    },
  }
}
