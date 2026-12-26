/**
 * What somebody types into one factory, and how it gets to the draft that the core keeps. Typing
 * never waits: what is new is sent at once, or as soon as the change before it is there, each with
 * the revision before. So a reload or a closed panel loses at most what is on its way.
 */
import type { ActionResult, Factory, Ref } from '@forkline/flab-tool'
import { withBreaks } from './breaks.ts'

export interface Sending {
  draft(
    ref: Ref<'flab/factory'>,
    values: { revision: number; text?: string; base?: string },
  ): Promise<ActionResult>
  /** Reads the factory again. Never settles if another one is shown by now. */
  read(ref: Ref<'flab/factory'>): Promise<Factory>
  /** Something here is different, such as a problem or what the core has. */
  changed(sheet: Sheet): void
}

export class Sheet {
  readonly ref: Ref<'flab/factory'>
  readonly #flab: Sending
  revision: number
  /** Stands for the file that the text started from. */
  base: string | null
  /** The text of the file, and of the draft as the core has it. */
  file: string
  sent: string
  /** What is on the screen. */
  text: string
  hasDraft: boolean
  /** The draft was changed somewhere else while something else was typed here. */
  theirs: string | undefined
  /** Why the last change didn't get there. */
  problem: string | undefined
  #sending: Promise<void> | undefined

  constructor(factory: Factory, flab: Sending) {
    this.#flab = flab
    this.ref = factory.ref
    this.revision = factory.revision
    this.base = factory.draft ? factory.draft.base : factory.base
    this.file = factory.text ?? ''
    this.text = this.sent = factory.draft?.text ?? this.file
    this.hasDraft = factory.draft !== null
  }

  /** Takes in what the core says now. */
  saw(factory: Factory) {
    this.file = factory.text ?? ''
    // What is on its way counts first.
    if (this.#sending || factory.revision < this.revision) return
    const theirs = factory.draft?.text ?? this.file
    this.revision = factory.revision
    this.hasDraft = factory.draft !== null
    // Somebody else took their change back, so there is nothing to decide any more.
    const isBack = this.theirs !== undefined && theirs === this.sent
    if (isBack) this.theirs = undefined
    if (theirs !== this.sent) {
      if (this.text === this.sent) {
        this.text = this.sent = theirs
        this.base = factory.draft ? factory.draft.base : factory.base
      } else this.theirs = theirs
    } else if (factory.draft) this.base = factory.draft.base
    else if (this.text === this.sent) this.base = factory.base
    if (isBack) void this.flush()
  }

  /** Takes what the text field has now. */
  type(value: string) {
    this.text = withBreaks(value, this.file)
    this.problem = undefined
    void this.flush()
  }

  /** Whether the core has what is on the screen, and nobody else changed it. */
  get isKept() {
    return this.theirs === undefined && this.text === this.sent
  }

  /** Sends what isn't there yet, and settles once it is, or once it can't be. */
  flush(): Promise<void> {
    return this.#sending ?? this.#one(() => this.#send())
  }

  /** Only one change is on its way at a time. */
  #one(change: () => Promise<void>): Promise<void> {
    const sending = change()
      .catch((error: Error) => {
        this.problem = error.message
        this.#flab.changed(this)
      })
      .finally(() => {
        this.#sending = undefined
      })
    this.#sending = sending
    return sending
  }

  /** Puts back what was typed here before and didn't get to the core. */
  restore(text: string, sent: string) {
    if (text === this.sent) return
    if (sent !== this.sent) {
      // What you typed started from `sent`. Only if the draft goes back to that is it settled.
      this.theirs = this.sent
      this.sent = sent
    }
    this.text = text
    void this.flush()
  }

  /**
   * Throws the draft away, and gives back why not if it can't. What is typed while that is on its
   * way stays, and becomes a new draft.
   */
  async discard(base: () => string | null): Promise<ActionResult | 'theirs'> {
    await this.flush()
    if (this.theirs !== undefined) return 'theirs'
    const before = this.text
    let answer: ActionResult | undefined
    await this.#one(async () => {
      answer = await this.#flab.draft(this.ref, { revision: this.revision })
      if (answer.result !== 'done') return
      this.revision++
      this.hasDraft = false
      this.sent = this.file
      this.base = base()
      if (this.text === before) this.text = this.file
    })
    if (answer?.result === 'done' && this.text !== this.sent) void this.flush()
    return answer ?? { result: 'unknown', reason: this.problem ?? 'Flab didn’t answer.' }
  }

  async #send() {
    while (this.text !== this.sent && this.theirs === undefined) {
      const text = this.text
      // Typed back to what the file says, so there is nothing to keep.
      const isFile = text === this.file
      const values = {
        revision: this.revision,
        ...(!isFile && { text, ...(this.base !== null && { base: this.base }) }),
      }
      const answer = await this.#flab.draft(this.ref, values)
      if (answer.result === 'done') {
        this.revision++
        this.sent = text
        this.hasDraft = !isFile
      } else if (answer.result === 'outdated') {
        const now = await this.#flab.read(this.ref)
        this.revision = now.revision
        this.hasDraft = now.draft !== null
        const theirs = now.draft?.text ?? now.text ?? ''
        if (theirs === this.text) this.sent = theirs
        else if (theirs !== this.sent) this.theirs = theirs
      } else {
        this.problem = 'reason' in answer && answer.reason ? answer.reason : 'Flab didn’t answer.'
        break
      }
      this.#flab.changed(this)
    }
    this.#flab.changed(this)
  }

  /** Keeps what was typed here, or takes what is there now. */
  settle(keep: boolean) {
    const theirs = this.theirs
    if (theirs === undefined) return
    this.theirs = undefined
    this.sent = theirs
    if (!keep) this.text = theirs
    void this.flush()
  }
}
