<script lang="ts">
/**
 * “Ask an agent” in Tools: the conversation, and beside it what it makes. In a narrow window they are
 * one behind the other, with the field below both. See `docs/design/prototypes/live-tools.html` and
 * `live-phone.html`.
 */
import type { Conversation, Product, Ref } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Edits, FlabApi, LocalTool, MadePanel } from './api.ts'
import { type Chosen, describe, partName } from './asked.ts'
import type { Tool } from './board.svelte.ts'
import DraftStage from './DraftStage.svelte'
import type { Editor } from './editor.svelte.ts'
import { waitingTools } from './made-in-talk.ts'
import type { Boards } from './making-board.ts'
import Slot, { type Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import type { Making } from './talk/making.ts'
import { Wish } from './talk/wish.svelte.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  edits: Edits
  editor: Editor
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  /** The tool of conversations. */
  talkTool: Tool
  /** The id of the conversation. Missing before the first message. */
  id: string | undefined
  /** The folder of the tool to change, before the first message. */
  change: string | undefined
  tools: LocalTool[]
  /** Whether there is a Flab repository, where a tool is kept. Nothing while nobody knows. */
  hasPlace: boolean | undefined
  places: { id: string; title: string; put(made: MadePanel): Promise<void> }[]
  boards: Boards
  live: boolean
  /** The conversation began, or there is none with this id. */
  onTalk(conversation: Ref | null): void
  onKept(words: string): void
}

const {
  api,
  edits,
  editor,
  services,
  theme,
  adds,
  product,
  talkTool,
  id,
  change,
  tools,
  hasPlace,
  places,
  boards,
  live,
  onTalk,
  onKept,
}: Props = $props()

const { talks, drafts } = untrack(() => services.talk)
/** No panel has it. */
const slot = -1

const wish = untrack(() => new Wish(talks, () => edits.maker()))
// It is about none of the products.
wish.chosen = ''
const engine = $derived(wish.about[wish.engine])
$effect(() => {
  if (engine?.kind === 'claude' && !engine.missing) untrack(() => wish.check(wish.engine))
})
$effect(() => {
  if (live && !wish.learned) untrack(() => wish.learn())
})

// The conversation

const ref = $derived<Ref | null>(
  id ? { connection: 'local', kind: 'flab/conversation', id } : null,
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
const talk = $derived(record?.value?.ref.id === id ? record?.value : undefined)

/** The one to change. */
const wanted = $derived(id ? talk?.makes?.tool : change)
const current = $derived(tools.find(({ name }) => name === `local/${wanted}`))

/** The one that the person chose, where there are several. */
let picked = $state<string>()
const shown = $derived.by(() => {
  const all = talk?.tools ?? []
  const [waiting] = waitingTools(talk)
  return (all.find(({ name }) => name === picked) ?? waiting ?? all.at(-1))?.name ?? ''
})

// What goes along

/** Never the name of a conversation. */
const draft = $derived(change ? `new change ${change}` : 'new tool')
const draftNow = $derived(id ?? draft)
let problem = $state<string>()

$effect(() => {
  if (id || !change || !current) return
  const about = { connection: 'local', kind: 'flab/tool', id: change }
  const to = draft
  untrack(() => {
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
  })
})

const examples = [
  'Show what my runs cost as a skyline',
  'What waits for me, the oldest first',
  'How long my runs took, day by day',
]
const written = $derived(drafts.of(draft)?.text ?? '')
/** What the person wrote themselves stays. */
const canFill = $derived(!written.trim() || examples.includes(written))
function fill(text: string) {
  if (!canFill) return
  drafts.write(draft, text)
  toField()
}

const field = () => document.getElementById(`talk-${slot}`)
function toField() {
  void tick().then(() => {
    const target = field()
    target?.focus()
    target?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
  })
}
// Nothing else is there to decide first.
$effect(() => {
  void [id === undefined && change]
  if (hasStarted.has(id)) hasStarted.delete(id)
  else untrack(toField)
})
/** Those that began here, whose field has the keyboard already. */
const hasStarted = new Set<string | undefined>()
function chosen(conversation: Ref | null) {
  // Another one, such as from the list of all of them, can be about anything.
  if (conversation && id) return services.talk.show(conversation)
  if (conversation) hasStarted.add(conversation.id)
  onTalk(conversation)
}

let pointing = $state(false)
let canPoint = $state(false)
function pointed(found: Chosen | undefined) {
  pointing = false
  if (found) {
    const title = partName(found)
    const [first = ''] = visibly(title).split('\n')
    drafts.attach(draftNow, [{ title: first.slice(0, 200), text: describe(found) }])
  }
  toField()
}

const making: Making = {
  get tool() {
    return change
  },
  get draft() {
    return draft
  },
  wish,
  get asks() {
    if (id) return 'Say what should change'
    return change ? 'What should change?' : 'What are you missing? Say what you want to see.'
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
      if (pointing && isNarrow) look(true)
    },
  },
}

