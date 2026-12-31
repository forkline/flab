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
import { trustWords, type YourEditor } from './your-editor.svelte.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** The id of the conversation. */
  conversation: string
  /** It works in a private copy, where an agent wrote and which a trusted home folder covers. */
  isCopy: boolean
  yours: YourEditor
}

const { id, conversation, isCopy, yours }: Props = $props()

const picture = 'M14 5h5v5M19 5l-8 8M17 14v5H5V7h5'

let root = $state<HTMLElement>()
let button = $state<HTMLButtonElement>()

const editor = $derived(yours.usual)
const name = $derived(visibly(editor?.name ?? ''))
const came = $derived(yours.came?.id === conversation ? yours.came : undefined)
const says = $derived(
  yours.going === conversation ? 'opening' : came?.opened ? 'opened' : 'open',
)
const full = $derived({
  open: `Open in ${name}`,
  opening: `Opening ${name}…`,
  opened: `Opened in ${name}`,
})
const problem = $derived(came?.problem)
const tellsTrust = $derived(isCopy && !yours.knowsTrust && !problem)

const guard = createGuard(
  () => root,
  () => undefined,
)
const opens = guard.steady(() => {
  const { left, top, right, bottom } = button?.getBoundingClientRect() ?? new DOMRect()
  return [left, top, right, bottom].map(Math.round).join(' ')
})
/** What a press would do. */
const meaning = $derived(JSON.stringify([conversation, editor?.id, isCopy, says]))
$effect(() => {
  void meaning
  untrack(() => opens.touch())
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
  }
  const sizes = new ResizeObserver(look)
  sizes.observe(bar)
  if (button) sizes.observe(button)
  const off = on(window, 'resize', look)
  return () => {
    sizes.disconnect()
    off()
  }
})

/** For a key that came while the keyboard was still thought to be in the tool. */
let isAsked = $state(false)
$effect(() => {
  void meaning
  isAsked = false
})

function press(event: MouseEvent) {
  // Never by a script.
  if (!event.isTrusted) return
  const isKey = event.detail === 0
  if (isKey && guard.fromTool) {
    // It may have been meant for what the tool draws. The next one is for this button.
    guard.here()
    isAsked = true
    return
  }
  if (says !== 'open' || yours.going !== undefined || !opens.allows(event)) return
  isAsked = false
  void yours.open(conversation)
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
      title={isCopy ? `Opens the folder of this conversation. ${trustWords}` : 'Opens the folder of this conversation.'}
      onkeydown={(event) => {
        // Who holds a key pressed it once.
        if (event.repeat && event.key !== 'Tab') event.preventDefault()
      }}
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
    <p id="{id}-about" class="unseen">
      Opens the folder of this conversation.{isCopy ? ` ${trustWords}` : ''}
    </p>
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
    {#if isAsked}
      Press again to open {name}
    {:else if says === 'opening'}
      Opening {name}…
    {:else if came?.opened}
      Opened in {visibly(came.opened)}
    {/if}
  </p>
  <!-- Over the tool and not above it: a tool that gets lower would learn that there is an editor. -->
  <div class="below" role="status">
    {#if problem}
      <div class="said attention">
        <p><Words text={sentence(problem)} /></p>
        <button type="button" onclick={() => yours.hide()}>Hide</button>
      </div>
    {/if}
  </div>
  {#if isAsked}
    <div class="below" aria-hidden="true">
      <div class="said"><p>Press again to open {name}.</p></div>
    </div>
  {:else if editor && tellsTrust}
    <div class="below">
      <div class="said">
        <p>{trustWords}</p>
        <button type="button" onclick={() => yours.hide()}>Don’t show again</button>
      </div>
    </div>
  {/if}
</div>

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

  .said button {
    justify-self: end;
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
