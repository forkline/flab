/** How much effort a model takes, which each model has levels of its own for, or none. */
import type { KnownModels } from '../form/models.svelte.ts'
import type { Effort } from '../ready.ts'
import { visibly } from '../visibly.ts'

const NAMES: Record<string, string> = { xhigh: 'Extra high', max: 'Max' }

/** What the field says for a level. */
export function nameOfEffort({ value, name }: Effort) {
  if (Object.hasOwn(NAMES, value)) return NAMES[value] as string
  const shown = visibly(name)
  return shown.charAt(0).toUpperCase() + shown.slice(1)
}

const modelOf = (known: KnownModels, model: string | undefined) =>
  known.list?.models.find((one) => one.value === model)

/** The levels of a model, as far as its engine said them. */
export const effortsOf = (known: KnownModels, model: string | undefined) =>
  modelOf(known, model)?.efforts ?? []

export const usualEffort = (known: KnownModels, model: string | undefined) =>
  modelOf(known, model)?.usual_effort

/** The same level for another model, if that has one of this name. Nobody knows what else it would be. */
export const effortFor = (known: KnownModels, model: string | undefined, effort?: string) =>
  effortsOf(known, model).find(({ value }) => value === effort)?.value

export const nameOfLevel = (known: KnownModels, model: string | undefined, effort: string) =>
  nameOfEffort(
    effortsOf(known, model).find(({ value }) => value === effort) ?? {
      value: effort,
      name: effort,
    },
  )
