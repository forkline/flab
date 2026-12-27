/** What is left to set up, in an order that works. See `docs/decisions/0102`. */
import type { ReadyEngine, ReadyProduct, ReadyState } from '../ready.ts'

/** The parts that Flab can't work without. */
export type Part = 'git' | 'flab' | 'engine' | 'product'

export interface ToDo {
  part: Part
  title: string
  why: string
  /** What has to be done before this one. */
  waits: string | undefined
  /** What the button says that leads to it. */
  press: string
}

const TITLES: Record<string, string> = { opencode: 'OpenCode', claude: 'Claude Code' }

/** As people know it. A command of your own keeps its name. */
export const engineTitle = (name: string) =>
  (Object.hasOwn(TITLES, name) ? TITLES[name] : name) ?? name

export const installed = (now: ReadyState): ReadyEngine[] =>
  now.engines.filter((one) => !one.missing)

/** The one to start with: the default, or else one that answered, or else the first. */
export function mainEngine(now: ReadyState): ReadyEngine | undefined {
  const usable = installed(now)
  return usable.find((one) => one.default) ?? usable.find((one) => one.tried?.ok) ?? usable[0]
}

export const placed = (now: ReadyState): ReadyProduct[] => now.products.filter((one) => one.folder)

export const hasEngine = (now: ReadyState) =>
  now.missing_engines.length === 0 && (now.steps.talked || now.engines.some((one) => one.tried?.ok))

export const hasProduct = (now: ReadyState) =>
  placed(now).length > 0 && placed(now).length === now.products.length

export function toDos(now: ReadyState): ToDo[] {
  const all: ToDo[] = []
  if (!now.git.ok)
    all.push({
      part: 'git',
      title: 'Git’s name for you',
      why: 'Git writes your name on each commit, and Flab commits to your Flab repository when you say so.',
      waits: undefined,
      press: 'Set your name',
    })
  if (!now.flab)
    all.push({
      part: 'flab',
      title: 'Your Flab repository',
      why: 'A folder that Git keeps, where your products and factories are written down as files of yours.',
      waits: now.git.ok ? undefined : 'Git’s name for you',
      press: 'Make the repository',
    })
  if (!hasEngine(now)) {
    const main = mainEngine(now)
    all.push({
      part: 'engine',
      title: 'An engine',
      why: 'The program that talks to a model and changes your code, such as OpenCode or Claude Code.',
      waits: undefined,
      press: now.missing_engines.length
        ? 'See the engines'
        : main
          ? `Check ${engineTitle(main.name)}`
          : 'Get an engine',
    })
  }
  if (!hasProduct(now)) {
    const unlocated = now.products.find((one) => !one.folder && one.repository)
    all.push({
      part: 'product',
      title: unlocated ? 'Where your products are' : 'A product',
      why: unlocated
        ? 'Your Flab repository names them, and Flab has to know their folders on this computer.'
        : 'Something you build. Factories and conversations work on its code.',
      waits: !now.flab ? 'your Flab repository' : now.git.ok ? undefined : 'Git’s name for you',
      press: unlocated ? 'Say where it is' : 'Add your product',
    })
  }
  return all
}
