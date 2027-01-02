/** Which agents belong to whom, what is folded, and what a person has to know at once. */

import { visibly } from '../visibly.ts'

import type { AgentStop } from '../model.ts'

export type AgentRowState =
  | 'queued'
  | 'starting'
  | 'working'
  | 'waiting'
  | 'asking'
  | 'done'
  | 'failed'
  | 'stopped'
  | 'unknown'

/** What names an agent across connections. */
export interface AgentRef {
  connection: string
  id: string
}

/**
 * What a row is, if not an agent: a run, a stage of one that an engine works on, a step that none
 * does, such as a command, or a group of what is at a service and nobody knows who started.
 */
export type AgentKind = 'agent' | 'run' | 'stage' | 'step' | 'group'

/** A stretch of time that was recorded. */
export interface AgentSpan {
  /** `there` says that it ran, and not whether it worked or waited. */
  state: 'there' | 'working' | 'waiting' | 'asking'
  /** Milliseconds or ISO 8601. */
  from: string | number
  /** Missing while it goes on. */
  to?: string | number | null
}

/** One agent on the map. A `flab/agent` fits as it is, as does less. */
export interface AgentRow {
  /** Its name in the list. With `ref`, that counts instead. */
  id: string
  ref?: AgentRef | null
  /** The address of the repository that it works in, if whoever gave it says so. */
  repository?: string[] | null
  /**
   * The agent that started it, by its `ref`, or by its `id` in a list without refs. Missing, or
   * not in the list, for one at the top.
   */
  parent?: string | AgentRef | null
  /** A model wrote it, so it can say anything. */
  title?: string | null
  state: AgentRowState
  kind?: AgentKind | null
  /** What can be done with it now, such as `stop`. */
  can?: readonly string[] | null
  /** A person asked to stop this one alone. */
  stop?: AgentStop | null
  /**
   * When it worked, waited and asked, as far as it was recorded. Without it, only `started` and
   * `ended` are known. With it, nothing is drawn where it says nothing.
   */
  spans?: AgentSpan[] | null
  /** What it does now. */
  doing?: string | null
  /** What it asks you for. */
  asks?: string | null
  /** How many agents it waits for. Only if whoever provides it knows. */
  waits_for?: number | null
  /** Why it failed or stopped. */
  why?: string | null
  /** The other side's own word for its state. */
  word?: string | null
  role?: string | null
  /** Where it is, if that isn't this computer. */
  place?: string | null
  /** When Flab last heard of it, for one whose news come late. Milliseconds or ISO 8601. */
  seen?: string | number | null
  started?: string | number | null
  ended?: string | number | null
  cost?: { amount: number; currency: string } | null
  /** What the other side says came of it, such as a pull request. Never a passed check. */
  reports?: { what: string; url?: string; state?: string; text?: string }[] | null
  /** Closed until the person opens it. */
  folded?: boolean | null
}

export interface AgentNode {
  agent: AgentRow
  children: AgentNode[]
  parent?: AgentNode
}

const named = ({ connection, id }: AgentRef) => `${connection}/${id}`

/** What tells an agent apart from all others. */
export const keyOf = ({ ref, id }: AgentRow) => (ref ? named(ref) : id)

const parentOf = ({ parent }: AgentRow) =>
  typeof parent === 'string' ? parent : parent ? named(parent) : ''

/** In the order of the list, so that nothing jumps when a state changes. */
export function treeOf(agents: readonly AgentRow[]) {
  const nodes = new Map<string, AgentNode>()
  for (const agent of agents) nodes.set(keyOf(agent), { agent, children: [] })
  const tops: AgentNode[] = []
  for (const node of nodes.values()) {
    const parent = nodes.get(parentOf(node.agent))
    // A parent that is below this one would make a circle, and nobody would be seen.
    if (parent && !isAbove(node, parent)) {
      node.parent = parent
      parent.children.push(node)
    } else tops.push(node)
  }
  return { tops, nodes }
}

function isAbove(node: AgentNode, other: AgentNode) {
  for (let at: AgentNode | undefined = other; at; at = at.parent) if (at === node) return true
  return false
}

export function below(node: AgentNode): AgentNode[] {
  return node.children.flatMap((child) => [child, ...below(child)])
}

export interface AgentCounts {
  /** The agents that were started by another one, those in runs too. */
  agents: number
  /** The runs, and how many of the agents work in one. */
  runs: number
  inRuns: number
  /** How many of the agents aren't on this computer. */
  away: number
  working: number
  asking: number
  failed: number
  /** How many of those that ask are elsewhere, by where that is. */
  askingThere: [place: string, count: number][]
  /** Where a group is, of which nobody knows who started what is in it. */
  groups: string[]
}

type Found = Pick<AgentCounts, 'working' | 'asking' | 'failed'>

export function tally(agents: readonly AgentRow[]): Found {
  const counts = { working: 0, asking: 0, failed: 0 }
  for (const { state, kind } of agents) {
    // A run isn't at work itself: its stages are.
    if ((state === 'working' || state === 'starting') && kind !== 'run') counts.working++
    else if (state === 'asking') counts.asking++
    else if (state === 'failed') counts.failed++
  }
  return counts
}

