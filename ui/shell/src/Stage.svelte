<script lang="ts">
/**
 * A tool that the agent of a conversation makes. Alone, it is large beside the conversation, with what
 * the person does with it below, as in `docs/design/prototypes/live-tools.html`. In a workspace it is
 * a panel among others, as in `live-making.html`, and becoming one loads nothing again. Its parts are
 * at their places from the start, and a newer one takes the place of the one before.
 */
import type { Conversation, Product } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import { tick, untrack } from 'svelte'
import type { Edited, Edits, FlabApi, LocalTool, MadePanel } from './api.ts'
import type { Chosen, Failure } from './asked.ts'
import Conflict from './Conflict.svelte'
import type { Editor } from './editor.svelte.ts'
import { goTo } from './go-to.ts'
import Icon from './Icon.svelte'
import KeepBar from './KeepBar.svelte'
import { Made } from './made.svelte.ts'
import { takesBack } from './made-yes.svelte.ts'
import OpenPreview from './OpenPreview.svelte'
import PlanFiles from './PlanFiles.svelte'
import Preview, { type Wired } from './Preview.svelte'
import RightsList from './RightsList.svelte'
import { rightsNow } from './rights.ts'
import type { Services } from './Slot.svelte'
import type { Adds } from './shared.ts'
import { Steady } from './talk/steady.svelte.ts'
import { works } from './talk/words.ts'
import { visibly } from './visibly.ts'

interface PanelOf {
  /** Its number in the workspace, for whoever brings the keyboard to it. */
  id: number
  mark: 'new' | 'changed' | undefined
  wired: Wired
  /** What else there is to choose for it. */
  onMenu(): void
}

interface Props {
  api: FlabApi
  edits: Edits
  editor: Editor
  services: Services
  theme: Theme
  adds: Adds
  product: Product | undefined
  talk: Conversation | undefined
  /** The folder of the tool that is shown. Empty while there is none. */
  name: string
  tools: LocalTool[]
  /** The person's own one to change, which is shown until there is another. */
  current: LocalTool | undefined
  /** Where it can go once it is kept. */
  places: { id: string; title: string; put(made: MadePanel): Promise<void> }[]
  pointing: boolean
  /** Whether there is something that can be pointed at. */
  canPoint: boolean
  onPointed(chosen: Chosen | undefined): void
  onChoose(name: string): void
  onKept(words: string): void
  /** Its place among other panels. Missing where it is alone. */
  panel?: PanelOf | undefined
  /** The one that the workspace has, if that isn't the newest. */
  revision?: number | undefined
  /** It was in a workspace, which “Undo” took back. */
  onRedo?: (() => void) | undefined
  /** There is something to look at, which says what it reads and gives. */
  onBuilt?: ((tool: LocalTool, revision: number) => void) | undefined
}

let {
  api,
  edits,
  editor,
  services,
  theme,
  adds,
  product,
  talk,
  name,
  tools,
  current,
  places,
  pointing,
  canPoint = $bindable(),
  onPointed,
  onChoose,
  onKept,
  panel,
  revision,
  onRedo,
  onBuilt,
}: Props = $props()

const made = untrack(() => {
  const id = talk?.ref.id
  if (!id || !name) return
  return new Made({
    api,
    edits,
    editor,
    id,
    name,
    talk: () => talk,
    tools: () => tools,
    adds: () => adds,
    revision: () => revision,
    onKept: (words) => onKept(words),
  })
})
const shown = $derived(made?.shown)
const tool = $derived(made?.tool)
const others = $derived(panel ? [] : (talk?.tools ?? []))
$effect(() => {
  const look = made?.look
  if (look) untrack(() => onBuilt?.(look.tool, look.revision))
})

type View = 'look' | 'files' | 'may'
const views = { look: 'Look', files: 'Files', may: 'It may' } as const
let view = $state<View>('look')
const canSee = $derived(shown !== undefined && tool !== undefined)

