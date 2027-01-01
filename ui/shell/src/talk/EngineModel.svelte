<script lang="ts">
/**
 * The engine and the model, chosen in the field, beside “Send”. Before the first message both can be
 * chosen. A conversation keeps its engine, and takes another model from its next message on. See
 * `docs/decisions/0057-the-field-is-flabs.md`.
 */
import { tick, untrack } from 'svelte'
import ModelList from '../form/ModelList.svelte'
import ModelsAsked from '../form/ModelsAsked.svelte'
import {
  type KnownModels,
  nameOfModel,
  ownWords,
  unchosenWords,
  usualWords,
} from '../form/models.svelte.ts'
import { visibly } from '../visibly.ts'
import Commands from './Commands.svelte'
import { type ContextUse, contextOf } from './context.ts'
import EngineRow from './EngineRow.svelte'
import type { EngineShown } from './engines.ts'
import type { Mode } from './source.ts'

interface Going {
  /** The one that its engine uses now. */
  model: string | undefined
  context: ContextUse | undefined
  /** What is known of the context can be from before the latest turn. */
  isOld: boolean
  commands: string[]
  descriptions: Record<string, string> | undefined
}

interface Props {
  /** For the ids of elements. */
  id: string
  engine: EngineShown
  /** Those to choose from, before the first message. */
  engines?: EngineShown[] | undefined
  /** What is known of the engine’s models. */
  known: KnownModels
  /** The one that a person or Settings chose, as the engine calls it. */
  chosen: string | undefined
  /** A conversation that is there. */
  conversation?: Going | undefined
  /** Flab hasn’t said yet which engine and model it is. */
  loading: boolean
  /** The message waits, because the engine doesn’t take this model. */
  refused: boolean
  /** It closes when this changes, such as when a question comes. */
  closeOn: string
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
  onEngine(name: string): void
  /** Empty for the usual one, or else the engine’s own. Only before the first message. */
  onModel(value: string): void
  /**
   * What the engine offers, and the one that it said for this conversation. Before that, nobody knows
   * which one it is: its settings can say another one for each folder.
   */
  modes: Mode[]
  mode: Mode | undefined
  /** The one that a person chose and the engine doesn’t use yet. */
  chosenMode: string | undefined
  onMode(mode: string): void
  /** It opens, so what is known of the models and the engines is read anew. */
  onOpen(): void
  /** Has the engine say its models anew. */
  onAsk?: (() => void) | undefined
}

const {
  id,
  engine,
  engines,
  known,
  chosen,
  conversation,
  loading,
  refused,
  closeOn,
  refuses,
  onEngine,
  onModel,
  modes,
  mode,
  chosenMode,
  onMode,
  onOpen,
  onAsk,
}: Props = $props()

const { title } = $derived(engine)
const usual = $derived(known.list?.usual ?? undefined)
const own = $derived(known.list?.own ?? undefined)
const current = $derived(conversation?.model)
const value = $derived(chosen ?? current ?? '')

/** The one that counts for the next message. Whose choice it is stands in the list. */
const counts = $derived(chosen ?? (conversation ? (current ?? own) : (usual ?? own)))
/** `default` is no model, and says nothing beside the engine. */
const what = $derived(
  visibly(
    counts && counts !== 'default' ? `${title} · ${nameOfModel(known, counts)}` : title,
  ),
)
const ofSettings = 'As in its settings'
/** The mode too, unless it is the one that asks before changes, or nobody knows how much it asks. */
const how = $derived.by(() => {
  if (!modes.some(({ asks }) => asks)) return ''
  if (!chosenMode && !mode) return ofSettings
  const counting = chosenMode
    ? (modes.find((one) => one.mode === chosenMode) ?? { mode: chosenMode })
    : mode
  if (!counting || counting.asks === 'changes') return ''
  return visibly(counting.name ?? counting.mode)
})
/** The mode that counts, if the engine doesn’t offer it now. It is shown, and can’t be chosen. */
const gone = $derived.by(() => {
  const counting = chosenMode ? { mode: chosenMode } : conversation ? mode : undefined
  return modes.some((one) => one.mode === counting?.mode) ? undefined : counting
})
/** Where there is little room, only the model. */
const before = $derived(what.startsWith(`${visibly(title)} · `) ? `${visibly(title)} · ` : '')

/**
 * The usual one, or else the engine’s own, comes first. A conversation that is there can only take a
 * model by its name, because nothing sets it back.
 */
const first = $derived.by(() => {
  if (!conversation) return { value: '', name: unchosenWords(title, known, usual) }
  if (usual) return { value: usual, name: usualWords(known, usual) }
  return own ? { value: own, name: ownWords(title, known) } : undefined
})
const marks = $derived.by((): Record<string, string> | undefined => {
  if (!conversation || !current) return
  if (value === current) return { [current]: 'in use' }
  return { [value]: 'from the next message', [current]: 'in use now' }
})

let button: HTMLButtonElement
let panel = $state<HTMLElement>()
let search = $state<HTMLInputElement>()
let list = $state<ModelList>()
let active = $state<string>()
let open = $state(false)
let typed = $state('')

