/** What the lines of Setup and of Settings share: which one is open, and the changes they ask for. */
import { tick } from 'svelte'
import type { Ready, ReadyState, SettingChange, Wish } from '../ready.ts'
import { type ReadyNow, takingBack, Wisher } from './now.svelte.ts'
import { hasEngine, installed } from './todos.ts'
import { Tries } from './tries.svelte.ts'

/** The keyboard has no place on the page, because what had it is gone. */
export const isLost = () => !document.activeElement || document.activeElement === document.body

/** Leads to a line, and into its first field if there is something to write. */
export async function show(key: string, typing = false) {
  await tick()
  const element = document.getElementById(key)
  if (!element) return
  element.scrollIntoView({ block: 'nearest' })
  const field = typing
    ? element.querySelector<HTMLElement>('.inside :is(input, select, button.main)')
    : undefined
  ;(field ?? element).focus({ preventScroll: true })
}

export class Page {
  /** The one line that is open, so that there is never more than one form. */
  open = $state<string>()
  /** How often the form of a line was saved, so that the next one begins with what is there then. */
  readonly saved = $state<Record<string, number>>({})
  readonly tries: Tries
  /** Whether there was an engine that works when something last changed that. */
  #had = false
  /** The engine that was just chosen, which can be undone. */
  used = $state.raw<{ name: string; change: SettingChange }>()
  readonly wisher: Wisher
  readonly #ready: ReadyNow
  readonly #changed: () => void
  readonly #settle: (key: string) => void

  /** `settle` gets the line that says what was done, after a change that left the keyboard nowhere. */
  constructor(ready: ReadyNow, changed: () => void, settle: (key: string) => void) {
    this.#ready = ready
    this.#changed = changed
    this.#settle = settle
    this.tries = new Tries((name) => ready.ready.tryEngine(name), ready.read)
    this.wisher = new Wisher(ready, changed, (wish) => void this.#after(() => this.#keyOf(wish)))
  }

  /** The parts of a page are only shown once this is known. */
  get now(): ReadyState {
    return this.#ready.now as ReadyState
  }

  get ready(): Ready {
    return this.#ready.ready
  }

  toggle = (key: string) => {
    this.wisher.forget()
    this.open = this.open === key ? undefined : key
  }

  /** Closes the form of a line that is saved, and the line has the keyboard again. */
  close = async (key: string) => {
    this.wisher.forget()
    this.saved[key] = (this.saved[key] ?? 0) + 1
    this.open = undefined
    await tick()
    document.getElementById(`row-${key}`)?.querySelector<HTMLElement>('.line')?.focus()
  }

  lookAgain = async () => {
    await this.#ready.read()
    this.#changed()
  }

  /** Tries one engine, and is over once its result is there. */
  check = async (engine: string) => {
    this.wisher.forget()
    if (this.tries.going.size === 0) this.#had = hasEngine(this.now)
    await this.tries.start(engine)
    // Only the result that changes what is left to do. A later one doesn't move somebody who went on.
    const has = hasEngine(this.now)
    if (has === this.#had) return
    this.#had = has
    await this.#after(() => `engine-${engine}`)
  }

  /** Tries all that are on this computer. */
  checkAll = () => {
    for (const { name } of installed(this.now)) void this.check(name)
  }

  /** One of the engines of `settings.json`, with what can be taken back. */
  use = async (name: 'conversation.engine' | 'tool_maker.engine', engine: string) => {
    this.wisher.forget()
    this.used = undefined
    this.tries.allow(engine)
    try {
      this.used = { name: engine, change: await this.ready.set({ name, value: engine }) }
    } catch (error) {
      this.tries.refuse(engine, error)
    }
    await this.lookAgain()
    await this.#after(() => `engine-${engine}`)
  }

  undoUse = async () => {
    const last = this.used
    if (!last) return
    this.used = undefined
    try {
      // Only if it is still what was chosen here.
      await this.ready.set(takingBack(last.change))
    } catch (error) {
      this.tries.refuse(last.name, error)
    }
    await this.lookAgain()
  }

  async #after(key: () => string) {
    await tick()
    if (isLost()) this.#settle(key())
  }

  /** The line that says what a wish made. */
  #keyOf(wish: Wish): string {
    const { products } = this.now
    if (wish.what === 'git_name') return 'git'
    if (wish.what === 'flab') return 'flab'
    if (wish.what === 'change_product') return `product-${wish.product}`
    if (wish.what === 'locate')
      return `product-${products.find((one) => one.repository === wish.repository)?.name}`
    if (wish.what === 'product')
      return `product-${products.find((one) => one.folder === wish.folder)?.name ?? wish.name}`
    return `engine-${wish.engine}`
  }
}

/** The last folders of a path, for a line that has no room for all of it. */
export function shortPath(path: string) {
  const parts = path.split(/[\\/]/).filter(Boolean)
  return parts.length > 2 ? `…/${parts.slice(-2).join('/')}` : path
}
