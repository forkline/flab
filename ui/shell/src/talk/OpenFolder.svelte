<script lang="ts">
/**
 * Opens the folder of a conversation in the person's editor. It decides what may start one: only a
 * press here that was meant for what it says. See `docs/decisions/0109-open-in-your-editor.md`.
 */
import { untrack } from 'svelte'
import { on } from 'svelte/events'
import { sentence } from '../api.ts'
import Words from '../form/Words.svelte'
import Icon from '../Icon.svelte'
import { visibly } from '../visibly.ts'
import { createGuard } from './guard.svelte.ts'
import Popped from './Popped.svelte'
import type { Steady } from './steady.svelte.ts'
import { type Folder, trustWords, type YourEditor } from './your-editor.svelte.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** The id of the conversation. */
  conversation: string
  /** An agent wrote all of one that Flab made, and a trusted home folder covers it. */
  folder: Folder
  yours: YourEditor
}

const { id, conversation, folder, yours }: Props = $props()

const picture = 'M14 5h5v5M19 5l-8 8M17 14v5H5V7h5'

let root = $state<HTMLElement>()
let button = $state<HTMLButtonElement>()
/** What stands below the button and can be put away. */
let note = $state<HTMLElement>()

const editor = $derived(yours.usual)
const name = $derived(visibly(editor?.name ?? ''))
const came = $derived(yours.came?.id === conversation ? yours.came : undefined)
const says = $derived(
  yours.going?.id === conversation ? 'opening' : came?.opened ? 'opened' : 'open',
)
const full = $derived({
  open: `Open in ${name}`,
  // The one that it was, also if another one is chosen by now.
  opening: `Opening ${visibly(yours.going?.name ?? editor?.name ?? '')}…`,
  opened: `Opened in ${came?.opened ? visibly(came.opened) : name}`,
})
const problem = $derived(came?.problem)
const trust = $derived(trustWords(folder))
const about = $derived(['Opens the folder of this conversation.', trust].filter(Boolean).join(' '))

const guard = createGuard(
  () => root,
  () => undefined,
)
const placeOf = (element: HTMLElement | undefined) => {
  const { left, top, right, bottom } = element?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
}
const opens = guard.steady(() => placeOf(button))
/** What puts the note away. It lies over the tool, so a press there can have been meant for that. */
const hides = guard.steady(() => placeOf(note))
/** What a press would do. */
const meaning = $derived(JSON.stringify([conversation, editor?.id, folder, says]))
$effect(() => {
  void meaning
  untrack(() => opens.touch())
})
$effect(() => {
  void [note, conversation, problem]
  untrack(() => hides.touch())
})

let isNarrow = $state(false)
/** In a narrow bar the title needs the room. A screen reader still says all of it. */
const words = $derived(isNarrow ? { open: name, opening: 'Opening…', opened: 'Opened' } : full)
$effect(() => {
  const bar = root?.parentElement
  if (!bar) return
  const look = () => {
    isNarrow = bar.clientWidth < 520
    opens.look()
    hides.look()
  }
  const sizes = new ResizeObserver(look)
  sizes.observe(bar)
  if (button) sizes.observe(button)
  if (note) sizes.observe(note)
  const off = on(window, 'resize', look)
  return () => {
    sizes.disconnect()
    off()
  }
})

/** What a key was for that came while the keyboard was still thought to be in the tool. */
let asked = $state<'open' | 'hide'>()
$effect(() => {
  void meaning
  asked = undefined
})

/** Whether this press was meant for what it is on. */
function isMeant(event: MouseEvent, steady: Steady, what: 'open' | 'hide') {
  // Never by a script. And the first click of a double click was for what was here before, such as
  // for a dialog that it closed.
  if (!event.isTrusted || event.detail > 1) return false
  const isKey = event.detail === 0
  if (isKey && guard.fromTool) {
    // It may have been meant for what the tool draws. The next one is for this button.
    guard.here()
    asked = what
    return false
  }
  return steady.allows(event)
}

/** Who holds a key pressed it once. */
function once(event: KeyboardEvent) {
  if (event.repeat && event.key !== 'Tab') event.preventDefault()
}

function press(event: MouseEvent) {
  if (says !== 'open' || yours.going !== undefined || !isMeant(event, opens, 'open')) return
  asked = undefined
  void yours.open(conversation)
}

function hide(event: MouseEvent, what: () => void) {
  if (!isMeant(event, hides, 'hide')) return
  asked = undefined
  if (event.detail === 0) {
    // What has the keyboard goes away. A second key was still meant for that, so the button waits.
    opens.touch()
    button?.focus({ preventScroll: true })
  }
  what()
}
</script>

<svelte:window onblur={guard.onblur} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="your-editor"
  bind:this={root}
  onpointerdowncapture={guard.pointed}
  onkeydowncapture={guard.keyboard.touch}
  onfocusin={guard.cameIn}
  onfocusout={({ currentTarget, relatedTarget }) => {
    if (!currentTarget.contains(relatedTarget as Node | null)) asked = undefined
  }}
  {@attach guard.listen}
