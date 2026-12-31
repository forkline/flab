/**
 * A tool that the agent of a conversation made: its preview, and what the person does with it. The
 * page of the tool and the page that makes one use the same. See decision 0015.
 */
import type { Conversation } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { Edits, FlabApi, LocalTool, MadePanel, Preview } from './api.ts'
import { type Failure, wordsOfFailures } from './asked.ts'
import type { Editor } from './editor.svelte.ts'
import { toolIn } from './made-in-talk.ts'
import { newRights, rightsNow } from './rights.ts'
import type { Adds } from './shared.ts'
import { quoted, visibly } from './visibly.ts'

export interface MadeOf {
  api: FlabApi
  edits: Edits
  editor: Editor
  /** The id of the conversation, and the folder of the tool. */
  id: string
  name: string
  talk(): Conversation | undefined
  tools(): LocalTool[]
  adds(): Adds
  /** The one to look at, if that isn't the newest, such as after “Undo”. */
  revision?(): number | undefined
  /** Puts it into the workspace that the person came from, once it is kept. */
  into?(): { title: string; put(made: MadePanel): Promise<void> } | undefined
  onKept(words: string, isShown: boolean): void
}

export class Made {
  readonly #of: MadeOf
  #built = $state.raw<{ revision: number; made: Preview }>()
  /** The one to look at. An older one stays on the screen while there is none of the newest. */
  look = $state.raw<{ tool: LocalTool; revision: number }>()
  readonly #tool = $derived(this.look?.tool)
  /** Why there is no preview of the newest one. */
  problem = $state<string>()
  busy = $state(false)
  failed = $state<string>()
  conflict = $state.raw<{ base: string | null; diff: string }>()
  /** What fails in the preview, which only the person sees. */
  failures = $state.raw<Failure[]>([])
  /** The last commit of the tool. */
  #last = $state<string>()
  /** The revision that they asked the agent to repair, so that one press sends it once. */
  #reported = $state<number>()

