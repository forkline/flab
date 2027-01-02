/** Where a new conversation will work, and with which engine. Nothing happens before it is sent. */
import { SvelteSet } from 'svelte/reactivity'
import { Checks } from './checks.svelte.ts'
import { type EngineShown, shownAs } from './engines.ts'
import { ownModeOf } from './mode.ts'
import { FLAB } from './set-up.ts'
import type { Described, EngineAbout, NewPlace, Talks, Where } from './source.ts'

export type PlaceType = NewPlace['type']

/** The engine to begin with, if it isn't the usual one of conversations, and its model. */
type Usual = () => Promise<{ engine: string; model?: string | null }>

export class Wish {
  readonly #talks: Talks
  readonly #usual: Usual | undefined
  /**
   * What it is about: a product, empty for none, or `FLAB` for your Flab repository. Missing until
   * the person chooses, and then it is the one of the page.
   */
  chosen = $state<string>()
  /** The place that the person chose, and for which product. It can be before Flab looked there. */
  #type = $state.raw<{ product: string; type: PlaceType }>()
  /** The files to take along. None is ticked at first. */
  readonly taken = new SvelteSet<string>()
  /** What Flab found where it looked last, which can be at another product: see `at`. */
  where = $state.raw<Where>()
  /** The repository that the page was about, which its product doesn't have any more. */
  gone = $state<string>()
  problem = $state<string>()
  engines = $state.raw<string[]>([])
  engine = $state('')
  /** The model of that engine, which nobody has to choose. */
  #model = $state.raw({ engine: '', name: '' })
  #effort = $state.raw({ engine: '', name: '' })
  #mode = $state.raw({ engine: '', name: '' })
  about = $state.raw<Record<string, EngineAbout>>({})
  readonly #checks: Checks
  /** Whether Flab has said which engines there are. */
  learned = $state(false)
  /** Why it didn't, until it does. */
  unlearned = $state<string>()
  /** Goes up each time that it looks. */
  #turn = 0
  #product = $state('')
  /** The repository of that product, once the person chose one or saw which one it is. */
  #repository = $state<string>()
  /** All of that product, which stay known while Flab looks at one and when it can't. */
  #repositories = $state.raw<string[]>([])

  constructor(talks: Talks, usual?: Usual) {
    this.#talks = talks
    this.#usual = usual
    this.#checks = new Checks(talks)
    this.learn()
  }