>
  {#if editor}
    <button
      bind:this={button}
      type="button"
      class={['opens', isNarrow && 'narrow']}
      aria-label={full[says]}
      aria-describedby="{id}-about"
      aria-disabled={says !== 'open' || yours.going !== undefined || !opens.ready}
      title={about}
      onkeydown={once}
      onclick={press}
    >
      <Icon path={picture} size={16} />
      <!-- All of them take their room, so that nothing moves when it says something else. -->
      <span class="says">
        <span class={{ on: says === 'open' }}>{words.open}</span>
        <span class={{ on: says === 'opening' }}>{words.opening}</span>
        <span class={{ on: says === 'opened' }}>{words.opened}</span>
      </span>
    </button>
    <p id="{id}-about" class="unseen">{about}</p>
  {:else if yours.here?.problem && yours.here.editors.length > 0}
    <Popped
      id="{id}-why"
      label="Why the folder can’t open in your editor"
      about="Why the folder can’t open in your editor"
      title="Can’t open in your editor"
      look="icon"
      width={300}
    >
      {#snippet words()}<Icon path={picture} />{/snippet}
      {#snippet children(close)}
        <p><Words text={sentence(yours.here?.problem ?? '')} /></p>
        <!-- One that was chosen can't open, and there are others. -->
        {#if yours.here?.usual === null}
          <a class="pop-row" href="#settings/look/editor" onclick={() => close()}>
            Choose another editor
          </a>
        {/if}
      {/snippet}
    </Popped>
  {/if}

  <!-- Always there, so that a screen reader says it when it appears. -->
  <p class="unseen" role="status">
    {#if asked === 'open'}
      Press again to open {name}
    {:else if asked === 'hide'}
      Press again to hide this
    {:else if says === 'opening'}
      {full.opening}
    {:else if came?.opened}
      {full.opened}
    {/if}
  </p>
  <!--
    Over the tool and not above it: one that gets lower would know of it in every browser. In Chromium
    a tool can still ask whether something covers it.
  -->
  <div class="below" role="status">
    {#if problem}
      <div bind:this={note} class="said attention">
        <p><Words text={sentence(problem)} /></p>
        <div class="ways">
          {@render again()}
          {@render way('Hide', () => yours.hideProblem())}
        </div>
      </div>
    {/if}
  </div>
  {#if asked === 'open'}
    <div class="below" aria-hidden="true">
      <div class="said"><p>Press again to open {name}.</p></div>
    </div>
  {:else if editor && trust && !yours.knowsTrust && !problem}
    <div class="below">
      <div bind:this={note} class="said">
        <p>{trust}</p>
        <div class="ways">
          {@render again()}
          {@render way('Don’t show again', () => yours.hideTrust(true))}
          {@render way('Hide', () => yours.hideTrust(false))}
        </div>
      </div>
    </div>
  {/if}
</div>

{#snippet again()}
  {#if asked === 'hide'}<span aria-hidden="true">Press again</span>{/if}
{/snippet}

{#snippet way(label: string, what: () => void)}
  <button
    type="button"
    aria-disabled={!hides.ready}
    onkeydown={once}
    onclick={(event) => hide(event, what)}
  >
    {label}
  </button>
{/snippet}

<style>
  .your-editor {
    display: flex;
    flex: none;
    order: 2;
    margin-left: auto;
  }

  /* As thin as the one in the button: the strokes of `Popped` are for three dots. */
  .your-editor :global(.icon > svg) {
    stroke-width: 1.8;
  }

  button {
    background: none;
    color: var(--flab-text-quiet);
  }

  .opens {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: 32px;
    padding: 0 8px;
    font-size: 13px;
    font-weight: 500;
  }

  .opens[aria-disabled='true'] {
    opacity: 0.6;
  }

  /* What it says of a press just made is there to be read. */
  .opens:has(.on:not(:first-child)) {
    opacity: 1;
  }

  .says {
    display: grid;
    justify-items: start;
    min-width: 0;
  }

  .says > span {
    grid-area: 1 / 1;
    visibility: hidden;
    overflow: hidden;
    max-width: 100%;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .says > .on {
    visibility: visible;
  }

  .narrow .says {
    max-width: 92px;
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .below {
    position: absolute;
    z-index: 2;
    top: calc(100% + 6px);
    right: 8px;
    width: min(340px, calc(100% - 16px));
  }

  .said {
    display: grid;
    gap: 2px;
    padding: 10px 12px;
    border: 1px solid var(--flab-line);
    border-radius: calc(var(--flab-shape-item) + 2px);
    background: var(--flab-panel);
    box-shadow: 0 6px 24px rgb(0 0 0 / 0.16);
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }

  .said:has(button) {
    padding-bottom: 4px;
  }

  .ways {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: end;
    gap: 4px;
  }

  .ways > span {
    margin-right: auto;
    color: inherit;
    font-size: 13px;
  }

  .said button {
    min-height: 32px;
    padding: 0 8px;
    color: var(--flab-selected-text);
    font-size: 13px;
  }

  /* The fill lets through what is below it, which here is the tool. */
  .attention {
    background:
      linear-gradient(var(--flab-attention-fill), var(--flab-attention-fill)), var(--flab-panel);
    color: var(--flab-attention-text);
  }

  .attention button {
    color: inherit;
  }

  .said button[aria-disabled='true'] {
    opacity: 0.6;
  }

  a {
    color: var(--flab-selected-text);
    text-decoration: none;
  }

  @media (pointer: coarse), (width < 760px) {
    .opens,
    .said button {
      min-height: 44px;
    }
  }
</style>