/** Above the field or below it, where there is more room. It never covers the field. */
function place() {
  if (!panel || !open) return
  const around = (button.closest('[data-field]') ?? button).getBoundingClientRect()
  const above = around.top - 12
  const below = innerHeight - around.bottom - 12
  const isBelow = above < Math.min(320, below)
  const wide = Math.min(360, innerWidth - 16)
  const { right } = button.getBoundingClientRect()
  panel.style.width = `${wide}px`
  panel.style.left = `${Math.max(8, Math.min(right - wide, innerWidth - wide - 8))}px`
  panel.style.maxHeight = `${Math.max(0, Math.min(480, isBelow ? below : above))}px`
  panel.style.top = isBelow ? `${around.bottom + 4}px` : 'auto'
  panel.style.bottom = isBelow ? 'auto' : `${innerHeight - around.top + 4}px`
}

/** Also from a notice about the model. */
export async function show() {
  open = true
  typed = ''
  onOpen()
  await tick()
  panel?.showPopover()
  place()
  // A finger would get the keyboard of the screen over the list.
  if (matchMedia('(pointer: coarse)').matches) panel?.focus()
  else search?.focus()
  void list?.goToChosen()
}

function close(back = false) {
  if (!open) return
  open = false
  if (back) button.focus()
}

function choose(chosen: string) {
  close(true)
  // The same one again, after the engine didn’t take it, tries it again.
  if (chosen !== value || refused) onModel(chosen)
}

function onkeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    return close(true)
  }
  // The arrows of the engines and the modes are their own, and so is “Enter” on a button.
  if (event.target !== search && event.target !== panel) return
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    list?.step(event.key === 'ArrowDown' ? 1 : -1)
  } else if (event.key === 'Enter' && !event.isComposing) {
    event.preventDefault()
    if (!event.repeat && !refuses(event)) list?.chooseActive()
  }
}

$effect(() => {
  void closeOn
  untrack(() => close())
})
// What it holds changes with the engine and its answer, and so does the room that it needs.
$effect(() => {
  void engine.name
  void known.list
  if (open) untrack(() => void tick().then(place))
})
// The field moves when what is around it does.
$effect(() => {
  const around = open && button.closest('[data-field]')
  if (!around) return
  const moved = new ResizeObserver(place)
  moved.observe(around)
  return () => moved.disconnect()
})
</script>

<svelte:window
  onresize={place}
  onscrollcapture={(event) => !panel?.contains(event.target as Node) && place()}
  onpointerdowncapture={(event) => {
    const at = event.target as Node
    if (!button.contains(at) && !panel?.contains(at)) close()
  }}
  onblur={() => document.activeElement instanceof HTMLIFrameElement && close()}
/>

<div
  class="chooser"
  onfocusout={({ currentTarget, relatedTarget }) => {
    if (relatedTarget && !currentTarget.contains(relatedTarget as Node)) close()
  }}