/** An agent, and not a run, a group or a step that no engine works on. */
const isAgent = ({ kind }: AgentRow) => kind !== 'run' && kind !== 'step' && kind !== 'group'

/**
 * Who you talk to: the one without a parent. One that is elsewhere has no parent either if nobody
 * knows who started it, and isn't taken for it, also when it is the only one.
 */
export function mainOf(agents: readonly AgentRow[]) {
  const tops = agents.filter((agent) => !parentOf(agent))
  const here = tops.filter((agent) => !agent.place)
  return here.length === 1 ? here[0] : undefined
}

/**
 * The agents that the counts are about. The one agent without a parent is who you talk to, and
 * doesn't count, unless it asks or has failed. One whose parent isn't in the list counts. A run
 * that failed because something in it did counts once.
 */
export function countedAgents(agents: readonly AgentRow[]) {
  const main = mainOf(agents)
  const { nodes } = treeOf(agents)
  const failedBelow = (agent: AgentRow) => {
    const node = nodes.get(keyOf(agent))
    return !!node && below(node).some((one) => one.agent.state === 'failed')
  }
  // What is in a group may have nothing to do with this map. Only what asks you there counts.
  const inGroup = (agent: AgentRow) => {
    for (let at = nodes.get(keyOf(agent))?.parent; at; at = at.parent) {
      if (at.agent.kind === 'group') return true
    }
    return false
  }
  const found = agents.filter(
    (agent) =>
      agent.kind !== 'group' &&
      (!inGroup(agent) || agent.state === 'asking') &&
      (agent !== main || agent.state === 'asking' || agent.state === 'failed') &&
      !(agent.kind === 'run' && agent.state === 'failed' && failedBelow(agent)),
  )
  const others = agents.filter((agent) => agent !== main && isAgent(agent) && !inGroup(agent))
  const inRun = (agent: AgentRow) => {
    for (let at = nodes.get(keyOf(agent))?.parent; at; at = at.parent) {
      if (at.agent.kind === 'run') return true
    }
    return false
  }
  return {
    agents: others.length,
    runs: agents.filter((agent) => agent.kind === 'run' && !inGroup(agent)).length,
    inRuns: others.filter(inRun).length,
    away: others.filter(({ place }) => place).length,
    found,
  }
}

/** The counts of the folded line. */
export function countAgents(agents: readonly AgentRow[]): AgentCounts {
  const { found, ...all } = countedAgents(agents)
  const there = new Map<string, number>()
  for (const { state, place } of found) {
    if (state === 'asking' && place) there.set(place, (there.get(place) ?? 0) + 1)
  }
  const groups = agents.filter(({ kind }) => kind === 'group').map(({ place }) => place ?? '')
  return { ...all, ...tally(found), askingThere: [...there], groups }
}

/** The words of one count, with where those that ask are if that isn't here. */
export function countedWords({ count, words }: (typeof counted)[number], found: AgentCounts) {
  const n = found[count]
  const there = count === 'asking' ? found.askingThere : []
  const [only] = there
  if (there.length === 1 && only?.[1] === n) return `${words(n)} on ${visibly(only[0])}`
  return [words(n), ...there.map(([place, some]) => `${some} on ${visibly(place)}`)].join(', ')
}

/** Which states a count is about, the order they are said in, and their words. */
export const counted: {
  count: keyof Found
  states: AgentRowState[]
  words(n: number): string
}[] = [
  {
    count: 'working',
    states: ['working', 'starting'],
    words: (n) => `${n} work${n > 1 ? '' : 's'}`,
  },
  { count: 'asking', states: ['asking'], words: (n) => `${n} ask${n > 1 ? '' : 's'} you` },
  { count: 'failed', states: ['failed'], words: (n) => `${n} failed` },
]

