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
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import Commands from './Commands.svelte'
import { type ContextUse, contextOf } from './context.ts'
import EngineRow from './EngineRow.svelte'
import type { EngineShown } from './engines.ts'
import { plainly, saysHowMuch, shortly, sureness, unsaid, wordsOf } from './mode.ts'
import type { Mode, ShownMode } from './source.ts'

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
  /** What the engine offers, and the one that it said for this conversation. */
  modes: Mode[]
  mode: Mode | undefined
  /** Before that: the one of its settings, as far as Flab knows it. */
  shownMode: ShownMode | undefined
  /** That is how it began in this place, and not only in another one. */
  isHere: boolean
  /** The one that a person chose and the engine doesn’t use yet. */
  chosenMode: string | undefined
  /** A message waits, and another mode alone doesn’t send it. */
  isHeld: boolean
  /** A message goes as soon as the engine has started, also in a mode that a key only passed by. */
  isStarting: boolean
  /** A message is on its way to Flab, with the mode that the field said. */
  isSending: boolean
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
  shownMode,
  isHere,
  chosenMode,
  isHeld,
  isStarting,
  isSending,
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
/** The mode that counts, if somebody chose it or the engine said it. */
const counting = $derived(
  chosenMode
    ? ([...modes, mode].find((one) => one?.mode === chosenMode) ?? { mode: chosenMode })
    : conversation
      ? mode
      : undefined,
)
/** Only a conversation that is there leaves out the one that asks before changes. */
const how = $derived.by(() => {
  if (counting) return conversation && counting.asks === 'changes' ? '' : plainly(counting)
  return shownMode ? wordsOf(shownMode) : ''
})
/** Where there is little room, without the name that the engine gives such a mode. The list has it. */
const briefly = $derived(how.startsWith(unsaid) ? unsaid : how)
/** What else there is to know about it. */
const notes = $derived.by(() => {
  return [
    !conversation && !counting && shownMode && sureness(visibly(title), shownMode, isHere),
    counting &&
      !saysHowMuch(counting) &&
      `${visibly(title)} doesn’t say how much it asks in this mode.`,
    isStarting &&
      modes.length > 1 &&
      `You can choose a mode as soon as ${visibly(title)} has started. To choose before that, take the message back.`,
    isHeld && modes.length > 1 && 'Your message still waits. The button beside it sends it.',
  ].filter((one) => typeof one === 'string')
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
  await list?.goToChosen()
  // Only the models go to the chosen one. The rest begins at its top, if that shows what has the focus.
  if (!panel) return
  panel.scrollTop = 0
  if (document.activeElement === search) search?.scrollIntoView({ block: 'nearest' })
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
  onblur={() => withKeyboard() instanceof HTMLIFrameElement && close()}
/>

<!-- Right after the last words, also where they have more room than they need. -->
{#snippet arrow()}<span class="arrow" aria-hidden="true"></span>{/snippet}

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
    <span class="says"><span class="what">{#if loading}Loading…{:else}<span class="engine-name">{before}</span>{what.slice(before.length)}{/if}</span>
    {#if how && !loading}<span class="way"><Icon path="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z" size={14} /><span class="how"><span class="words">·</span> {briefly}<span class="its">{how.slice(briefly.length)}</span></span>{@render arrow()}</span>{/if}</span>
    {#if !how || loading}{@render arrow()}{/if}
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
            disabled={isStarting || isSending}
            onchange={(event) => onMode(event.currentTarget.value)}
          >
            {#if !conversation || (!mode && !chosenMode)}
              <option value="">{ofSettings}{shownMode ? `: ${shortly(shownMode)}` : ''}</option>
            {/if}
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
      {:else if !conversation && shownMode}
        <p class="mode said"><span>Mode</span> <span>{ofSettings}: {shortly(shownMode)}</span></p>
      {/if}
      {#each notes as note (note)}<p class="note small quiet">{note}</p>{/each}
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
  /* It never changes the height of its row, whatever it says and however narrow it gets, because the
     cards above the field would move. So it has two lines at most, which are no higher than “Send”. */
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

  /* The model and the mode are beside each other, or else the model is above the mode. If the mode
     needs both lines, the model is above what can be seen: the button still says it, and so does the
     list. */
  .says {
    display: flex;
    flex: 0 1 auto;
    flex-wrap: wrap;
    align-items: center;
    align-content: flex-end;
    justify-content: flex-end;
    column-gap: 10px;
    overflow: hidden;
    min-width: 0;
    max-height: calc(2 * round(1.25em, 1px));
  }

  .way {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    gap: 5px;
    min-width: 0;
    max-width: 100%;
  }

  .how {
    display: -webkit-box;
    overflow: hidden;
    min-width: 0;
    line-height: round(1.25em, 1px);
    text-align: start;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  /* The name of the model says more than its engine, and than what the engine calls a mode. A screen
     reader still gets both, and the list has them. */
  @container strip (width < 640px) {
    .engine-name,
    .its {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }

  /* Beside other panels they are always above each other, so they only take the room of the longer one. */
  @media (width >= 760px) {
    @container strip (width < 480px) {
      .says {
        flex-flow: column;
        align-items: flex-start;
        justify-content: flex-end;
      }

      .what,
      .way {
        flex: none;
      }
    }

    /* With “Stop” in the row, the words need the room more than what is around them, and at last
       more than the small picture, which is the same for each mode. */
    @container strip (width < 400px) {
      .choice {
        padding-inline: 6px 4px;
      }
    }

    @container strip (width < 312px) {
      .way > :global(svg) {
        display: none;
      }
    }
  }

  @media (pointer: coarse), (width < 760px) {
    .choice {
      min-height: 44px;
    }
  }

  /* On a phone it has a line of its own, above the buttons. It goes by the window and not by the
     panel, so nothing that opens or that is selected takes it there. */
  @media (width < 760px) {
    .chooser {
      flex-basis: 100%;
      order: -1;
    }

    .says {
      justify-content: flex-start;
    }

    .choice {
      margin-left: -8px;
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
   * It fades while there is more below, such as the mode in a low window. Over the content, because a
   * mask would take the shadow and the ring of the focus too.
   */
  @supports (animation-timeline: scroll()) {
    .panel::after {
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

  /* The words of a mode take a line of their own before they are cut. */
  .mode {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 2px 12px;
    padding: 6px 0 0 10px;
    border-top: 1px solid var(--flab-line);
  }

  .mode.said {
    padding-right: 10px;
    text-align: end;
  }

  .note {
    padding: 0 10px;
  }

  .mode select {
    flex: 0 1 auto;
    min-width: 0;
    min-height: 34px;
    max-width: 100%;
    border: 0;
    background: var(--flab-quiet);
    color: inherit;
    font: inherit;
  }

  .mode select:disabled {
    color: var(--flab-text-quiet);
    cursor: default;
    opacity: 1;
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