>
  <button
    bind:this={button}
    type="button"
    class={['choice small', refused && 'refused']}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls={open ? id : undefined}
    aria-disabled={loading}
    title={loading ? undefined : [what, how].filter(Boolean).join(' · ')}
    onclick={(event) => {
      if (open) return close(true)
      if (!loading && !refuses(event)) void show()
    }}
  >
    <span class="words">Engine and model: </span>
    <span class="what">{#if loading}Loading…{:else}<span class="engine-name">{before}</span>{what.slice(before.length)}{/if}</span>
    {#if how && !loading}<span class="how"><span aria-hidden="true">·</span> {how}</span>{/if}
    <span class="arrow" aria-hidden="true"></span>
  </button>
  {#if open}
    <div
      bind:this={panel}
      {id}
      class="panel"
      popover="manual"
      role="dialog"
      aria-label="Engine and model"
      aria-describedby={conversation ? `${id}-context` : undefined}
      tabindex="-1"
      {onkeydown}
    >
      {#if engines && engines.length > 1}
        <fieldset>
          <legend class="words">Engine</legend>
          {#each engines as one, index (one.name)}
            {const isChosen = $derived(one.name === engine.name)}
            <EngineRow id="{id}-engine-{index}" engine={one} {isChosen}>
              <label class={['engine', isChosen && 'on']}>
                <input
                  type="radio"
                  name="{id}-engine"
                  value={one.name}
                  checked={isChosen}
                  disabled={one.missing !== undefined && !isChosen}
                  aria-describedby={one.missing !== undefined || one.signIn !== undefined
                    ? `${id}-engine-${index}-why`
                    : undefined}
                  onchange={() => {
                    typed = ''
                    onEngine(one.name)
                  }}
                >
                <span>{visibly(one.title)}</span>
              </label>
            </EngineRow>
          {/each}
        </fieldset>
      {:else}
        <EngineRow id="{id}-engine" {engine}>
          <p class="heading small quiet">{visibly(title)}{conversation && mode?.paid ? ' · paid by use' : ''}</p>
        </EngineRow>
      {/if}
      {#if conversation}
        {const { main, more } = $derived(
          contextOf(conversation.context, title, conversation.isOld),
        )}
        <div id="{id}-context" class="context small">
          <p>{main}</p>
          <p class="quiet">{more}</p>
        </div>
      {/if}
      <input
        bind:this={search}
        class="search"
        role="combobox"
        aria-label="Model"
        aria-expanded="true"
        aria-controls="{id}-model-list"
        aria-activedescendant={active}
        aria-autocomplete="list"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        placeholder="Find a model"
        value={typed}
        oninput={async (event) => {
          event.stopPropagation()
          typed = event.currentTarget.value
          await tick()
          void list?.goTo(0)
        }}
      >
      <ModelList
        bind:this={list}
        bind:active
        id="{id}-model"
        label="Model"
        engine={title}
        {known}
        {value}
        {first}
        {marks}
        sought={typed.trim()}
        onChoose={choose}
      />
      {#if modes.length > 1}
        <label class="mode">
          <span>Mode</span>
          <select
            value={chosenMode ?? (conversation && mode?.mode) ?? ''}
            onchange={(event) => onMode(event.currentTarget.value)}
          >
            {#if !conversation || (!mode && !chosenMode)}<option value="">{ofSettings}</option>{/if}
            {#if gone}
              <option value={gone.mode} disabled>
                {visibly(gone.name ?? gone.mode)}, not offered now
              </option>
            {/if}
            {#each modes as one (one.mode)}
              <option value={one.mode}>
                {visibly(one.name ?? one.mode)}{one.mode === chosenMode && conversation
                  ? ', from the next message'
                  : ''}
              </option>
            {/each}
          </select>
        </label>
      {/if}
      {#if onAsk}<ModelsAsked engine={title} {known} {onAsk} />{/if}
      {#if conversation && conversation.commands.length > 0}
        <Commands
          id="{id}-commands"
          engine={title}
          names={conversation.commands}
          descriptions={conversation.descriptions}
        />
      {/if}
    </div>
  {/if}
</div>

<style>
  /* Beside the buttons if all of its words fit there, and else on a line of its own. Only a name
     that is longer than that line is cut. */
  .chooser {
    display: flex;
    flex: 1 1 auto;
    justify-content: flex-end;
    min-width: 0;
  }

  .choice {
    /* What is hidden from the eye in it is placed within it, so it can’t widen the page. */
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    max-width: 100%;
    min-height: 32px;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
  }

  .choice:hover,
  .choice[aria-expanded='true'] {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  /* Before a dot that would stand alone. A screen reader still gets it. */
  @container strip (width < 460px) {
    .engine-name {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }

  @media (pointer: coarse), (width < 760px) {
    .choice {
      min-height: 44px;
    }
  }

  .choice.refused {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .what {
    overflow: hidden;
    flex: 0 1000 auto;
    min-width: 0;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* A long name of a model gives way before it does. */
  .how {
    overflow: hidden;
    flex: 0 1 auto;
    min-width: 0;
    margin-left: -4px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .arrow {
    flex: none;
    width: 6px;
    height: 6px;
    margin-top: -4px;
    border: solid currentColor;
    border-width: 0 1.8px 1.8px 0;
    rotate: 45deg;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .panel {
    position: fixed;
    inset: auto;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 8px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: calc(var(--flab-shape-item) + 2px);
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.2);
    font-size: 13.5px;
    color: var(--flab-text);
  }

  .panel:popover-open {
    display: flex;
  }

  .panel > :global(*) {
    flex: none;
  }

  /* The list gives way, and when even that isn't enough, all of it scrolls. */
  .panel > :global(.list) {
    flex: 0 1 auto;
    min-height: 96px;
  }

  .panel :global(.problem) {
    flex-basis: 100%;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  fieldset {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .engine {
    display: flex;
    flex: 1;
    align-items: center;
    align-self: stretch;
    gap: 8px;
    min-width: 0;
    padding: 0 12px;
    cursor: pointer;
  }

  .engine.on {
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  .engine:has(:disabled) {
    color: var(--flab-text-quiet);
    cursor: default;
  }

  .engine input {
    flex: none;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  .heading {
    flex: 1;
    min-width: 0;
    padding: 0 12px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .context {
    padding: 0 12px 4px;
    overflow-wrap: anywhere;
  }

  .context p {
    margin: 0;
  }

  .mode {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 6px 0 0 10px;
    border-top: 1px solid var(--flab-line);
  }

  .mode select {
    flex: 0 1 auto;
    min-width: 0;
    min-height: 34px;
    max-width: 75%;
    border: 0;
    background: var(--flab-quiet);
    color: inherit;
    font: inherit;
  }

  @media (pointer: coarse) {
    .mode select {
      min-height: 44px;
    }
  }

  .search {
    box-sizing: border-box;
    width: 100%;
    min-height: 44px;
    padding: 0 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    text-overflow: ellipsis;
  }

  @media (width < 760px) {
    /* Smaller, and a phone makes the whole page larger when somebody writes. */
    .search {
      font-size: 16px;
    }
  }
</style>
