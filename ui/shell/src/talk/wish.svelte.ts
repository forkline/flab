/** Where a new conversation will work, and with which engine. Nothing happens before it is sent. */
import { SvelteSet } from 'svelte/reactivity'
import { Checks } from './checks.svelte.ts'
import { type EngineShown, shownAs } from './engines.ts'
import { firstModeOf, ownModeOf } from './mode.ts'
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
  /** The branch that a private copy starts from, if not the one of the person’s folder. */
  #from = $state.raw<{ product: string; repository: string; name: string; commit: string }>()
  /** The commands that prepare a copy which the person didn’t allow, as `content` names them. */
  #refused = $state<string>()
  /** What Flab found where it looked last, which can be at another product: see `at`. */
  where = $state.raw<Where>()
  /** The repository that the page was about, which its product doesn't have any more. */
  gone = $state<string>()
  problem = $state<string>()
  engines = $state.raw<string[]>([])
  #engine = $state('')
  /** The next one begins with what Flab says, which can be another engine than here before. */
  #begins = true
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

  /**
   * What is known of the engines, which a conversation that opens changes. With `isNew`, a new one is on
   * the screen, and begins with the engine, the model and the effort that Flab names.
   */
  learn(isNew = true) {
    const begins = isNew && this.#begins
    void Promise.all([this.#talks.engines(), begins ? this.#usual?.() : undefined]).then(
      ([known, usual]) => {
        this.engines = known.engines
        this.about = known.about ?? {}
        // Not over what somebody chose meanwhile.
        if (begins && this.#begins) {
          const { engine, model } = usual ?? { engine: known.default, model: known.model }
          this.engine = engine
          this.model = model ?? ''
          this.effort = (!usual && known.effort) || ''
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

  get engine() {
    return this.#engine
  }

  set engine(name: string) {
    this.#begins = false
    this.#engine = name
  }

  /** What the popup says of an engine. `harness` is what the session of a conversation says. */
  shown(name: string, harness?: Described): EngineShown {
    return shownAs(name, this.about[name], this.#checks.of(name), harness)
  }

  /** The program of the chosen engine, if it isn't on this computer. */
  get missing() {
    return this.about[this.engine]?.missing
  }

  /**
   * The mode in which the conversation begins there if nobody chooses one, as far as Flab knows it. What
   * makes something for Flab has another usual engine, and the mode of that one's own settings.
   */
  ownMode(product: string) {
    const about = this.about[this.engine]
    const where = this.at(this.chosen === FLAB ? FLAB : product)
    const modeOf = this.#usual ? ownModeOf : firstModeOf
    return modeOf(this.engine, about, this.type(product), where)
  }

  /** What the engine could be asked for when it last began there. */
  modes(product: string) {
    const { begins } = this.ownMode(product)
    return (begins ? begins.modes : this.about[this.engine]?.modes) ?? []
  }

  /** Empty for the one in which it begins by itself. A mode of one engine is never another's. */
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
    this.#begins = false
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
    this.#begins = false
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
      // And a branch of the same name another branch.
      this.#from = undefined
    }
    if (product !== this.#product) this.#repositories = []
    this.#product = product
    this.problem = undefined
    if (!product) return
    try {
      const where =
        product === FLAB
          ? await this.#talks.flabPlace()
          : await this.#find(product, this.#repository, this.from(product)?.commit)
      if (mine !== this.#turn) return
      if (product !== FLAB) {
        if (this.#repository && this.#repository !== where.repository) {
          this.gone = this.#repository
          this.#type = undefined
          this.taken.clear()
        }
        this.#repository = where.repository
        this.#repositories = where.repositories
        // It can have new commits since it was chosen.
        const from = this.#from
        const now = where.branches?.find(({ name }) => name === from?.name)
        if (from && now) this.#from = { ...from, commit: now.commit }
      }
      this.where = where
      const known = new Set(where.changed.filter(({ stays }) => !stays).map(({ path }) => path))
      for (const path of this.taken) if (!known.has(path)) this.taken.delete(path)
    } catch (error) {
      if (mine === this.#turn) this.problem = String(error)
    }
  }

  /** The first repository of the product only if it has this one no more. */
  async #find(product: string, repository: string | undefined, from?: string): Promise<Where> {
    try {
      return await this.#talks.where(product, repository, from)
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

  /** The branch that was chosen for a private copy of it. Nothing for the usual one. */
  from(product: string) {
    const from = this.#from
    return from?.product === product && from.repository === this.#repository ? from : undefined
  }

  /** Without a `branch` it is the usual one again. */
  startFrom(product: string, branch: { name: string; commit: string } | undefined) {
    const repository = this.#repository
    this.#from =
      branch && repository
        ? { product, repository, name: branch.name, commit: branch.commit }
        : undefined
    // Files that aren’t committed belong to the branch of the folder.
    if (branch) this.taken.clear()
    void this.look(product)
  }

  /** What would prepare the copy, where the message goes into one. */
  preparing(product: string) {
    return this.type(product) === 'copy' ? this.at(product)?.prepare : undefined
  }

  /** The person didn’t allow these, so this conversation goes on without them. */
  refusesPreparing(product: string) {
    const prepare = this.preparing(product)
    return prepare !== undefined && !prepare.allowed && prepare.content === this.#refused
  }

  refusePreparing(content: string | undefined) {
    this.#refused = content
  }

  /** Says what went wrong, if something did. */
  async allowPreparing(product: string): Promise<string | undefined> {
    const prepare = this.preparing(product)
    if (!prepare) return
    const { repository, content } = prepare
    const done = await this.#talks.allowPreparing(product, repository, content)
    // Also where it changed meanwhile, so that the new one is asked.
    await this.look(product)
    if (done.result !== 'done') return done.reason ?? 'Flab didn’t answer. Press it again.'
  }

  async withdrawPreparing(product: string) {
    const prepare = this.preparing(product)
    if (!prepare) return
    await this.#talks.withdrawPreparing(product, prepare.repository)
    await this.look(product)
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
    const from = this.from(product)
    return {
      type,
      repository,
      commit: from?.commit ?? commit,
      taken: from ? [] : [...this.taken],
      // Those that the person saw, and no others.
      included: included.map(({ path }) => path),
      seen,
      ...(this.refusesPreparing(product) && { unprepared: true }),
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
    this.#from = undefined
    this.#refused = undefined
    // Who makes tools with another engine goes on with it.
    this.#begins = !this.#usual
  }
}
