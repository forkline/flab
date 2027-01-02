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
import { withKeyboard } from '../frames.ts'
import { handBack } from '../hands.ts'
import { visibly } from '../visibly.ts'
import { type ContextUse, contextOf } from './context.ts'
import Efforts from './Efforts.svelte'
import EngineRow from './EngineRow.svelte'
import { effortsOf, nameOfLevel, usualEffort } from './effort.ts'
import type { EngineShown } from './engines.ts'

interface Going {
  /** The one that its engine uses now. */
  model: string | undefined
  /** How much effort that one takes. */
  effort: string | undefined
  context: ContextUse | undefined
  /** What is known of the context can be from before the latest turn. */
  isOld: boolean
  /** It uses an API key, so the person pays for what is used. */
  paid: boolean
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
  /** How much effort a person chose for it. */
  effort: string | undefined
  /** Another engine has a model of this name too. */
  isElsewhere(model: string): boolean
  /** A conversation that is there. */
  conversation?: Going | undefined
  /** Flab hasn’t said yet which engine and model it is. */
  loading: boolean
  /** The message waits, because the engine doesn’t take this model or this effort. */
  refused: boolean
  /** It closes when this changes, such as when a question comes. */
  closeOn: string
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
  onEngine(name: string): void
  /** Empty for the usual one, or else the engine’s own. Only before the first message. */
  onModel(value: string): void
  onEffort(value: string): void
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
  effort,
  isElsewhere,
  conversation,
  loading,
  refused,
  closeOn,
  refuses,
  onEngine,
  onModel,
  onEffort,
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
/** How much effort that one can take, as far as the engine said it, and how much it takes. */
const efforts = $derived(effortsOf(known, counts))
const usualOne = $derived(usualEffort(known, counts))
const takes = $derived(
  effort ?? (conversation && counts === current ? conversation.effort : undefined) ?? usualOne,
)
/** How much effort stands beside the model, as far as it is known. */
const level = $derived(
  takes && efforts.length > 0 ? ` · ${nameOfLevel(known, counts, takes)}` : '',
)
/** `default` is no model, and says nothing beside the engine. */
const model = $derived(counts && counts !== 'default' ? nameOfModel(known, counts) : undefined)
const what = $derived(visibly(model ? `${title} · ${model}` : title) + level)
/** The model says more than its engine, unless another engine has one of that name too. */
const before = $derived(model ? `${visibly(title)} · ` : '')
const needsEngine = $derived(model !== undefined && isElsewhere(model))

/**
 * The usual one, or else the engine’s own, comes first. A conversation that is there can only take a
 * model by its name, because nothing sets it back.
 */
const first = $derived.by(() => {
  if (!conversation)
    return { value: '', name: unchosenWords(title, known, usual), stands: usual ?? known.list?.own ?? undefined }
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

/** The engines stand at the left of the models, where there is room, so that more models are in sight. */
let isBeside = $state(false)

/**
 * Above the field or below it, where there is more room, and never over the field. Only on a phone that
 * has little room on both sides, it stands at the lower edge and covers it, or one would see two models.
 */
function place() {
  if (!panel || !open) return
  const around = (button.closest('[data-field]') ?? button).getBoundingClientRect()
  const above = around.top - 12
  const below = innerHeight - around.bottom - 12
  const isBelow = above < Math.min(320, below)
  const most = Math.max(0, Math.min(520, isBelow ? below : above))
  const covers = innerWidth < 760 && most < 520
  isBeside = (engines?.length ?? 0) > 1 && innerWidth >= 760
  const wide = Math.min(isBeside ? 560 : 360, innerWidth - 16)
  const { left, right } = button.getBoundingClientRect()
  const begins = (left + right) / 2 > innerWidth / 2 ? right - wide : left
  panel.style.width = `${wide}px`
  panel.style.left = `${Math.max(8, Math.min(begins, innerWidth - wide - 8))}px`
  panel.style.maxHeight = `${covers ? Math.min(520, innerHeight - 64) : most}px`
  panel.style.top = isBelow && !covers ? `${around.bottom + 4}px` : 'auto'
  panel.style.bottom = covers ? '8px' : isBelow ? 'auto' : `${innerHeight - around.top + 4}px`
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
  await list?.goToChosen()
  // Only the models go to the chosen one. The rest begins at its top, if that shows what has the focus.
  if (!panel) return
  panel.scrollTop = 0
  if (document.activeElement === search) search?.scrollIntoView({ block: 'nearest' })
}

function close(back = false) {
  if (!open) return
  open = false
  if (back) handBack(button)
}

function choose(chosen: string) {
  close(true)
  // The same one again, after the engine didn’t take it, tries it again.
  if (chosen !== value || refused) onModel(chosen)
}

function chooseEffort(event: MouseEvent, level: string) {
  if (refuses(event)) return
  close(true)
  if (level !== (effort ?? takes) || refused) onEffort(level)
}

function onkeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    return close(true)
  }
  // The arrows of the engines are their own, and so is “Enter” on a button.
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
  onblur={() => withKeyboard() instanceof HTMLIFrameElement && close()}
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
    title={loading ? undefined : what}
    onclick={(event) => {
      if (open) return close(true)
      if (!loading && !refuses(event)) void show()
    }}
  >
    <span class="words">Engine and model: </span>
    <span class="what">{#if loading}Loading…{:else}<span class={['engine-name', !needsEngine && 'words']}>{before}</span>{what.slice(before.length)}{/if}</span>
    <span class="arrow" aria-hidden="true"></span>
  </button>
  {#if open}
    <div
      bind:this={panel}
      {id}
      class={['panel', isBeside && 'beside']}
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
          <p class="heading small quiet">{visibly(title)}{conversation?.paid ? ' · paid by use' : ''}</p>
        </EngineRow>
      {/if}
      <div class="models">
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
        isBrief
        onChoose={choose}
      />
      {#if efforts.length > 0}
        <Efforts {efforts} value={takes} usual={usualOne} onChoose={chooseEffort} />
      {/if}
      {#if onAsk}<ModelsAsked engine={title} {known} {onAsk} />{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .chooser {
    display: flex;
    flex: 0 1 auto;
    min-width: 0;
  }

  .choice {
    /* What is hidden from the eye in it is placed within it, so it can’t widen the page. */
    position: relative;
    display: flex;
    align-items: center;
    gap: 5px;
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

  /* Where there is little room, only the model. A screen reader still gets both, and the list has them. */
  @container strip (width < 720px) {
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
    flex: 0 1 auto;
    min-width: 0;
    max-width: 100%;
    line-height: round(1.25em, 1px);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .arrow {
    flex: none;
    width: 6px;
    height: 6px;
    margin: -4px 2px 0 3px;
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
    /* What has the focus isn't left where the list fades. */
    scroll-padding-bottom: 40px;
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

  /*
   * It fades while there is more below, such as the last models in a low window. Over the content, because a
   * mask would take the shadow and the ring of the focus too.
   */
  @supports (animation-timeline: scroll()) {
    .panel:not(.beside)::after {
      content: '';
      position: sticky;
      z-index: 1;
      bottom: -8px;
      flex: none;
      height: 40px;
      /* With the gap before it, so that it takes no room. */
      margin-top: -46px;
      background: linear-gradient(transparent, var(--flab-panel));
      opacity: 0;
      pointer-events: none;
      animation: more 1ms linear;
      animation-timeline: scroll(nearest);
      /* A browser can stop a part of a pixel before the end. */
      animation-range: calc(100% - 3px) calc(100% - 1px);
      animation-fill-mode: both;
    }
  }

  @keyframes more {
    from {
      opacity: 1;
    }

    to {
      opacity: 0;
    }
  }

  .panel > :global(*),
  .models > :global(*) {
    flex: none;
  }

  .models {
    display: contents;
  }

  /* The list gives way, and when even that isn't enough, all of it scrolls. */
  .models > :global(.list) {
    flex: 0 1 auto;
    min-height: 96px;
  }

  .beside {
    flex-direction: row;
  }

  .beside > fieldset {
    flex: 0 0 200px;
    align-content: start;
  }

  .beside > .models {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    min-height: 0;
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
    gap: 2px;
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

  /* An even size in an even line, so that it stands on whole pixels and a list that scrolls to it shows
     all of it. */
  .engine input {
    flex: none;
    width: 14px;
    height: 14px;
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

  .search {
    box-sizing: border-box;
    width: 100%;
    min-height: 36px;
    padding: 0 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    text-overflow: ellipsis;
  }

  .panel :global(.from button) {
    min-height: 32px;
  }

  @media (pointer: coarse), (width < 760px) {
    .panel :global(.from button) {
      min-height: 44px;
    }

    /* Two beside each other, so that the models are in sight and not only the engines. */
    fieldset {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    /* What is wrong with one, in its words. */
    fieldset > :global(.engine:has([aria-expanded='true'])) {
      grid-column: 1 / -1;
    }

    /* Smaller, and a phone makes the whole page larger when somebody writes. */
    .search {
      min-height: 44px;
      font-size: 16px;
    }
  }
</style>
