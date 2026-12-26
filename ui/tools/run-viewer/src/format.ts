import {
  type Asker,
  calm,
  format,
  type Run,
  type RunStage,
  type Usage,
  type Visit,
} from '@forkline/flab-tool'

/** Undefined when the engine didn't report it. */
export function tokens({ tokens, incomplete }: Usage) {
  // Nothing was reported so far, which isn't the same as nothing.
  if (!tokens || (incomplete && tokens.input + tokens.output === 0)) return
  const compact = (count: number) => format(count, { format: 'compact' })
  return `${compact(tokens.input)} in, ${compact(tokens.output)} out${incomplete ? ', or more' : ''}`
}

/** Undefined when the engine didn't report it. */
export const money = ({ cost, incomplete }: Usage) =>
  cost ? `${format(cost)}${incomplete ? ' or more' : ''}` : undefined

export const duration = (seconds?: number) =>
  seconds === undefined
    ? 'time unknown'
    : format(seconds < 60 ? Math.round(seconds * 10) / 10 : calm(seconds), { format: 'duration' })

export const time = (at?: string) => format(at, { format: 'time' })

/** `feature@4f1c2ab` instead of the full hash. */
export const short = (version?: string) => version?.replace(/@(.{7}).*/, '@$1') ?? 'unknown'
export const hash = (commit?: string) => commit?.slice(0, 7) ?? 'unknown'

/** Says only what Flab knows about who asked, to go after what was done. */
export function by(asker?: Asker) {
  switch (asker?.who) {
    case 'person':
      return 'on this page'
    case 'tool':
      return `on this page, with the tool ${asker.claimed_name}`
    case 'agent':
      if (asker.run === undefined) return 'by an agent in a conversation'
      return `by the agent of run ${asker.run}, in ${asker.stage}`
    case 'account':
      return asker.through === 'command' ? 'with a command' : 'by a program with Flab’s token'
    case 'flab':
      return 'by Flab'
    default:
      return 'by someone Flab doesn’t know'
  }
}

/** The run's own words are for the core. These are for the page. */
export const word = (option: string) =>
  option.charAt(0).toUpperCase() + option.slice(1).replaceAll(/[-_]/g, ' ')

/** Where each answer leads, such as "Accept ends the run as done". */
export function whereTo(stage: RunStage | undefined, visits: Visit[]) {
  const been = new Set(visits.map((visit) => visit.stage))
  return (stage?.next ?? [])
    .map(({ outcome, to }) => {
      const end = { done: 'ends the run as done', stopped: 'ends the run as failed' }[to]
      return `${word(outcome)} ${end ?? `goes ${been.has(to) ? 'back' : 'on'} to ${to}`}.`
    })
    .join(' ')
}

/** The stages as the drawing wants them, which is as they are in a factory's file. */
export function drawn(run: Run) {
  const stages = run.stages.map((stage) => {
    const next = Object.fromEntries(stage.next.map(({ outcome, to }) => [outcome, to]))
    const does =
      stage.type === 'worker'
        ? { worker: stage.worker, checks: stage.checks }
        : stage.type === 'checks'
          ? { checks: stage.checks }
          : stage.type === 'run'
            ? { run: stage.command }
            : stage.type === 'ask'
              ? { ask: stage.question }
              : { foreman: stage.foreman }
    const most = run.allowed?.visits[stage.name] ?? run.limits?.visits
    return [stage.name, { ...does, next, ...(most !== undefined && { limits: { visits: most } }) }]
  })
  // "Finished" would look as if it had worked.
  const visits = run.visits.map((visit) =>
    visit.state === 'finished' && !visit.outcome ? { ...visit, state: 'ended early' } : visit,
  )
  return { start: run.start, stages: Object.fromEntries(stages), visits }
}

export function whatItDoes(stage: RunStage) {
  switch (stage.type) {
    case 'worker': {
      const checks = stage.checks.length ? ` Then Flab checks ${stage.checks.join(', ')}.` : ''
      return `${stage.worker} works on it, with ${stage.engine}${stage.model ? ` and ${stage.model}` : ''}.${checks}`
    }
    case 'checks':
      return `Flab runs the checks ${stage.checks.join(', ')}, without an agent.`
    case 'run':
      return `Flab runs ${stage.command}.`
    case 'ask':
      return `Flab asks you: ${stage.question}`
    case 'foreman':
      return `${stage.foreman} hands work to ${stage.workers.join(', ')}.`
  }
}

/** `build` again gets a number: "build 2". */
export function visitNames(visits: Visit[]) {
  const seen = new Map<string, number>()
  return visits.map(({ stage }) => {
    const count = (seen.get(stage) ?? 0) + 1
    seen.set(stage, count)
    return count > 1 ? `${stage} ${count}` : stage
  })
}
