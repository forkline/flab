/** Works out where the stages of a factory go and how the lines between them run. No drawing. */

export interface Stage {
  worker?: string
  run?: string
  ask?: string
  foreman?: string
  /** Those that a foreman hands work to. */
  workers?: readonly string[]
  checks?: readonly string[]
  /** How often it may run. */
  limits?: { visits?: number }
  /** Where each outcome leads. One name when there is only one way. */
  next?: string | Readonly<Record<string, string>>
}

export interface Edge {
  from: number
  to: number
  /** The names of the outcomes that lead this way. Empty when there is only one way. */
  outcomes: string[]
}

/** A stage in the plan of a factory, as `flab/factory` gives it. */
export interface PlannedStage {
  name: string
  does?: 'work' | 'check' | 'command' | 'ask' | 'foreman' | undefined
  roles?: readonly string[]
  command?: string | undefined
  question?: string | undefined
  gates?: readonly string[]
  visits?: number
  next?: readonly { on: string; to: string }[]
}

/** The same as in a factory's YAML. */
export function fromPlan(plan: readonly PlannedStage[]): Record<string, Stage> {
  return Object.fromEntries(
    plan.map(({ name, does, roles = [], command, question, gates = [], visits, next = [] }) => {
      const [first, ...others] = roles
      const stage: Stage = {
        ...(does === 'work' && { worker: first ?? '' }),
        ...(does === 'foreman' && { foreman: first ?? '' }),
        ...(does === 'command' && { run: command ?? '' }),
        ...(does === 'ask' && { ask: question ?? '' }),
        workers: does === 'work' || does === 'foreman' ? others : roles,
        checks: gates,
        ...(visits !== undefined && { limits: { visits } }),
        next: Object.fromEntries(next.map(({ on, to }) => [on, to])),
      }
      return [name, stage]
    }),
  )
}

const ends = ['done', 'stopped']
export const isEnd = (name: string) => ends.includes(name)

/**
 * Orders the stages so that work moves forward as much as possible, and lists where it can go. The
 * ends come last, and so do stages that nothing leads to.
 */
export function orderStages(stages: Readonly<Record<string, Stage>>, start?: string) {
  const nextOf = (name: string): [string, string][] => {
    const next = Object.hasOwn(stages, name) ? stages[name]?.next : undefined
    if (typeof next === 'string') return [['', next]]
    return Object.entries(next ?? {}).map(([outcome, to]) => [outcome, String(to)])
  }
  const seen = new Set<string>()
  const order: string[] = []
  const visit = (name: string) => {
    if (seen.has(name)) return
    seen.add(name)
    // The first outcome is usually the good one. Visiting it last puts it right behind.
    for (const [, to] of nextOf(name).reverse()) if (!isEnd(to)) visit(to)
    order.unshift(name)
  }
  const names = Object.keys(stages)
  const first = start ?? names[0]
  if (first !== undefined) visit(first)
  const reached = order.splice(0)
  for (const name of names) visit(name)
  const reachable = [...reached, ...order.filter((name) => !reached.includes(name))]
  const targets = new Set(reachable.flatMap((name) => nextOf(name).map(([, to]) => to)))
  const all = [...reachable, ...ends.filter((end) => targets.has(end) && !reachable.includes(end))]

  const edges: Edge[] = []
  all.forEach((name, from) => {
    for (const [outcome, target] of nextOf(name)) {
      const to = all.indexOf(target)
      const same = edges.find((edge) => edge.from === from && edge.to === to)
      if (same) same.outcomes.push(outcome)
      else edges.push({ from, to, outcomes: outcome ? [outcome] : [] })
    }
  })
  return { names: all, edges }
}

/** A line that goes around other stages, on one side of them. */
export interface Arc {
  edge: Edge
  side: 'skip' | 'back'
  /** 0 is next to the stages. */
  lane: number
  /** Where it leaves and arrives, as a share of the stage's side. */
  leaves: number
  arrives: number
}

/**
 * Gives every line that can't be straight a lane of its own, so that no two lie on each other. With
 * `together`, the lines that lead to the same stage share their lane and arrive in one place, because
 * they can't be mistaken for each other. That keeps the lanes few.
 */
