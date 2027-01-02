<script lang="ts">
/**
 * The conversation that makes something, beside what it makes: with the engine and the model that make
 * tools, a few examples before the first message, and “Point” for a part of what is beside it.
 */
import type { Conversation, Ref } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Edits, FlabApi } from './api.ts'
import { type Chosen, describe, partName } from './asked.ts'
import type { Tool } from './board.svelte.ts'
import Slot, { type Services } from './Slot.svelte'
import type { Making } from './talk/making.ts'
import { Wish } from './talk/wish.svelte.ts'
import { quoted, visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  edits: Edits
  services: Services
  theme: Theme
  /** The tool of conversations. */
  talkTool: Tool
  /** Its number. No panel has a negative one. */
  slot: number
  /** The id of the conversation. Missing before the first message. */
  id: string | undefined
  /** The entry in it to go to. */
  at?: Ref['at']
  /** What the person wrote before that has this name, which no conversation has. */
  draft: string
  /** What the empty field says. */
  asks: string
  /** The folder of the tool to change. */
  tool?: string | undefined
  /** The name of the workspace that it is about from the beginning. */
  workspace?: string | undefined
  examples?: readonly string[]
  /** Whether there is a Flab repository, where a tool is kept. Nothing while nobody knows. */
  hasPlace: boolean | undefined
  live: boolean
  title: string
  talk?: Conversation | undefined
  pointing?: boolean
  canPoint: boolean
  /** The conversation began, or there is none with this id. */
  onTalk(conversation: Ref | null): void
  onPoint?(): void
}

let {
  api,
  edits,
  services,
  theme,
  talkTool,
  slot,
  id,
  at,
  draft,
  asks,
  tool,
  workspace,
  examples = [],
  hasPlace,
  live,
  title,
  talk = $bindable(),
  pointing = $bindable(false),
  canPoint,
  onTalk,
  onPoint,
}: Props = $props()

const { talks, drafts } = untrack(() => services.talk)

const wish = untrack(() => new Wish(talks, () => edits.maker()))
// It is about none of the products.
wish.chosen = ''
const engine = $derived(wish.about[wish.engine])
$effect(() => {
  if (engine && !engine.missing) untrack(() => wish.check(wish.engine))
})
$effect(() => {
  if (live && !wish.learned) untrack(() => wish.learn())
})

const ref = $derived<Ref | null>(
  id
    ? { connection: 'local', kind: 'flab/conversation', id, ...(at !== undefined && { at }) }
    : null,
)
let record = $state.raw<Watched<Conversation>>()
$effect(() => {
  const wanted = ref
  if (!wanted) {
    record = undefined
    return
  }
  const mine = untrack(() =>
    watched(api, (reader) => reader.read(wanted) as Promise<Conversation>),
  )
  record = mine
  return () => mine.close()
})
$effect.pre(() => {
  talk = record?.value?.ref.id === id ? record?.value : undefined
})

const draftNow = $derived(id ?? draft)
let problem = $state<string>()

/** Puts the tool to change on a card, once it is there. */
export function about(name: string) {
  const about = { connection: 'local', kind: 'flab/tool', id: name }
  const to = draft
  if (drafts.of(to)?.along?.some((card) => card.about?.id === about.id)) return
  void talks.along([about]).then(
    (found) => {
      if (found.result === 'done') drafts.attach(to, found.cards)
      else problem = 'Flab couldn’t put the tool on a card, so say which one you mean.'
    },
    (error) => {
      problem = String(error)
    },
  )
}

const written = $derived(drafts.of(draft)?.text ?? '')
/** What the person wrote themselves stays. */
const canFill = $derived(!written.trim() || examples.includes(written))
function fill(text: string) {
  if (!canFill) return
  drafts.write(draft, text)
  toField()
}

