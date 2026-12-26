import '@forkline/flab-tool/base.css'
import './style.css'
import {
  connect,
  type Factory,
  format,
  type PlanStage,
  type Ref,
  type Run,
  type RunStage,
  type RunSummary,
  type Stage,
  type StagesData,
  stages,
  type View,
} from '@forkline/flab-tool'

const flab = await connect<{
  inputs: { factory: 'flab/factory' }
  selects: { stage: 'flab/stage' }
}>()

/** So many of the last runs can be chosen. */
const most = 10

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, text = '', id = '') =>
  Object.assign(document.createElement(tag), { textContent: text, id })
const header = make('header')
const title = make('h1')
const runLabel = make('label', 'Run')
const picker = make('select')
const note = make('p', '', 'note')
note.setAttribute('role', 'status')
const place = make('div', '', 'way')
runLabel.append(picker)
header.append(title, runLabel)
document.body.append(header, note, place)

let factory: Factory | undefined
let runs: RunSummary[] = []
/** The run that is drawn, by its id. Empty for none. */
let chosen = ''
let run: Run | undefined
let selected: string | null = null
let view: View | undefined

const drawing = stages(place, {
  label: 'Stages',
  empty: 'No stages yet.',
  onSelect(stage) {
    selected = stage
    drawing.change({ selected })
    void flab.select('stage', factory ? stageRef(factory.name, stage) : null)
  },
})

const stageRef = (name: string, stage: string): Ref<'flab/stage'> => ({
  connection: 'local',
  kind: 'flab/stage',
  id: `${name}/${stage}`,
})

async function load(ref: Ref<'flab/factory'>, view: View) {
  try {
    const [read, all] = await Promise.all([view.read(ref), view.list('flab/run')])
    factory = read
    runs = all
      .filter((one) => one.factory?.startsWith(`${ref.id}@`))
      .toSorted((a, b) => (b.created ?? '').localeCompare(a.created ?? ''))
      .slice(0, most)
    await readRun(view)
    show()
  } catch (error) {
    drawing.fail(`The factory can’t be read. ${(error as Error).message}`, '', () =>
      load(ref, view),
    )
  }
}

async function readRun(view: View) {
  const one = runs.find(({ ref }) => ref.id === chosen)
  run = one ? await view.read(one.ref) : undefined
}

picker.onchange = async () => {
  chosen = picker.value
  if (view) await readRun(view)
  show()
}

function show() {
  if (!factory) return
  title.textContent = factory.name
  options()
  drawing.show(run ? ofRun(run) : ofFile(factory))
  note.textContent = run ? aboutRun(run, factory) : aboutFile(factory)
}

/** The same elements while nothing changes, so that an open list stays open. */
let listed = ''
function options() {
  const rows = [
    ['', runs.length > 0 ? 'None' : 'No runs yet'],
    ...runs.map((one) => {
      const when = one.created ? `, ${format(one.created, { format: 'time' })}` : ''
      return [one.ref.id, `${one.title} (${one.result ?? one.state}${when})`]
    }),
  ] as [string, string][]
  const now = JSON.stringify(rows)
  if (now !== listed) {
    listed = now
    picker.replaceChildren(...rows.map(([value, words]) => new Option(words, value)))
  }
  picker.value = chosen
}

function ofFile(factory: Factory): StagesData {
  const plan = factory.draft?.plan ?? factory.plan
  return { start: plan.start, stages: plan.stages }
}

function aboutFile(factory: Factory) {
  const plan = factory.draft?.plan ?? factory.plan
  const words = []
  if (factory.draft) words.push('This is your draft, which isn’t saved.')
  if (!plan.complete) words.push('The file can’t be read past a mistake, so stages can be missing.')
  return words.join(' ')
}

