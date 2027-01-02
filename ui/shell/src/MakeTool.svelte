<script lang="ts">
/**
 * “Ask an agent” in Tools: the conversation, and beside it what it makes. In a narrow window they are
 * one behind the other, with the field below both if there is room for it. See
 * `docs/design/prototypes/live-tools.html` and `live-phone.html`.
 */
import type { Conversation, Product, Ref } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Edits, FlabApi, LocalTool, MadePanel } from './api.ts'
import type { Tool } from './board.svelte.ts'
import DraftStage from './DraftStage.svelte'
import type { Editor } from './editor.svelte.ts'
import { waitingTools } from './made-in-talk.ts'
import type { Boards } from './making-board.ts'
import type { Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import Talking from './Talking.svelte'
import { visibly } from './visibly.ts'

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
  /** A conversation that was opened here, maybe with the place in it to go to. */
  sought?: Ref | undefined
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
  sought,
  change,
  tools,
  hasPlace,
  places,
  boards,
  live,
  onTalk,
  onKept,
}: Props = $props()

let talk = $state.raw<Conversation>()
let talking = $state<Talking>()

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

$effect(() => {
  if (!id && change && current) untrack(() => talking?.about(change))
})

const examples = [
  'Show what my runs cost as a skyline',
  'What waits for me, the oldest first',
  'How long my runs took, day by day',
]
let pointing = $state(false)
let canPoint = $state(false)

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

let room = $state(0)
/** With less, there would be nothing to see of the tool, or of “Keep”. */
const least = 260
/** The keyboard of a phone takes room too, and the field doesn't go away under it. */
let writes = $state(false)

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
/** Then only what is made is seen, and the field is with the conversation. */
const isLow = $derived(looks && !writes && room > 0 && height > 0 && room - height < least)
/** An agent waits for an answer, which is on the other side. */
const asks = $derived((talk?.open?.length ?? 0) > 0)
const look = (on: boolean) => keepSeen({ ...seen, look: on })
/** It goes onto a card in the field, so the field has to be there. */
async function pointedAt(found: Parameters<Talking['pointedAt']>[0]) {
  if (isLow) look(false)
  await tick()
  talking?.pointedAt(found)
}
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

const title = $derived(
  visibly(
    talk?.tools?.find(({ name }) => name === shown)?.title ??
      current?.title ??
      (id ? (talk?.title ?? '') : 'New tool'),
  ),
)
</script>

<div
  class={['two', isNarrow && 'narrow', looks && 'looks']}
  style:--below={`${height}px`}
  bind:clientWidth={width}
>
  {#if hasSwitch}
    <fieldset class={['switch', id && 'beside']} aria-label="What to see">
      <button aria-pressed={!looks} onclick={() => look(false)}>
        Talk{#if asks && looks}{' '}<span class="new">asks you</span>{/if}
      </button>
      <button aria-pressed={looks} onclick={() => look(true)}>
        Look{#if fresh > 0 && !looks}{' '}<span class="new">{fresh} new</span>{/if}
      </button>
    </fieldset>
  {/if}
  <div class={['both', isLow && 'low']} bind:clientHeight={room}>
    <div
      class="talk"
      bind:this={left}
      onfocusin={({ target }) => (writes = target instanceof HTMLTextAreaElement)}
      onfocusout={() => (writes = false)}
    >
      <Talking
        bind:this={talking}
        {api}
        {edits}
        {services}
        {theme}
        {talkTool}
        slot={-1}
        {id}
        at={sought?.id === id ? sought?.at : undefined}
        draft={change ? `new change ${change}` : 'new tool'}
        asks={change ? 'What should change?' : 'What are you missing? Say what you want to see.'}
        tool={change}
        examples={change ? [] : examples}
        {hasPlace}
        {live}
        {title}
        bind:talk
        bind:pointing
        {canPoint}
        {onTalk}
        onPoint={() => isNarrow && look(true)}
      />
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
          onPointed={pointedAt}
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

  /* Before it begins, it has no title of its own and no menu. */
  .talk > :global(section > header:not(:has(button))) {
    display: none;
  }

  .talk > :global(section) {
    overflow: hidden;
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

  /* The menu of the conversation is beside it, which takes no line from the messages. */
  .switch.beside {
    margin-right: 48px;
  }

  .narrow .talk > :global(section > header:has(button)) {
    position: absolute;
    top: -60px;
    right: 12px;
    min-height: 52px;
    padding: 0;
    border: 0;
    visibility: visible;
  }

  /* Buttons such as the one for the terminal are too wide to stand there. They have a line of their
     own over the messages then, and only the menu stays beside the switch. */
  .narrow .talk > :global(section > header:has(> :is(.your-changes, .your-editor, .your-terminal))) {
    position: static;
    justify-content: flex-end;
    min-height: 44px;
    padding: 0 12px;
  }

  .narrow
    .talk
    > :global(section > header:has(> :is(.your-changes, .your-editor, .your-terminal)) > .menu) {
    position: absolute;
    top: -60px;
    right: 12px;
    height: 52px;
    margin: 0;
  }

  /* The tool is over that line. */
  .narrow.looks .talk > :global(section > header > :not(.menu)) {
    visibility: hidden;
  }

  .narrow .talk > :global(section > header > h2) {
    position: absolute;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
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

  /* There isn't enough for both, so the field is under “Talk”. */
  .narrow.looks .low .stage {
    bottom: 8px;
  }

  .narrow.looks .low .talk {
    visibility: hidden;
  }

  /* The line is above the bar of the preview then. */
  .narrow.looks .talk :global(section.strip) {
    border-top-color: transparent;
  }

  .narrow.looks .talk :global(.framed) {
    visibility: hidden;
  }
</style>