export function toField() {
  void tick().then(() => {
    const target = document.getElementById(`talk-${slot}`)
    target?.focus()
    target?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
  })
}
// Before the first message, nothing else is there to decide. In a conversation that shows a tool, who
// opens the page can want to go there as well.
$effect(() => {
  void draftNow
  if (hasStarted.has(id)) hasStarted.delete(id)
  else if (id) opened = id
  // On a phone its keyboard would cover the tool that somebody wants to change.
  else if (!untrack(() => tool) || !matchMedia('(pointer: coarse)').matches) untrack(toField)
})
/** The conversation that the person came to, until it is there. */
let opened = $state<string>()
$effect(() => {
  if (!opened || talk?.ref.id !== opened) return
  opened = undefined
  const isEmpty = !talk.tools?.length && !talk.workspace
  // Whoever went somewhere meanwhile stays there.
  if (isEmpty && document.activeElement === document.body) untrack(toField)
})
/** Those that began here, whose field has the keyboard already. */
const hasStarted = new Set<string | undefined>()
function chosen(conversation: Ref | null) {
  // Another one, such as from the list of all of them, can be about anything.
  if (conversation && id) return services.talk.show(conversation)
  if (conversation) hasStarted.add(conversation.id)
  onTalk(conversation)
}

/** A card with what the person pointed at. Without one, they changed their mind. */
export function pointed(card: { title: string; text: string } | undefined) {
  pointing = false
  if (card) {
    const [first = ''] = visibly(card.title).split('\n')
    drafts.attach(draftNow, [{ title: first.slice(0, 200), text: card.text }])
  }
  toField()
}
export const pointedAt = (found: Chosen | undefined) =>
  pointed(found && { title: partName(found), text: describe(found) })

const making: Making = {
  get tool() {
    return tool
  },
  get workspace() {
    return workspace
  },
  get draft() {
    return draft
  },
  wish,
  get asks() {
    return id ? 'Say what should change' : asks
  },
  point: {
    get on() {
      return pointing
    },
    get can() {
      return canPoint
    },
    press() {
      pointing = !pointing
      if (pointing) onPoint?.()
    },
  },
}

let load = $state(0)
const inputs = $derived([
  { name: talkTool.talks ?? 'conversation', ref, isPinned: true, canFollow: false, isQuiet: true },
])
const check = $derived(wish.checks[wish.engine])
const setUp = $derived(services.talk.openSetup)
</script>

{#snippet before()}
  <div class="before">
    {#if hasPlace === false}
      <div class="needs" role="status">
        <p>A tool is kept in your Flab repository, and there is none yet.</p>
        {#if setUp}<button onclick={setUp}>Open Setup</button>{/if}
      </div>
    {:else if wish.missing}
      <div class="needs" role="status">
        <p>{quoted(wish.engine)} isn’t on this computer, or Flab can’t find it.</p>
        {#if setUp}<button onclick={setUp}>Open Setup</button>{/if}
      </div>
    {:else if check?.signed_in === false}
      <div class="needs" role="status">
        <p>
          {visibly(check.name)} isn’t signed in. Run <code>{visibly(check.sign_in_with)}</code> in a
          terminal and sign in.
        </p>
        {#if setUp}<button onclick={setUp}>Open Setup</button>{/if}
      </div>
    {:else if examples.length > 0}
      <ul class="examples" aria-label="Examples">
        {#each examples as text (text)}
          <li><button aria-disabled={!canFill} onclick={() => fill(text)}>{text}</button></li>
        {/each}
      </ul>
    {/if}
    {#if problem}<p class="needs" role="alert">{visibly(problem)}</p>{/if}
  </div>
{/snippet}

{#key load}
  <Slot
    id={slot}
    tool={{ ...talkTool, title }}
    gone={false}
    {services}
    {theme}
    {inputs}
    selections={{}}
    onSelect={() => {}}
    onSelectByUser={() => {}}
    onTogglePin={() => {}}
    onTalk={chosen}
    onReload={() => load++}
    {making}
    {before}
  />
{/key}

<style>
  .before {
    display: flex;
    flex: 1;
    flex-direction: column;
    justify-content: flex-end;
    gap: 10px;
    min-height: 0;
    padding: 14px var(--flab-space-panel) 12px;
    overflow: auto;
  }

  .examples {
    display: grid;
    justify-items: start;
    gap: 8px;
  }

  .examples button {
    min-height: 36px;
    padding: 6px 14px;
    text-align: left;
  }

  @media (pointer: coarse), (width < 760px) {
    .examples button {
      min-height: 44px;
    }
  }

  .needs {
    display: grid;
    justify-items: start;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .needs button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  [aria-disabled='true'] {
    color: var(--flab-text-quiet);
    cursor: default;
  }
</style>