  readonly shown = $derived.by(() => {
    const shown = toolIn(this.#of.talk(), this.#of.name)
    const revision = this.#of.revision?.()
    return shown && revision ? { ...shown, revision } : shown
  })
  readonly #revision = $derived(this.shown?.revision)
  readonly #saved = $derived.by(() =>
    this.#of.tools().find((one) => one.name === `local/${this.#of.name}`),
  )
  /** What the change may that the tool may not now. Missing for a new one. */
  readonly fresh = $derived.by(() => {
    const [tool, adds] = [this.#tool, this.#of.adds()]
    if (!tool || !this.shown || this.shown.new) return
    return newRights(tool, rightsNow(this.#saved, adds), adds)
  })
  readonly #isNewest = $derived.by(
    () => this.#built?.revision === this.#revision && Boolean(this.#built?.made.tool),
  )
  readonly isKept = $derived.by(() => this.shown?.decided === 'kept')
  readonly canKeep = $derived(this.#isNewest && !this.isKept)
  /** Only as long as nothing else changed the tool since. */
  readonly canTakeBack = $derived.by(
    () => this.isKept && this.#last !== undefined && this.#last === this.shown?.commit,
  )
  /** An older preview says nothing about the newest tool. */
  readonly isBroken = $derived(this.#isNewest && this.failures.length > 0)
  readonly canRepair = $derived(this.isBroken && this.#reported !== this.#built?.revision)

  /** Has to be made while a component is. */
  constructor(of: MadeOf) {
    this.#of = of
    $effect(() => {
      const revision = this.#revision
      if (revision === undefined) return
      let isOpen = true
      const { edits, id, name } = this.#of
      edits.previewOf(name, { conversation: { id, revision } }).then(
        (made) => {
          if (!isOpen) return
          this.problem = undefined
          this.#built = { revision, made }
          if (made.tool) this.look = { tool: made.tool, revision }
        },
        (error) => {
          if (isOpen) this.problem = String(error)
        },
      )
      return () => {
        isOpen = false
      }
    })
    $effect(() => {
      void [this.shown?.commit, this.#saved?.version]
      if (!this.shown?.commit) return
      let isOpen = true
      const { edits, name } = this.#of
      edits.changes(name).then(
        ({ changes }) => {
          if (isOpen) this.#last = changes[0]?.commit
        },
        // The history of the tool says why, and takes it back too.
        () => {},
      )
      return () => {
        isOpen = false
      }
    })
  }

  get tool() {
    return this.#tool
  }

  get mistakes() {
    return this.#built?.made.mistakes ?? []
  }

  get isBuilt() {
    return this.#built !== undefined
  }

  /** Does one thing at a time, and says why it didn't work. */
  async doing(what: () => Promise<string | undefined>) {
    if (this.busy) return
    this.busy = true
    this.failed = undefined
    this.failed = await what().catch((error) => String(error))
    this.busy = false
  }

  keep(base: string | null = null) {
    return this.doing(async () => {
      const { id, name, editor, into, onKept } = this.#of
      const [tool, shown] = [this.#tool, this.shown]
      if (!tool || !shown) return
      this.conflict = undefined
      const title = quoted(tool.title)
      const { inputs, selects, wide } = tool
      // By then the page may be gone, and what it was for with it.
      const place = into?.()
      const how = await editor.do({
        tool: name,
        edit: { do: 'take', conversation: { id, revision: shown.revision }, base },
        title: shown.new ? `Add ${title} to your tools?` : `Change ${title}?`,
        yes: 'Keep it',
      })
      if (how === 'no') return
      if (typeof how === 'object') {
        this.conflict = how
        return
      }
      const words = `${title} is in tools/${name}. You can take that back in its history.`
      try {
        await place?.put({ name, inputs, selects, wide, first: true })
      } catch (error) {
        return `${words} It couldn’t be put into ${quoted(place?.title ?? '')}: ${visibly(String(error))}`
      }
      onKept(words, place !== undefined)
    })
  }

  /** What keeping it would do to the files. */
  async plan() {
    if (!this.shown) return
    const { edits, id, name } = this.#of
    const { revision } = this.shown
    return edits.edit(name, { do: 'take', conversation: { id, revision }, base: null })
  }

  /** Undoes the commit of keeping it, with one of its own. */
  takeBack() {
    return this.doing(async () => {
      const { id, name, editor } = this.#of
      const [tool, shown] = [this.#tool, this.shown]
      if (!tool || !shown || !this.canTakeBack) return
      const title = quoted(tool.title)
      await editor.do({
        tool: name,
        edit: { do: 'take_back', conversation: { id, revision: shown.revision } },
        title: shown.new ? `Take ${title} out of your tools?` : `Take back the change to ${title}?`,
        yes: 'Take it back',
        about: 'What the agent made stays here, so you can keep it again.',
      })
      return undefined
    })
  }

  putAway(then?: () => void) {
    return this.doing(async () => {
      if (!this.shown) return
      const { api, id, name } = this.#of
      const answer = await api.talks.putAway(id, name, this.shown.revision)
      if (answer.result !== 'done') return answer.reason ?? 'Flab didn’t answer.'
      then?.()
    })
  }

  /** The person sends this, as from the field of the conversation. */
  async say(words: string) {
    const { api, id, name } = this.#of
    const answer = await api.talks.write(
      id,
      `About the tool ${name}: ${words}`,
      crypto.randomUUID(),
    )
    if (answer.result === 'done') return undefined
    return answer.reason ?? 'Flab didn’t answer, so nobody knows whether the agent got this.'
  }

  repair() {
    return this.doing(async () => {
      const of = this.#built?.revision
      if (of === undefined) return
      const words = [
        `revision ${of} fails in its preview. Please repair it and show it again with show_tool.`,
        'You can’t see the preview, so show it once and say what you changed. I’ll look.',
      ].join(' ')
      const why = await this.say(`${words}\n\n${wordsOfFailures(untrack(() => this.failures))}`)
      if (why) return why
      this.#reported = of
    })
  }
}