const some = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`

/**
 * How many there are: "4 agents", "7 agents, 3 in 2 runs", "3 agents in a run" or "1 run", and
 * behind it how many of them are elsewhere.
 */
export function howMany(counts: AgentCounts) {
  const { agents, runs, away } = counts
  if (away > 0 && away === agents && runs === 0) return `${some(agents, 'agent')} elsewhere`
  const words = howManyHere(counts)
  return counts.away ? `${words}, ${counts.away} elsewhere` : words
}

function howManyHere({ agents, runs, inRuns }: AgentCounts) {
  const where = runs === 1 ? 'a run' : some(runs, 'run')
  if (runs === 0) return agents === 0 ? '' : some(agents, 'agent')
  if (agents === 0) return some(runs, 'run')
  if (inRuns === 0) return `${some(agents, 'agent')}, ${some(runs, 'run')}`
  if (inRuns === agents) return `${some(agents, 'agent')} in ${where}`
  return `${some(agents, 'agent')}, ${inRuns} in ${where}`
}

/** The folded line, such as "4 agents · 2 work · 1 asks you". Empty for one agent. */
export function countWords(agents: readonly AgentRow[]) {
  const found = countAgents(agents)
  const many = howMany(found)
  // The agent that you talk to says itself that it asks, and needs no line. What asks elsewhere does.
  if (!many && found.askingThere.length === 0) {
    // Nothing is surely this one's, and there may be something that is.
    const [there] = found.groups
    return there === undefined ? '' : `Work on ${visibly(there)}`
  }
  const words = [many]
  for (const one of counted) if (found[one.count]) words.push(countedWords(one, found))
  return words.filter(Boolean).join(' · ')
}

/** Over, and nothing that you have to know. */
const over = (agent: AgentRow) => agent.state === 'done' || agent.state === 'stopped'

/** From so many agents on, what is over folds by itself. */
export const many = 30
/** So many agents that are over, next to each other in one branch, become one line. */
const group = 3

export interface Line {
  /** The id of the agent, or `over:` and the id of the parent for agents that share a line. */
  key: string
  /** Missing on a shared line. */
  node?: AgentNode
  /** The agents of a shared line. */
  shared?: AgentNode[]
  depth: number
  /** For each level above this line: whether its line goes on below this one. */
  goesOn: boolean[]
  /** `undefined` for a line that can't be opened. */
  open?: boolean
  /** What a folded line hides. */
  hidden: AgentNode[]
  position: number
  size: number
  parent?: Line
}

export interface Folding {
  /** What the person opened and closed. It counts for more than what folds by itself. */
  chosen: ReadonlyMap<string, boolean>
  /** Stay in view: they are selected or have the focus. */
  keep: readonly (string | null | undefined)[]
}

/** The lines that are in view, from the top. */
export function linesOf(agents: readonly AgentRow[], { chosen, keep }: Folding): Line[] {
  const { tops, nodes } = treeOf(agents)
  const folds = agents.length >= many
  const kept = new Set<AgentNode>()
  for (const key of keep) {
    for (let node = nodes.get(key ?? ''); node; node = node.parent) kept.add(node)
  }
  const lines: Line[] = []

  type Entry = { node: AgentNode } | { shared: AgentNode[]; of: string }

  function entries(children: AgentNode[], of: string): Entry[] {
    const quiet = children.filter(
      (node) => folds && node.children.length === 0 && over(node.agent) && !kept.has(node),
    )
    if (quiet.length < group) return children.map((node) => ({ node }))
    const found: Entry[] = []
    for (const node of children) {
      if (!quiet.includes(node)) found.push({ node })
      else if (node === quiet[0]) found.push({ shared: quiet, of })
    }
    return found
  }

  function add(all: Entry[], depth: number, goesOn: boolean[], parent?: Line) {
    all.forEach((entry, index) => {
      const more = index < all.length - 1
      const at = {
        depth,
        goesOn: depth === 0 ? [] : [...goesOn.slice(0, depth - 1), more],
        position: index + 1,
        size: all.length,
        ...(parent && { parent }),
      }
      if ('shared' in entry) {
        const key = `over:${entry.of}`
        const open = chosen.get(key) ?? false
        const line: Line = { ...at, key, shared: entry.shared, open, hidden: [] }
        if (!open) line.hidden = entry.shared
        lines.push(line)
        if (open) {
          add(
            entry.shared.map((node) => ({ node })),
            depth + 1,
            at.goesOn,
            line,
          )
        }
        return
      }
      const { node } = entry
      const key = keyOf(node.agent)
      const line: Line = { ...at, key, node, hidden: [] }
      lines.push(line)
      if (node.children.length === 0) return
      const quiet = folds && !kept.has(node) && [node, ...below(node)].every((n) => over(n.agent))
      line.open = chosen.get(key) ?? (node.agent.folded && !kept.has(node) ? false : !quiet)
      if (line.open) add(entries(node.children, key), depth + 1, at.goesOn, line)
      else line.hidden = below(node)
    })
  }

  add(
    tops.map((node) => ({ node })),
    0,
    [],
  )
  return lines
}

/**
 * What came of a "Stop" that a person pressed at one agent, in words. It never says that the agent
 * stopped before its engine has.
 */
export function saidOfStop({ state, why }: AgentStop) {
  const words: Record<AgentStop['state'], string> = {
    stopping: 'Stopping it…',
    stopped: 'You stopped it',
    ended: 'It had ended before it could be stopped',
    refused: why ? `It couldn’t be stopped: ${why}` : 'It couldn’t be stopped',
    no_answer: 'The engine didn’t answer, so it may still work',
    lost: 'The engine ended before it said that it stopped',
  }
  return words[state]
}

/**
 * How an agent came to be below another, in words. `above` is the title of that one. A run is below
 * the main agent only because it was made from the conversation, and a stage belongs to its run.
 * Nobody started either of them there.
 */
export function lineage({ kind = 'agent' }: Pick<AgentRow, 'kind'>, above: string) {
  if (kind === 'run') return 'Made from this conversation'
  return kind === 'agent' ? `Started by ${above}` : `Stage of ${above}`
}