const title = $derived(visibly(shown?.title ?? current?.title ?? 'Preview'))
const tag = $derived.by(() => {
  if (panel) {
    const { mark } = panel
    return mark && { words: mark === 'new' ? 'New' : 'Changed', tone: 'marked' }
  }
  if (!shown) return current ? { words: 'Your tool now', tone: 'quiet' } : undefined
  // The bar below says that it isn’t kept.
  return made?.isKept ? { words: 'In your tools', tone: 'good' } : undefined
})

/** It ended its turn, and there is nothing. */
const hasNone = $derived(
  talk !== undefined && !shown && talk.state === 'ready' && (talk.turn ?? 0) > 0 && !works(talk),
)

// The files, read again for each version.
let plan = $state.raw<Edited>()
let unread = $state<string>()
$effect(() => {
  void [shown?.revision, made?.isKept]
  if (view !== 'files') return
  let isOpen = true
  untrack(() => made?.plan())?.then(
    (found) => {
      if (isOpen) [plan, unread] = [found, undefined]
    },
    (error) => {
      if (isOpen) unread = String(error)
    },
  )
  return () => {
    isOpen = false
  }
})

/** In a narrow window, “Files” and “It may” are behind one button. */
let opensMore = $state(false)
let more = $state<HTMLElement>()
function see(what: View) {
  view = what
  opensMore = false
  more?.querySelector('button')?.focus()
}

let runs = $state(false)
$effect.pre(() => {
  canPoint = view === 'look' && (shown ? runs : current !== undefined)
})

const wordsOf = (failure: Failure | undefined) =>
  !failure
    ? ''
    : failure.place
      ? `${failure.place.file}:${failure.place.line}: ${failure.message}`
      : failure.message

let choosesPlace = $state(false)
const putInto = (place: Props['places'][number]) =>
  made?.doing(async () => {
    if (!tool) return
    choosesPlace = false
    const { inputs, selects, wide } = tool
    await place.put({ name, inputs, selects, wide, first: true })
  })

/** What the bar has comes by itself, so no press that was meant for something else counts. */
let bar = $state<HTMLElement>()
const placeNow = () => {
  const { x, y, width } = bar?.getBoundingClientRect() ?? new DOMRect()
  return [x, y, width].map(Math.round).join(' ')
}
const steady = new Steady(placeNow, () => false)
$effect(() => {
  void [made?.canKeep, made?.isKept, made?.canRepair, shown?.revision, choosesPlace, onRedo !== undefined]
  steady.touch()
})
const press = (can: boolean | undefined, what: () => void) => (event: Event) => {
  if (steady.allows(event) && can && !made?.busy) what()
}

/** What keeps it or takes it back goes away with the press, so the keyboard goes to its name. */
let heading = $state<HTMLElement>()
let decides = $state<boolean>()
const decide = (what: () => Promise<void>) => () => {
  decides = made?.isKept
  void what()
}
$effect(() => {
  // The plan has the keyboard while it is open.
  if (decides === undefined || editor.open || made?.isKept === decides) return
  decides = undefined
  void tick().then(() => goTo(heading, bar))
})
const isOff = (can: boolean | undefined) => !can || made?.busy || !steady.ready
</script>

<svelte:window
  onpointerdown={({ target }) => {
    if (!(target instanceof Node && more?.contains(target))) opensMore = false
  }}
  onkeydown={({ key }) => {
    if (key === 'Escape' && opensMore) see(view)
  }}
/>

<section
  class={['stage', panel ? 'among' : 'alone']}
  {...panel && { id: `slot-${panel.id}`, 'aria-label': title, tabindex: -1 }}
