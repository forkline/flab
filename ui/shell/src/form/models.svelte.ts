/** The models that the engines offer, as Flab last heard them, for as long as a page is open. */
import type { EngineModels, Model, Ready } from '../ready.ts'

export interface KnownModels {
  list: EngineModels | undefined
  asking: boolean
  /** Why there is nothing newer. */
  problem: string | undefined
}

const words = (error: unknown) => String(error instanceof Error ? error.message : error)

export class ModelsOf {
  /** Flab has answered with what it keeps, so the usual model of each engine is known. */
  heard = $state(false)
  /** Why it didn't, until it does. */
  unheard = $state<string>()
  #lists = $state.raw<Record<string, EngineModels>>({})
  #asking = $state<Record<string, boolean>>({})
  #problems = $state<Record<string, string | undefined>>({})
  readonly #from: Pick<Ready, 'models' | 'askModels'>

  constructor(from: Pick<Ready, 'models' | 'askModels'>) {
    this.#from = from
  }

  of(engine: string): KnownModels {
    return {
      list: Object.hasOwn(this.#lists, engine) ? this.#lists[engine] : undefined,
      asking: this.#asking[engine] === true,
      problem: this.#problems[engine],
    }
  }

  /** What Flab has already. It starts no engine, and without it a model can still be written. */
  async read() {
    const lists = await this.#from.models().then(
      (lists) => {
        this.heard = true
        this.unheard = undefined
        return lists
      },
      (error) => {
        if (!this.heard) this.unheard = words(error)
        return this.#lists
      },
    )
    // What went wrong before an engine was heard anew, such as by its check, is over.
    for (const [engine, list] of Object.entries(lists)) {
      if (list.at !== this.#lists[engine]?.at) this.#problems[engine] = undefined
    }
    this.#lists = lists
  }

  /** Starts the engine to hear it anew. */
  async ask(engine: string) {
    if (this.#asking[engine]) return
    this.#asking[engine] = true
    this.#problems[engine] = undefined
    try {
      const { ok, said, engine: list } = await this.#from.askModels(engine)
      this.#lists = { ...this.#lists, [engine]: list }
      if (!ok) this.#problems[engine] = said ?? 'It didn’t answer.'
    } catch (error) {
      this.#problems[engine] = words(error)
    } finally {
      this.#asking[engine] = false
    }
  }
}

/** Those that have every word that was typed, in their name, their value or their group. */
export function matching(models: Model[], typed: string): Model[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean)
  return models.filter(({ value, name, group }) => {
    const all = `${name} ${value} ${group ?? ''}`.toLowerCase()
    return words.every((word) => all.includes(word))
  })
}

/** In the order of the engine, with those of one group together. */
export function inGroups(models: Model[]): [string | null, Model[]][] {
  return [...Map.groupBy(models, ({ group }) => group ?? null)]
}

/** The name that the engine gave a model, or else the value that it was asked for with. */
export const nameOfModel = (known: KnownModels, value: string) =>
  known.list?.models.find((one) => one.value === value)?.name ?? value

/** The engine’s own model, in words. `value` is the one that it has, if that is known. */
export const ownWords = (engine: string, known: KnownModels, value = known.list?.own) =>
  `${engine}’s own${value ? ` (${nameOfModel(known, value)})` : ''}`

export const usualWords = (known: KnownModels, usual: string) =>
  `Usual: ${nameOfModel(known, usual)}`

/** What counts if nobody chooses, in words. */
export const unchosenWords = (engine: string, known: KnownModels, usual?: string | null) =>
  usual ? usualWords(known, usual) : ownWords(engine, known)
