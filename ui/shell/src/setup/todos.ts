/** What is left to set up, in an order that works. See `docs/decisions/0102`. */
import type { ReadyEngine, ReadyProduct, ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'

/** The parts that Flab can't work without. */
export type Part = 'git' | 'flab' | 'engine' | 'product'

export interface ToDo {
  part: Part
  title: string
  /** What it is, for somebody who hears of it for the first time. */
  why: string
  /** What has to be done before this one. */
  waits: string | undefined
  /** What the button says that leads to it. */
  press: string
}

/** An engine as people know it. One that Flab knows nothing of keeps its name. */
export const engineTitle = (now: Pick<ReadyState, 'engines'> | undefined, name: string) =>
  now?.engines.find((one) => one.name === name)?.title ?? name

export const installed = (now: ReadyState): ReadyEngine[] =>
  now.engines.filter((one) => !one.missing)

/** The one to start with: the default, or else one that answered, or else the first that Flab offers. */
export function mainEngine(now: ReadyState): ReadyEngine | undefined {
  const usable = installed(now)
  return (
    usable.find((one) => one.default) ??
    usable.find((one) => one.tried?.ok) ??
    usable.toSorted(
      (one, other) => (one.rank ?? Number.MAX_VALUE) - (other.rank ?? Number.MAX_VALUE),
    )[0]
  )
}

/** What the button says that tries all engines that are here. */
export function pressToCheck(now: ReadyState): string {
  const [only, ...others] = installed(now)
  return only && others.length === 0 ? `Check ${visibly(only.title)}` : 'Check your engines'
}

export const placed = (now: ReadyState): ReadyProduct[] => now.products.filter((one) => one.folder)

/**
 * An engine that isn't on this computer, and that settings.json names, or that a model in it goes to
 * because no engine is named.
 */
export const missingChosen = (now: ReadyState) =>
  (
    [
      ['conversation.engine', 'conversation.model'],
      ['tool_maker.engine', 'tool_maker.model'],
    ] as const
  ).flatMap(([setting, its]) => {
    const { value, set } = now.settings.values[setting]
    const written = now.settings.values[its]
    const model = written.set ? String(written.value) : undefined
    const name = String(value)
    if (!set && model === undefined) return []
    return installed(now).some((one) => one.name === name) ? [] : [{ setting, name, set, model }]
  })

/** The engine of new conversations is here, and it has answered. */
export function hasEngine(now: ReadyState): boolean {
  const chosen = installed(now).find((one) => one.default)
  if (now.missing_engines.length || missingChosen(now).length || !chosen) return false
  return now.steps.talked || !!chosen.tried?.ok
}

/**
 * Those that are being tried and whose result can change which engine new conversations use. The core
 * takes the first in rank that answered, unless the settings name an engine, or a model, which has one.
 */
export function undecided(now: ReadyState, going: ReadonlySet<string>): ReadyEngine[] {
  const { values } = now.settings
  if (values['conversation.engine'].set || values['conversation.model'].set) return []
  const found = installed(now)
  const usual = found.find((one) => one.default)
  const first = usual?.tried?.ok ? (usual.rank ?? Number.MAX_VALUE) : Number.MAX_VALUE
  return found.filter((one) => going.has(one.name) && one.rank !== undefined && one.rank <= first)
}

/**
 * An engine that answered and that Setup offers to name in the settings: in place of a named one that
 * didn't answer, or while none is named and nobody has to wait for the others.
 */
export function offered(now: ReadyState, going: ReadonlySet<string>): ReadyEngine | undefined {
  if (missingChosen(now).length > 0) return
  const { values } = now.settings
  const found = installed(now)
  const usual = found.find((one) => one.default)
  const answered = found.filter((one) => one.tried?.ok && !going.has(one.name))
  if (values['conversation.engine'].set || values['conversation.model'].set)
    return usual?.tried?.ok === false && !going.has(usual.name) ? answered[0] : undefined
  if (usual?.tried?.ok && undecided(now, going).length === 0) return
  return answered.find((one) => one === usual) ?? answered[0]
}

/** What there is to say of the engines that were tried in this window beside the one that works now. */
export function othersTried(
  now: ReadyState,
  { asked, going }: { asked: ReadonlySet<string>; going: ReadonlySet<string> },
): string | undefined {
  const others = installed(now).filter((one) => asked.has(one.name) && !one.default)
  const said = (names: ReadyEngine[], one: string, more: string) =>
    names.length === 0
      ? []
      : names.length === 1
        ? [`${names[0]?.title} ${one}`]
        : [`${names.length} others ${more}`]
  const tried = others.filter((one) => !going.has(one.name))
  const all = [
    ...said(
      others.filter((one) => going.has(one.name)),
      'is still being checked',
      'are still being checked',
    ),
    ...said(
      tried.filter((one) => !one.tried?.ok),
      'didn’t answer',
      'didn’t answer',
    ),
    ...said(
      tried.filter((one) => one.tried?.ok),
      'answered too',
      'answered too',
    ),
  ]
  return all.join(' · ') || undefined
}

/** Flab gives a row for each repository of a product. These are the rows of each product. */
export function byProduct(rows: ReadyProduct[]): [ReadyProduct, ...ReadyProduct[]][] {
  const all = new Map<string, [ReadyProduct, ...ReadyProduct[]]>()
  for (const row of rows) {
    const known = all.get(row.name)
    if (known) known.push(row)
    else all.set(row.name, [row])
  }
  return [...all.values()]
}

/** The products that a run can work on: those with one repository, which is on this computer. */
export const runnable = (now: ReadyState): ReadyProduct[] =>
  byProduct(now.products).flatMap(([first, ...more]) =>
    first.folder && more.length === 0 ? [first] : [],
  )

export const hasProduct = (now: ReadyState) =>
  placed(now).length > 0 && placed(now).length === now.products.length

/** `going` are the engines that are being tried: the step is done once none can change the choice. */
export function toDos(now: ReadyState, going: ReadonlySet<string> = new Set()): ToDo[] {
  const all: ToDo[] = []
  if (!now.git.ok)
    all.push({
      part: 'git',
      title: 'Your name in Git',
      why: 'Git writes it on each commit.',
      waits: undefined,
      press: 'Set your name',
    })
  if (!now.flab)
    all.push({
      part: 'flab',
      title: 'Your Flab repository',
      why: 'A folder of yours, where Flab keeps your products and factories as files.',
      waits: now.git.ok ? undefined : 'your name in Git',
      press: 'Make the repository',
    })
  if (!hasEngine(now) || (!now.steps.talked && undecided(now, going).length > 0)) {
    const main = mainEngine(now)
    all.push({
      part: 'engine',
      title: 'An engine',
      why: 'The program that talks to a model and changes your code.',
      waits: undefined,
      press:
        now.missing_engines.length || missingChosen(now).length
          ? 'See the engines'
          : main
            ? pressToCheck(now)
            : 'Get an engine',
    })
  }
  if (!hasProduct(now)) {
    const unlocated = now.products.find((one) => !one.folder && one.repository)
    all.push({
      part: 'product',
      title: unlocated ? 'Where your products are' : 'A product',
      why: unlocated
        ? 'Your Flab repository names them. Flab needs their folders on this computer.'
        : 'Something you build, that Git keeps.',
      waits: !now.flab ? 'your Flab repository' : now.git.ok ? undefined : 'your name in Git',
      press: unlocated ? 'Say where it is' : 'Add your product',
    })
  }
  return all
}
