/** Writes the values of `settings.json`, each in one step that can be undone. */
import type { KeyName, ModelName, SettingChange, SettingData, SettingName } from '../ready.ts'
import { type ReadyNow, takingBack } from '../setup/now.svelte.ts'
import { engineTitle } from '../setup/todos.ts'
import { Saving } from './saving.svelte.ts'

/** What else a change did, with the model or the engine that goes with it. */
function besides({ name, old, also }: SettingChange, now: ReadyNow['now']): string | undefined {
  if (!also) return
  if (name.endsWith('.engine'))
    return `The model “${String(also.old.value)}” is cleared: it was written for ${engineTitle(now, String(old.value))}.`
  return `${engineTitle(now, String(also.new.value))} is written as its engine, which the model is written for.`
}

export class Values {
  readonly #ready: ReadyNow
  readonly #saving = new Map<SettingName | ModelName | KeyName, Saving>()

  constructor(ready: ReadyNow) {
    this.#ready = ready
  }

  saving(name: SettingName | ModelName | KeyName): Saving {
    const known = this.#saving.get(name) ?? new Saving()
    this.#saving.set(name, known)
    return known
  }

  /**
   * Leaves the model to the engine. A model that an older version wrote for conversations with this
   * engine would count then, so it goes too.
   */
  ownModel(engine: string): Promise<void> {
    const name: ModelName = `models.${engine}`
    return this.saving(name).save(async () => {
      const ready = this.#ready
      const values = ready.now?.settings.values
      const changes: SettingChange[] = []
      if (values?.[name]?.set) changes.push(await ready.ready.set({ name, usual: true }))
      if (values?.[name]?.usual != null)
        changes.push(await ready.ready.set({ name: 'conversation.model', usual: true }))
      await ready.read()
      return async () => {
        try {
          for (const change of changes.toReversed()) await ready.ready.set(takingBack(change))
        } finally {
          await ready.read()
        }
      }
    })
  }

  /** The usual value is taken out of the file, so that the file only says what is different. */
  save(name: SettingName | ModelName | KeyName, value: SettingData | undefined): Promise<void> {
    const ready = this.#ready
    const saving = this.saving(name)
    return saving.save(async () => {
      // The page itself knows the usual keys of an action, and says `undefined` for them.
      const values = ready.now?.settings.values as Record<
        string,
        { usual: SettingData } | undefined
      >
      const usual = value === undefined || value === values?.[name]?.usual
      const change = await ready.ready.set(usual ? { name, usual: true } : { name, value })
      saving.note = besides(change, ready.now)
      await ready.read()
      return async () => {
        // Only if it still is what was saved here. Either way, what is there now is shown.
        try {
          await ready.ready.set(takingBack(change))
        } finally {
          await ready.read()
        }
      }
    })
  }
}