// One behind the other

let width = $state(innerWidth)
/** Too little for both beside each other. */
const isNarrow = $derived(width < 760)
let height = $state(0)
let left = $state<HTMLElement>()
$effect(() => {
  // The part of the conversation tool with the field, which stays below both.
  const strip = left?.querySelector('section.strip')
  if (!strip || !isNarrow) return
  const looks = new ResizeObserver(() => {
    height = strip.getBoundingClientRect().height
  })
  looks.observe(strip)
  return () => looks.disconnect()
})

interface Seen {
  look: boolean
  /** How often each tool was shown when the person last looked. */
  tools: Record<string, number>
  /** The turn of the workspace then. */
  turn?: number
}
const placeOf = (one: string) => `make ${one}`
function read(one: string | undefined): Seen {
  try {
    const { look, tools, turn } = JSON.parse(sessionStorage.getItem(placeOf(one ?? '')) ?? '')
    return { look: look === true, tools: typeof tools === 'object' && tools ? tools : {}, turn: Number(turn) || 0 }
  } catch {
    return { look: false, tools: {} }
  }
}
let seen = $state.raw<Seen>(untrack(() => read(id)))
let seenOf = untrack(() => id)
$effect.pre(() => {
  if (seenOf === id) return
  seenOf = id
  seen = read(id)
})
function keepSeen(next: Seen) {
  seen = next
  if (!id) return
  try {
    sessionStorage.setItem(placeOf(id), JSON.stringify(next))
  } catch {
    // Then a reload begins with the conversation.
  }
}
const hasSwitch = $derived(isNarrow && (id !== undefined || current !== undefined))
const looks = $derived(hasSwitch && seen.look)
const look = (on: boolean) => keepSeen({ ...seen, look: on })
const turn = $derived(talk?.workspace?.turn ?? 0)
const fresh = $derived(
  Math.max(
    turn - (seen.turn ?? 0),
    (talk?.tools ?? []).reduce(
      (sum, { name, revision }) => sum + Math.max(0, revision - (seen.tools[name] ?? 0)),
      0,
    ),
  ),
)
$effect(() => {
  if (fresh > 0 && (looks || !isNarrow))
    untrack(() =>
      keepSeen({
        ...seen,
        turn,
        tools: Object.fromEntries(
          (talk?.tools ?? []).map(({ name, revision }) => [name, revision]),
        ),
      }),
    )
})