/** The plan that the run pinned, with where it went. */
function ofRun(run: Run): StagesData {
  const pinned = run.stages.map((stage): [string, Stage] => {
    const visits = run.allowed?.visits[stage.name] ?? run.limits?.visits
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
              : { foreman: stage.foreman, workers: stage.workers }
    return [stage.name, { ...does, next, ...(visits !== undefined && { limits: { visits } }) }]
  })
  // "Finished" would look as if it had worked.
  const visits = run.visits.map((visit) =>
    visit.state === 'finished' && !visit.outcome ? { ...visit, state: 'ended early' } : visit,
  )
  return { start: run.start, stages: Object.fromEntries(pinned), visits }
}

function aboutRun(run: Run, factory: Factory) {
  const at = run.question?.stage ?? run.visits.at(-1)?.stage
  const where = {
    queued: 'It is about to start.',
    running: `Now at ${at ?? 'the start'}.`,
    waiting: `Waiting for you at ${at}.`,
    unknown: `It stopped half way, at ${at ?? 'the start'}.`,
    finished: `It ${run.result ?? 'finished'}${at ? `, last at ${at}` : ''}.`,
  }[run.state]
  return `${where}${otherThanFile(run, factory)}`
}

/** What the file says differently from what the run pinned. */
function otherThanFile(run: Run, factory: Factory) {
  if (!isSame(run, factory)) return ' The file has another plan now than this run.'
  // It can also be a limit that this run alone was started with.
  const [had, now] = [run.limits?.visits, factory.plan.limits.visits]
  if (had === undefined || had === now) return ''
  return ` This run had a limit of ${had} visits, and the file says ${now} now.`
}

/** Whether the file still has the stages that the run pinned. */
function isSame(run: Run, { plan, workers }: Factory) {
  if (plan.start !== run.start) return false
  const planned = (stage: PlanStage) => [
    stage.name,
    stage.does,
    stage.roles,
    stage.command ?? stage.question ?? '',
    stage.gates,
    stage.next.map(({ on, to }) => `${on} ${to}`).toSorted(),
    stage.does === 'work' ? engineOf(workers[stage.roles[0] ?? '']) : '',
  ]
  const pinned = (stage: RunStage) => [
    stage.name,
    { worker: 'work', checks: 'check', run: 'command', ask: 'ask', foreman: 'foreman' }[stage.type],
    stage.type === 'worker'
      ? [stage.worker]
      : stage.type === 'foreman'
        ? [stage.foreman, ...stage.workers]
        : [],
    stage.type === 'run' ? stage.command : stage.type === 'ask' ? stage.question : '',
    stage.type === 'worker' || stage.type === 'checks' ? stage.checks : [],
    stage.next.map(({ outcome, to }) => `${outcome} ${to}`).toSorted(),
    stage.type === 'worker' ? engineOf(stage) : '',
  ]
  const text = (all: unknown[]) => JSON.stringify(all.map((one) => JSON.stringify(one)).toSorted())
  return text(plan.stages.map(planned)) === text(run.stages.map(pinned))
}

function engineOf(worker: { engine: string; model?: string | undefined } | undefined) {
  return worker ? `${worker.engine} ${worker.model ?? ''}` : ''
}

// Last, because these call back at once, and need all of the above.
flab.onSelected('stage', (ref) => {
  const [name, stage] = ref?.id.split('/') ?? []
  if (factory && name !== factory.name) return
  selected = stage ?? null
  drawing.change({ selected })
})

flab.watch('factory', (ref, next) => {
  view = next
  if (!next.isUpdate) {
    // Another factory has other stages.
    if (factory) void flab.select('stage', null)
    factory = run = undefined
    runs = []
    chosen = ''
    selected = null
    title.textContent = note.textContent = ''
    drawing.change({ selected })
    drawing.loading()
  }
  header.hidden = !ref
  if (!ref) return void showNone(next)
  drawing.change({ empty: 'No stages yet.' })
  void load(ref, next)
})

/** There may be none to choose, which is a different thing to say. */
async function showNone(next: View) {
  const found = await next.list('flab/factory').catch(() => undefined)
  if (view !== next) return
  drawing.change({
    empty:
      found?.length === 0
        ? 'No factory yet, so there are no stages to draw.'
        : 'Choose a factory, and its stages are drawn here.',
  })
  drawing.show(undefined)
}
