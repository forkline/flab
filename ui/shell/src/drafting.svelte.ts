/**
 * What a conversation makes of a workspace: a draft that the agent and the person change step by
 * step. Nothing of it is yours before “Keep”. See decision 0099.
 */
import type { Conversation } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import {
  type DraftStep,
  type DraftWorkspace,
  type FileColumn,
  type FlabApi,
  type LocalTool,
  Refusal,
} from './api.ts'
import { forCore } from './arranged.ts'
import { Arranger } from './arranging.svelte.ts'
import type { Tool } from './board.svelte.ts'
import { panelsIn } from './layout.ts'

export interface DraftOf {
  api: FlabApi
  /** The id of the conversation. */
  id: string
  talk(): Conversation | undefined
  /** All that the person has now, under the names that they know. */
  tools(): readonly Tool[]
  /** Puts what this has into the place that shows it. */
  show(): void
}

export class Drafting {
  readonly #of: DraftOf
  draft = $state.raw<DraftWorkspace>()
  /** Why the last thing didn't work. */
  failed = $state<string>()
  busy = $state(false)
  /** What was built of the tools that only the conversation has. */
  #built = $state.raw<Record<string, LocalTool>>({})
  /** The revision of each tool that is on the screen, by the name of the tool. */
  #looked = $state.raw<Record<string, number>>({})
  /** The tools of the conversation when the draft was read. */
  #toolsRead = ''
  /** The revisions of the tools when they were kept, by the name of the tool. */
  #kept = $state.raw<Record<string, number>>({})
  readonly arranger: Arranger
  /** The conversation was there before its workspace, so the first of it is news too. */
  #beganHere = false
  /** Of a press that nobody knows the end of, so that the next one means the same. */
  #key: string | undefined
  readonly #panels = $derived(panelsIn(this.draft?.columns ?? []))
  /** Nothing is new since it was kept. */
  readonly isKept = $derived(this.draft?.kept?.is_now === true)
  /** The tools that “Keep” puts into yours, or changes there. */
  readonly tools = $derived.by(() => {
    const names = new Set(this.#panels.flatMap(({ shown }) => (shown ? [shown.tool] : [])))
    const all = this.#of.talk()?.tools ?? []
    return [...names].map((name) => {
      const tool = all.find((one) => one.name === name)
      const own = this.#of.tools().find((one) => one.name === `local/${name}`)
      const runs = Object.keys(this.#built[`local/${name}`]?.commands ?? {}).length > 0
      return {
        name,
        title: (tool?.new ? undefined : own?.title) ?? tool?.title ?? name,
        isNew: tool?.new === true,
        // A yes from before goes on, and one in the conversation doesn't.
        asks: runs && !isAllowed(own),
      }
    })
  })
  /** A tool isn't on the screen yet as “Keep” would take it. */
  readonly isBehind = $derived(
    this.#panels.some(({ tool, shown }) => shown && this.#looked[tool ?? ''] !== shown.revision),
  )
  /** Another one means that “Keep” does something else. */
  readonly version = $derived(
    JSON.stringify([
      this.draft?.turn,
      this.draft?.changed,
      this.isKept,
      this.#panels.map(({ shown }) => shown),
    ]),
  )
  /** Something isn't as it was. */
  readonly #isChanged = $derived(
    !this.isKept &&
      (this.#panels.some(({ draft }) => draft) || (this.draft?.taken_out.length ?? 0) > 0),
  )
  /**
   * The panels whose tool the person let start although it runs commands, each with its key then. The
   * core gives a panel another one when something else reaches it.
   */
  #opened = $state.raw<Record<string, string>>({})
  /** The panels that the last step changed. */
  touched = $state.raw<string[]>([])
  readonly canKeep = $derived(
    this.draft !== undefined &&
      !this.isKept &&
      !this.isBehind &&
      (this.#isChanged || this.draft.can_undo),
  )

  /** Has to be made while a component is. */
  constructor(of: DraftOf) {
    this.#of = of
    this.arranger = new Arranger(
      async (_, { seen, to }) => {
        if (to)
          await this.#change(seen, { do: 'arrange', to: { columns: to.columns, phone: to.phone } })
      },
      () => of.show(),
      (words) => {
        this.failed = words.replace('Another tab arranged', 'The agent changed')
      },
    )
    $effect(() => {
      const { turn } = this.#of.talk()?.workspace ?? {}
      const tools = this.#toolsNow()
      if (this.#of.talk() && turn === undefined) this.#beganHere = true
      if (turn === undefined) return
      if (turn === untrack(() => this.draft?.turn) && tools === this.#toolsRead) return
      untrack(() => void this.read())
    })
  }

  readonly #toolsNow = () =>
    JSON.stringify(
      this.#of.talk()?.tools?.map(({ name, revision, decided }) => [name, revision, decided]),
    ) ?? ''

  async read() {
    const { api, id } = this.#of
    const tools = this.#toolsNow()
    try {
      this.#take(await api.talks.draft(id))
      this.#toolsRead = tools
    } catch (error) {
      this.failed = wordsOf(error)
    }
  }

  /** An answer can be older than one that is there already. */
  #take(draft: DraftWorkspace) {
    const { turn = this.#beganHere ? -1 : draft.turn } = this.draft ?? {}
    const panels = panelsIn(draft.columns)
    const before = new Map(this.#panels.map(({ shown }) => [shown?.tool, shown?.revision ?? 0]))
    const isOlder = panels.some(
      ({ shown }) => shown && shown.revision < (before.get(shown.tool) ?? 0),
    )
    if (draft.turn < turn || (draft.turn === turn && isOlder)) return
    this.draft = draft
    const steps = draft.steps.filter((step) => step.turn > turn)
    // What the person connects differently is their own yes. What the agent does isn't, and neither
    // is what came from outside of the draft, which is a turn without a step.
    const isTheirs =
      steps.length > 0 &&
      steps.length === draft.turn - turn &&
      steps.every(({ did }) => theirs.has(did))
    const left = panels.filter(({ id, key }) => {
      const was = this.#opened[id]
      return was !== undefined && (isTheirs || was === key)
    })
    this.#opened = Object.fromEntries(left.map(({ id, key }) => [id, key]))
    if (draft.turn > turn)
      this.touched = steps.flatMap(({ changes }) => changes.map(({ panel }) => panel))
    this.#of.show()
  }

  async #change(turn: number, what: object) {
    this.#take(await this.#of.api.talks.changeDraft(this.#of.id, { turn, ...what }))
  }

  /** Does one thing at a time, and says why it didn't work. */
  async #doing(what: (key: string) => Promise<void>) {
    if (this.busy) return
    this.busy = true
    this.failed = undefined
    this.#key ??= crypto.randomUUID()
    try {
      await what(this.#key)
      this.#key = undefined
    } catch (error) {
      if (error instanceof Refusal && error.status < 500) this.#key = undefined
      this.failed = wordsOf(error)
      // What it was about may have moved.
      void this.read()
    }
    this.busy = false
  }

  /** The ids of the panels whose tool the person let start. */
  readonly opened = $derived(Object.keys(this.#opened))

  /** Lets the tool of the panel with this key start, as the person sees it. */
  open(key: string) {
    const panel = this.#panels.find((one) => one.key === key)
    if (panel) this.#opened = { ...this.#opened, [panel.id]: key }
  }

  /** Something was changed without arranging, such as that a panel was closed. */
  arrange({ columns, phone }: { columns: FileColumn[]; phone: string[] }) {
    return this.#doing(async () => {
      if (!this.draft) return
      const to = { columns: forCore(columns), phone }
      await this.#change(this.draft.turn, { do: 'arrange', to })
    })
  }

  /** Takes back the last step, whoever made it. */
  undo() {
    return this.#doing(async () => {
      if (this.draft?.can_undo) await this.#change(this.draft.turn, { do: 'undo' })
    })
  }

  /** Brings back what the last “Undo” took. */
  redo() {
    return this.#doing(async () => {
      if (this.draft?.can_redo) await this.#change(this.draft.turn, { do: 'redo' })
    })
  }

  /** How it was after this step. */
  backTo(turn: number) {
    return this.#doing(async () => {
      if (this.draft) await this.#change(this.draft.turn, { do: 'back', to: turn })
    })
  }

  /** All of it with one press: the tools, and where they are. `base` is missing for a new one. */
  keep(base: string | undefined, title: string | undefined) {
    return this.#doing(async (key) => {
      if (!this.draft) return
      const { turn, seen } = this.draft
      const { opened } = this
      const { api, id } = this.#of
      const panels = this.#panels
      const tools = Object.fromEntries(
        panels.flatMap(({ shown }) => (shown ? [[shown.tool, shown.revision]] : [])),
      )
      await api.talks.keepDraft(id, { turn, seen, base, title, opened, tools, key })
      const kept = panels.flatMap(({ tool, shown }) =>
        tool && shown ? [[tool, shown.revision] as const] : [],
      )
      this.#kept = { ...this.#kept, ...Object.fromEntries(kept) }
      await this.read()
    })
  }

  takeBack() {
    return this.#doing(async (key) => {
      if (!this.draft) return
      const { api, id } = this.#of
      this.#take(await api.talks.takeBackDraft(id, { turn: this.draft.turn, key }))
    })
  }

  /** The panel of this tool shows this revision, and has what the others can be connected with. */
  took(tool: LocalTool, revision: number) {
    this.#looked = { ...this.#looked, [tool.name]: revision }
    if (JSON.stringify(this.#built[tool.name]) === JSON.stringify(tool)) return
    this.#built = { ...this.#built, [tool.name]: tool }
    this.#of.show()
  }

  /** The tools for its panels: those that only the conversation has come before yours. */
  toolsFrom(tools: readonly Tool[]): Tool[] {
    const own = Object.values(this.#built).filter(({ name }) => this.revisionOf(name))
    const names = new Set(own.map(({ name }) => name))
    return [...own, ...tools.filter(({ name }) => !names.has(name))]
  }

  /**
   * The revision of this tool, if only the conversation has it. By the tool and not by its panel:
   * while a person arranges, the layout is the one of this page, which says nothing of it. One that
   * was kept here stays as it is until the page is left, so that nothing in it is lost by “Keep”.
   */
  revisionOf(tool: string | undefined): number | undefined {
    const panels = this.#panels.filter((one) => one.tool === tool)
    const shown = panels.find((one) => one.shown)?.shown?.revision
    if (shown !== undefined || panels.length === 0) return shown
    const kept = this.#kept[tool ?? '']
    // Going back to what was kept gives it a new number.
    const now = this.#of.talk()?.tools?.find(({ name }) => `local/${name}` === tool)
    return kept !== undefined && now?.decided === 'kept' ? now.revision : kept
  }

  /** In a new workspace all is new, so nothing says so. */
  markOf(panel: string | undefined): 'new' | 'changed' | undefined {
    if (!this.isKept && this.draft?.name) return this.#panels.find(({ id }) => id === panel)?.draft
  }

  settingsOf(panel: string | undefined) {
    return this.#panels.find(({ id }) => id === panel)?.draft_settings
  }
}

/** What only the person does, and that brings back nothing of the agent's. */
const theirs = new Set<DraftStep['did']>(['arrange', 'kept', 'taken_back'])

/** They said yes to its commands. */
function isAllowed(tool: Tool | undefined) {
  const allowed = (tool && 'allowed' in tool && tool.allowed) || []
  return (
    allowed.length > 0 && Object.keys(tool?.commands ?? {}).every((name) => allowed.includes(name))
  )
}

const wordsOf = (error: unknown) => (error instanceof Error ? error.message : String(error))