  /** What is known of the engines, which a conversation that opens changes. */
  learn() {
    void Promise.all([this.#talks.engines(), this.engine ? undefined : this.#usual?.()]).then(
      ([known, usual]) => {
        this.engines = known.engines
        this.about = known.about ?? {}
        if (!this.engine) {
          this.engine = usual?.engine ?? known.default
          this.model = usual?.model ?? ''
        }
        this.learned = true
        this.unlearned = undefined
      },
      (error) => {
        if (!this.learned) this.unlearned = String(error)
      },
    )
  }

  /**
   * Asks an installed engine for its version and whether it is signed in, if Flab can. With `anew` also
   * while it is being asked, for a press.
   */
  check(name: string, anew = false) {
    void this.#checks.ask(name, anew)
  }

  /** What the engines that Flab can ask said about themselves, by their names. */
  get checks() {
    return this.#checks.all
  }

  /** What the popup says of an engine. `harness` is what the session of a conversation says. */
  shown(name: string, harness?: Described): EngineShown {
    return shownAs(name, this.about[name], this.#checks.of(name), harness)
  }

  /** The program of the chosen engine, if it isn't on this computer. */
  get missing() {
    return this.about[this.engine]?.missing
  }

  /** The mode of the engine's own settings where the message would go, as far as Flab knows it. */
  ownMode(product: string) {
    const about = this.about[this.engine]
    const where = this.at(this.chosen === FLAB ? FLAB : product)
    return ownModeOf(this.engine, about, this.type(product), where)
  }

  /** What the engine could be asked for when it last began there. */
  modes(product: string) {
    const { begins } = this.ownMode(product)
    return (begins ? begins.modes : this.about[this.engine]?.modes) ?? []
  }

  /** Empty for the one of the engine's own settings. A mode of one engine is never another's. */
  get mode() {
    return this.#mode.engine === this.engine ? this.#mode.name : ''
  }

  set mode(name: string) {
    this.#mode = { engine: this.engine, name }
  }

  /** Empty for the usual one. A model of one engine is never another's. */
  get model() {
    return this.#model.engine === this.engine ? this.#model.name : ''
  }

  set model(name: string) {
    this.#model = { engine: this.engine, name }
  }

  /**
   * How much effort the model takes, empty for what it takes by itself. Whoever sets another model says
   * whether it goes with that one.
   */
  get effort() {
    return this.#effort.engine === this.engine ? this.#effort.name : ''
  }

  set effort(name: string) {
    this.#effort = { engine: this.engine, name }
  }

  /** What is known now is about your Flab repository. */
  get looksAtFlab() {
    return this.#product === FLAB
  }

  /** What is known of this product, and nothing of the one before it. */
  at(product: string): Where | undefined {
    return this.#product === product ? this.where : undefined
  }

  /** The repositories to choose from, and the one that is chosen, whether Flab can look at it or not. */
  repositories(product: string) {
    return this.#product === product ? this.#repositories : []
  }

  isRepository(name: string) {
    return this.#repository === name
  }

  /**
   * Looks at the folder of the product, or your Flab repository, which changes nothing in it.
   * Without a `repository` it stays the one that it was.
   */
  async look(product: string, repository?: string) {
    const mine = ++this.#turn
    // Nothing of the last one counts any more.
    if (product !== this.#type?.product) this.#type = undefined
    if (product !== this.#product || (repository && repository !== this.#repository)) {
      this.where = undefined
      this.#repository = repository
      this.gone = undefined
      // A file of the same name in another repository is another file.
      this.taken.clear()
    }
    if (product !== this.#product) this.#repositories = []
    this.#product = product
    this.problem = undefined
    if (!product) return
    try {
      const where =
        product === FLAB
          ? await this.#talks.flabPlace()
          : await this.#find(product, this.#repository)
      if (mine !== this.#turn) return
      if (product !== FLAB) {
        if (this.#repository && this.#repository !== where.repository) {
          this.gone = this.#repository
          this.#type = undefined
          this.taken.clear()
        }
        this.#repository = where.repository
        this.#repositories = where.repositories
      }
      this.where = where
      const known = new Set(where.changed.filter(({ stays }) => !stays).map(({ path }) => path))
      for (const path of this.taken) if (!known.has(path)) this.taken.delete(path)
    } catch (error) {
      if (mine === this.#turn) this.problem = String(error)
    }
  }

  /** The first repository of the product only if it has this one no more. */
  async #find(product: string, repository: string | undefined): Promise<Where> {
    try {
      return await this.#talks.where(product, repository)
    } catch (error) {
      const first = repository && (await this.#talks.where(product).catch(() => undefined))
      if (!first || first.repositories.includes(repository)) throw error
      return first
    }
  }

  /** What is chosen. A place that isn't possible is never replaced by another one without a word. */
  type(product: string): PlaceType | undefined {
    if (this.chosen === FLAB) return 'flab'
    if (!product) return 'empty'
    const isGone = this.gone !== undefined && this.#product === product
    const usual = isGone ? undefined : 'copy'
    const type = this.#type?.product === product ? this.#type.type : usual
    return type === 'copy' && this.at(product)?.no_copy !== undefined ? undefined : type
  }

  choose(product: string, type: PlaceType) {
    this.#type = { product, type }
    this.gone = undefined
  }

  place(product: string): NewPlace | undefined {
    const type = this.type(product)
    if (type === 'empty') return { type }
    // Only once the person can see which folder it is.
    if (type === 'flab')
      return this.looksAtFlab && this.where ? { type, seen: this.where.folder } : undefined
    const where = this.at(product)
    if (!where || !type) return
    const { repository, commit, included, folder: seen } = where
    if (type === 'folder') return { type, repository, seen }
    return {
      type,
      repository,
      commit,
      taken: [...this.taken],
      // Those that the person saw, and no others.
      included: included.map(({ path }) => path),
      seen,
    }
  }

  /**
   * Changes when a message would go somewhere else, or to another engine, and not when Flab learns
   * how an engine begins.
   */
  sign(product: string) {
    const place = this.place(product)
    const repository = place && 'repository' in place ? place.repository : undefined
    const seen = place && 'seen' in place ? place.seen : undefined
    const { engine, model, effort, mode } = this
    return JSON.stringify([product, place?.type, repository, seen, engine, model, effort, mode])
  }

  /** Changes when other files would be there, such as after a commit. */
  files(product: string) {
    return JSON.stringify(this.place(product))
  }

  /** The next conversation begins with the default again. */
  done() {
    this.#type = undefined
    this.#mode = { engine: '', name: '' }
    this.taken.clear()
    this.where = undefined
    this.#repository = undefined
  }
}