let load = $state(0)
const title = $derived(
  visibly(
    talk?.tools?.find(({ name }) => name === shown)?.title ??
      current?.title ??
      (id ? (talk?.title ?? '') : 'New tool'),
  ),
)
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
        <p>“{visibly(wish.engine)}” isn’t on this computer, or Flab can’t find it.</p>
        {#if setUp}<button onclick={setUp}>Open Setup</button>{/if}
      </div>
    {:else if engine?.kind === 'claude' && check?.signed_in === false}
      <div class="needs" role="status">
        <p>Claude Code isn’t signed in. Run <code>claude</code> in a terminal and sign in.</p>
        {#if setUp}<button onclick={setUp}>Open Setup</button>{/if}
      </div>
    {:else if !change}
      <ul class="examples" aria-label="Examples">
        {#each examples as text (text)}
          <li><button aria-disabled={!canFill} onclick={() => fill(text)}>{text}</button></li>
        {/each}
      </ul>
    {/if}
    {#if problem}<p class="needs" role="alert">{visibly(problem)}</p>{/if}
  </div>
{/snippet}

<div
  class={['two', isNarrow && 'narrow', looks && 'looks']}
  style:--below={`${height}px`}
  bind:clientWidth={width}
>
  {#if hasSwitch}
    <fieldset class="switch" aria-label="What to see">
      <button aria-pressed={!looks} onclick={() => look(false)}>Talk</button>
      <button aria-pressed={looks} onclick={() => look(true)}>
        Look{#if fresh > 0 && !looks}{' '}<span class="new">{fresh} new</span>{/if}
      </button>
    </fieldset>
  {/if}
  <div class="both">
    <div class="talk" bind:this={left}>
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
    </div>
    <div class="stage">
      {#key id}
        <DraftStage
          {api}
          {edits}
          {editor}
          {services}
          {theme}
          {adds}
          {product}
          {talk}
          {id}
          {boards}
          name={shown}
          {tools}
          {current}
          {places}
          {isNarrow}
          {pointing}
          bind:canPoint
          onPointed={pointed}
          onChoose={(name) => (picked = name)}
          {onKept}
        />
      {/key}
    </div>
  </div>
</div>

<style>
  .two {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .both {
    position: relative;
    display: grid;
    flex: 1;
    grid-template: minmax(0, 1fr) / minmax(360px, 452px) minmax(0, 1fr);
    gap: min(16px, var(--flab-space-gap));
    min-height: 0;
  }

  .stage {
    position: relative;
  }

  .talk,
  .stage {
    display: grid;
    grid-template: minmax(0, 1fr) / minmax(0, 1fr);
    min-width: 0;
    min-height: 0;
  }

  /* The title is that of what is beside it. */
  .talk > :global(section > header:not(:has(button))) {
    display: none;
  }

  .talk > :global(section) {
    overflow: hidden;
  }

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

  .switch {
    display: grid;
    flex: none;
    min-width: 0;
    border: 0;
    grid-template-columns: 1fr 1fr;
    margin: 0 0 8px;
    padding: 4px;
    border-radius: 14px;
    background: var(--flab-quiet);
  }

  .switch button {
    min-height: 44px;
    border-radius: 11px;
    background: none;
    color: var(--flab-text-quiet);
  }

  .switch button[aria-pressed='true'] {
    background: var(--flab-panel);
    color: var(--flab-text);
    box-shadow: 0 1px 4px rgb(0 0 0 / 20%);
  }

  .new {
    display: inline-block;
    margin-left: 7px;
    padding: 0 8px;
    border-radius: 999px;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
    font-size: 12px;
  }

  /* As wide as the window. The page has 12px beside it. */
  .narrow .both {
    grid-template-columns: minmax(0, 1fr);
    margin: 0 -12px;
  }

  /* It fills the window, as in the prototype, so it needs no frame around it. */
  .narrow .talk > :global(section) {
    border: 0;
    border-radius: 0;
    background: none;
    box-shadow: none;
  }


  /* Over the messages, and the field stays below it. Neither loses its place while the other one is
     seen, because both stay there. */
  .narrow .stage {
    position: absolute;
    inset: 0 12px var(--below);
    visibility: hidden;
  }

  .narrow.looks .stage {
    visibility: visible;
  }

  /* The line is above the bar of the preview then. */
  .narrow.looks .talk :global(section.strip) {
    border-top-color: transparent;
  }

  .narrow.looks .talk :global(iframe) {
    visibility: hidden;
  }
</style>