>
  <header>
    {#if others.length > 1}
      <select aria-label="Tool" bind:this={heading} value={name} onchange={(event) => onChoose(event.currentTarget.value)}>
        {#each others as one (one.name)}
          <option value={one.name}>{visibly(one.title)}</option>
        {/each}
      </select>
    {:else}
      <h2 class="panel-title" tabindex="-1" bind:this={heading}>{title}</h2>
    {/if}
    {#if tag}<span class={['tag', tag.tone]}>{tag.words}</span>{/if}
    {#if canSee}
      <div class="more" bind:this={more}>
        {#if view === 'look'}
          <button
            class="dots"
            aria-label="Files, and what it may do"
            aria-expanded={opensMore}
            onclick={() => (opensMore = !opensMore)}
          >
            •••
          </button>
        {:else}
          <button onclick={() => see('look')}>Back</button>
        {/if}
        {#if opensMore}
          <ul class="places">
            <li><button onclick={() => see('files')}>{views.files}</button></li>
            <li><button onclick={() => see('may')}>{views.may}</button></li>
            {#if panel}
              <li>
                <button
                  onclick={() => {
                    opensMore = false
                    panel.onMenu()
                  }}
                >
                  More…
                </button>
              </li>
            {/if}
          </ul>
        {/if}
      </div>
    {/if}
    {#if !panel}<fieldset class="tabs" aria-label="What to see of it">
      {#each Object.entries(views) as [id, words] (id)}
        <button
          aria-pressed={view === id}
          aria-disabled={id !== 'look' && !canSee}
          onclick={() => {
            if (id === 'look' || canSee) view = id as View
          }}
        >
          {words}
        </button>
      {/each}
    </fieldset>{/if}
  </header>

  <div class="view">
    <div class="look" inert={view !== 'look'}>
      {#if shown && made}
        {#if tool || !made.problem}
          <OpenPreview
            {api}
            of={talk?.ref.id ?? ''}
            {tool}
            title={shown.title}
            isNew={shown.new}
            waits={made.isBuilt ? 'There is nothing to show yet.' : 'Flab is building it.'}
            said={made.isKept
              ? 'What you kept, with your real data.'
              : 'A preview with your real data. It isn’t in your tools yet.'}
            tag={made.isKept ? 'Preview' : 'Preview, not kept'}
            fills
            {steady}
            bind:shown={runs}
            pointing={pointing && view === 'look'}
            {onPointed}
            wired={panel?.wired}
            onFailures={(found) => (made.failures = found)}
            {services}
            {theme}
            {adds}
            {product}
          />
        {/if}
      {:else if current?.version}
        <Preview
          {api}
          tool={current}
          said="Your tool as it is now."
          label="The tool now"
          commands={api.commands}
          fills
          {services}
          {theme}
          {adds}
          {product}
          {pointing}
          {onPointed}
        />
      {:else}
        <div class="empty" role="status">
          {#if hasNone}
            <strong>There is no tool yet</strong>
            <span>Write what is missing, and the agent goes on.</span>
          {:else}
            <strong>It appears here while the agent works</strong>
          {/if}
        </div>
      {/if}
    </div>

    {#if view !== 'look' && made}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
      <section class="pane" aria-label={views[view]} tabindex="0">
        {#if view === 'may'}
          <RightsList
            rights={rightsNow(tool, adds)}
            fresh={made.fresh}
            onWithdraw={takesBack(api, tool)}
          />
        {:else if unread}
          <p role="alert">{visibly(unread)}</p>
        {:else if plan?.result === 'plan'}
          <PlanFiles plan={plan.plan} whole />
        {:else if plan?.result === 'changed'}
          <p>You changed the tool since the agent read it. When you keep this, Flab shows both.</p>
        {:else if plan}
          <p>Your tool has exactly these files.</p>
        {/if}
      </section>
    {/if}

    {#if made}
      <div class="over">
        {#if made.conflict}
          <div class="line tall">
            <Conflict
              changes={made.conflict.diff}
              what="You changed the tool since the agent read it"
              theirs="Leave my tool as it is"
              mine="Put the agent’s over it"
              onReload={() => (made.conflict = undefined)}
              onOverwrite={() => made.keep(made.conflict?.base)}
            />
          </div>
        {/if}
        {#if made.failed || made.problem}
          <div class="line" role="alert">
            {@render warns()}
            <p>{visibly(made.failed ?? made.problem ?? '')}</p>
          </div>
        {/if}
        {#if made.mistakes.length > 0}
          <div class="line" role="status">
            {@render warns()}
            <ul>
              {#each made.mistakes as { message, fix } (message)}
                <li>{visibly(message)} {visibly(fix)}</li>
              {/each}
            </ul>
          </div>
        {:else if made.isBroken}
          <div class="line" role="status">
            {@render warns()}
            <p>
              <strong>It fails.</strong>
              <span class="error">{visibly(wordsOf(made.failures[0]))}</span>
            </p>
            {#if made.canRepair}
              <button
                aria-disabled={isOff(true)}
                onclick={press(true, () => void made.repair())}
              >
                Ask the agent to fix it
              </button>
            {:else}
              <span class="quiet">The agent has the error now.</span>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if shown && made && !panel}
    <KeepBar bind:element={bar} onMoved={() => steady.look()}>
      {#if made.isKept}
        <p class="kept"><strong>Kept.</strong> <span class="quiet says">In tools/{name}.</span></p>
        {#if made.canTakeBack}
          <button aria-disabled={isOff(true)} onclick={press(true, decide(() => made.takeBack()))}>
            Take it back
          </button>
        {/if}
        {#if places.length > 0}
          <div class="into">
            <button
              class="main"
              aria-expanded={choosesPlace}
              aria-disabled={isOff(true)}
              onclick={press(true, () => (choosesPlace = !choosesPlace))}
            >
              <span class="says">Put it into a workspace…</span><span class="short">Into a workspace…</span>
            </button>
            {#if choosesPlace}
              <ul class="places">
                {#each places as place (place.id)}
                  <li><button onclick={() => putInto(place)}>{place.title}</button></li>
                {/each}
              </ul>
            {/if}
          </div>
        {/if}
      {:else}
        <p><strong>{shown.decided === 'put_away' ? 'Put away' : 'Not kept yet'}</strong></p>
        {#if onRedo}
          <button aria-disabled={isOff(true)} onclick={press(true, onRedo)}>Redo</button>
        {/if}
        {#if shown.decided !== 'put_away'}
          <button aria-disabled={isOff(true)} onclick={press(true, () => void made.putAway())}>
            Put it away
          </button>
        {/if}
        <button
          class={{ main: !made.isBroken }}
          aria-disabled={isOff(made.canKeep)}
          onclick={press(made.canKeep, decide(() => made.keep()))}
        >
          Keep
        </button>
      {/if}
    </KeepBar>
  {/if}
</section>

{#snippet warns()}
  <Icon path="M12 8v5M12 17v.01M12 3l10 18H2z" />
{/snippet}

<style>
  .stage {
    display: flex;
    flex-direction: column;
    container-type: inline-size;
    min-width: 0;
    min-height: 0;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    box-shadow: var(--flab-shape-shadow);
    overflow: hidden;
  }

  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-height: 46px;
    padding: 0 8px 0 var(--flab-space-panel);
    border-bottom: var(--flab-shape-title-line) solid var(--flab-line);
  }

  h2 {
    flex: 0 1 auto;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  select {
    min-width: 0;
    min-height: 34px;
    padding: 0 6px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: none;
    color: inherit;
    font: inherit;
    font-weight: 600;
  }

  .tag {
    flex: none;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    font-weight: 600;
  }

  .tag.marked {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .tag.good {
    background: var(--flab-good-fill);
    color: var(--flab-good-text);
  }

  .tabs {
    display: flex;
    flex: none;
    gap: 2px;
    min-width: 0;
    margin: 0 0 0 auto;
    padding: 3px;
    border: 0;
    border-radius: 999px;
    background: var(--flab-quiet);
  }

  .tabs button {
    min-height: 28px;
    padding: 0 12px;
    border-radius: 999px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  .tabs button[aria-pressed='true'] {
    background: var(--flab-panel);
    color: var(--flab-text);
    box-shadow: 0 1px 3px rgb(0 0 0 / 12%);
  }

  .view {
    position: relative;
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .look {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  /* The bar above says all that the one of a panel does, but that something runs. */
  .look :global(.slot > section) {
    border: 0;
    border-radius: 0;
    box-shadow: none;
  }

  /* The line over the tool says it, with what can be done about it. */
  .look :global(.slot .note[data-tool]) {
    display: none;
  }

  .look :global(.framed) {
    border-radius: 0;
  }

  .look :global(.slot > section > header > :is(h2, .tag)),
  .look :global(.slot > section > header:not(:has(button))) {
    display: none;
  }

  .empty {
    display: grid;
    place-content: center;
    flex: 1;
    gap: 6px;
    padding: 40px;
    color: var(--flab-text-quiet);
    text-align: center;
  }

  .empty strong {
    color: var(--flab-text);
    font-size: 17px;
    font-weight: 600;
  }

  .pane {
    position: absolute;
    inset: 0;
    display: grid;
    align-content: start;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    padding: 14px var(--flab-space-panel) var(--flab-space-panel);
    overflow: auto;
    overflow-wrap: anywhere;
    background: var(--flab-panel);
  }

  .over {
    position: absolute;
    right: 14px;
    bottom: 14px;
    left: 14px;
    display: grid;
    gap: 8px;
    max-height: calc(100% - 28px);
    pointer-events: none;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    max-height: 40cqh;
    padding: 9px 10px 9px 14px;
    overflow: auto;
    overflow-wrap: anywhere;
    border: 1px solid var(--flab-line);
    border-radius: min(14px, var(--flab-shape-panel));
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(17 24 39 / 14%);
    font-size: 13.5px;
    pointer-events: auto;
  }

  /* A tool can throw a very long text. */
  .error {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  .line > :is(p, ul) {
    flex: 1;
    min-width: 0;
  }

  .short,
  .more {
    display: none;
  }

  .line button {
    flex: none;
    min-height: 36px;
  }

  .into,
  .more {
    position: relative;
  }

  .places {
    position: absolute;
    z-index: 2;
    right: 0;
    bottom: calc(100% + 8px);
    display: grid;
    min-width: 100%;
    max-height: 30vh;
    padding: 6px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: 14px;
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(17 24 39 / 14%);
  }

  .places button {
    width: 100%;
    background: none;
    text-align: left;
  }

  .more .places {
    top: calc(100% + 4px);
    bottom: auto;
  }

  .among .more {
    display: block;
    margin-left: auto;
  }

  .among .more > button {
    background: none;
  }

  .among .more > .dots {
    min-height: 38px;
  }

  /* The bar is below the tool, and not in its frame. */
  .alone {
    gap: var(--flab-space-gap);
    border: 0;
    border-radius: 0;
    background: none;
    box-shadow: none;
    overflow: visible;
  }

  .alone > header,
  .alone > .view {
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel) var(--flab-shape-panel) 0 0;
    background: var(--flab-panel);
  }

  .alone > header {
    margin-bottom: calc(-1 * var(--flab-space-gap));
    border-bottom: var(--flab-shape-title-line) solid var(--flab-line);
  }

  .alone > .view {
    border-top: 0;
    border-radius: 0 0 var(--flab-shape-panel) var(--flab-shape-panel);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  .tabs [aria-disabled='true'] {
    background: none;
    cursor: default;
  }

  /* A finger needs more than a pointer. */
  @media (pointer: coarse) {
    .line button,
    .tabs button,
    .more > button {
      min-height: 44px;
    }
  }

  /* “Look” is the name of this side there, so what else there is to see is behind a button. */
  @container (width < 190px) {
    /* The title says more. */
    .tag.marked {
      display: none;
    }
  }

  @container (width < 520px) {
    .tabs {
      display: none;
    }

    .more {
      display: block;
      margin-left: auto;
    }

    .more > button {
      background: none;
    }

    .line button,
    .more button,
    .among .more > .dots {
      min-height: 44px;
    }

    .line {
      flex-wrap: wrap;
      justify-content: flex-end;
    }

    .line p {
      flex-basis: 70%;
    }

    .says {
      display: none;
    }

    .short {
      display: inline;
    }

    /* The one above says that it is kept. */
    .kept {
      display: none;
    }
  }
</style>
