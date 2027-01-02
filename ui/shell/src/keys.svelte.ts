/** The keys that count in this window, from what `settings.json` says. See `keys.ts`. */
import { ACTIONS, type Action, type ActionId, chordOf, resolve } from './keys.ts'

class Chosen {
  now = $state.raw(resolve(undefined))
  #written = 'null'

  /** What `settings.json` has as `keys`. */
  use(written: unknown) {
    const text = JSON.stringify(written ?? null)
    if (text === this.#written) return
    this.#written = text
    this.now = resolve(written)
  }

  of = (id: ActionId) => this.now.keys[id]

  /** The action whose keys these are. */
  actionFor(event: KeyboardEvent): ActionId | undefined {
    const chord = chordOf(event)
    return (Object.keys(ACTIONS) as ActionId[]).find((id) => this.now.keys[id] === chord)
  }

  /**
   * Those that a tool's page has to know, for its first script: keys and their action in turn.
   * `searches`: the tool finds words in what it shows. Otherwise those keys are the browser's.
   */
  inTools(searches: boolean): string[] {
    return (Object.entries(ACTIONS) as [ActionId, Action][])
      .filter(([, action]) => action.inTools === true || (searches && action.inTools === 'search'))
      .flatMap(([id]) => [this.now.keys[id], id])
  }
}

export const chosenKeys = new Chosen()