export function routeArcs(edges: Edge[], selfSide: 'skip' | 'back', together = false): Arc[] {
  const arcs: Arc[] = edges
    .filter(({ from, to }) => to !== from + 1)
    .map((edge) => ({
      edge,
      side: edge.from === edge.to ? selfSide : edge.to > edge.from ? 'skip' : 'back',
      lane: 0,
      leaves: 0,
      arrives: 0,
    }))
  for (const side of ['skip', 'back'] as const) {
    const here = arcs.filter((arc) => arc.side === side)
    const groups = new Map<string, Arc[]>()
    for (const [at, arc] of here.entries()) {
      const { from, to } = arc.edge
      const key = together && from !== to ? `to ${to}` : `line ${at}`
      groups.set(key, [...(groups.get(key) ?? []), arc])
    }
    const spans = [...groups.values()].map((group) => {
      const places = group.flatMap(({ edge }) => [edge.from, edge.to])
      return { group, low: Math.min(...places), high: Math.max(...places), lane: 0 }
    })
    // Short ones first, so that they lie inside the long ones.
    spans.sort((a, b) => a.high - a.low - (b.high - b.low) || a.low - b.low)
    const placed: typeof spans = []
    for (const span of spans) {
      const near = placed.filter((other) => other.low <= span.high && span.low <= other.high)
      while (near.some((other) => other.lane === span.lane)) span.lane++
      placed.push(span)
      for (const arc of span.group) arc.lane = span.lane
    }
    spreadPorts(here, together)
  }
  return arcs
}

/**
 * Spreads the places where lines touch a stage. Lines that go towards the start touch it nearer to
 * the start, and among those the outer lanes further away from it. That way they don't cross.
 */
function spreadPorts(arcs: Arc[], together: boolean) {
  const stages = new Set(arcs.flatMap(({ edge }) => [edge.from, edge.to]))
  for (const stage of stages) {
    const ports: { order: number; set(share: number): void }[] = []
    const arriving: Arc[] = []
    for (const arc of arcs) {
      const { from, to } = arc.edge
      const setLeaves = (share: number) => {
        arc.leaves = share
      }
      const setArrives = (share: number) => {
        arc.arrives = share
      }
      if (from === to) {
        if (from === stage)
          ports.push({ order: -0.5, set: setArrives }, { order: 0.5, set: setLeaves })
        continue
      }
      const other = from === stage ? to : to === stage ? from : undefined
      if (other === undefined) continue
      const order = other < stage ? arc.lane - 1_000 : 1_000 - arc.lane
      if (from === stage) ports.push({ order, set: setLeaves })
      else if (together) arriving.push(arc)
      else ports.push({ order, set: setArrives })
    }
    const [first] = arriving
    if (first) {
      const order = first.edge.from < stage ? first.lane - 1_000 : 1_000 - first.lane
      ports.push({
        order,
        set(share) {
          for (const arc of arriving) arc.arrives = share
        },
      })
    }
    ports.sort((a, b) => a.order - b.order)
    ports.forEach(({ set }, index) => {
      set((index + 1) / (ports.length + 1))
    })
  }
}

/** How far apart the lanes next to a column of stages are, and how many of them there is room for. */
export function laneRoom(width: number, skip: number, back: number) {
  const narrowest = 7
  // The boxes keep most of the width.
  const room = Math.max(0, width - Math.max(220, width * 0.6) - 20)
  const lane = Math.max(narrowest, Math.min(13, Math.floor(room / Math.max(1, skip + back))))
  const fit = Math.floor(room / lane)
  // Each side gets its share, and what one doesn't need goes to the other.
  const half = Math.max(Math.floor(fit / 2), fit - back)
  const most = { skip: Math.min(skip, half), back: 0 }
  most.back = Math.min(back, fit - most.skip)
  return { lane, most }
}

/**
 * A line beside a column of stages, from the side of one to the side of another. It is drawn from
 * where it leads, so that the dashes of lines that share a way fall together.
 */
export function aroundPath(
  { side, lane: at }: Pick<Arc, 'side' | 'lane'>,
  from: { y: number; edge: number },
  to: { y: number; edge: number },
  column: number,
  lane: number,
) {
  const direction = side === 'skip' ? -1 : 1
  const x = column + direction * ((at + 1) * lane + 3)
  const x1 = to.edge + 2 * direction
  const turn = to.y < from.y ? -1 : 1
  const r = Math.min(9, Math.abs(to.y - from.y) / 2)
  return {
    line:
      `M${x1} ${to.y}H${x - direction * r}Q${x} ${to.y} ${x} ${to.y - turn * r}` +
      `V${from.y + turn * r}Q${x} ${from.y} ${x - direction * r} ${from.y}H${from.edge}`,
    tip: `M${x1 + direction * 6} ${to.y - 5}l${-direction * 6} 5l${direction * 6} 5`,
  }
}
