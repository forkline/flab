<script lang="ts">
/**
 * What comes after the conversation in the middle of the queue, and the way there. The keys count
 * where the keyboard is in this panel and in no field.
 */
import { agoOf } from '@forkline/flab-tool/when'
import { tick, untrack } from 'svelte'
import { on } from 'svelte/events'
import { withKeyboard } from '../frames.ts'
import { type Queue, reasonWords, titleOf } from './queue.svelte.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  queue: Queue
  /** When a press on one of these buttons counts. */
  steady: Steady
  /** To the question or the field. */
  onEnter(): void
}

const { queue, steady, onEnter }: Props = $props()

let root = $state<HTMLElement>()
const panel = $derived(root?.closest<HTMLElement>('section[id^="slot-"]') ?? undefined)
const next = $derived(queue.next)
const isNone = $derived(queue.current === undefined)
/** The one that is there isn't in the queue, so there is nothing to skip. */
const skips = $derived(queue.reason ? 'Skip' : 'Next')
const atWork = $derived.by(() => {
  const { length } = queue.atWork.filter((one) => one !== queue.current)
  return length === 0 ? '' : length === 1 ? 'One is still at work.' : `${length} are still at work.`
})
const waited = $derived.by(() => {
  if (!next) return ''
  const ago = agoOf(next.since, Date.now())
  return / (min|h)$/.test(ago) ? `, for ${ago}` : ''
})

const sign = $derived(
  JSON.stringify([queue.arrivals, next?.one.ref.id, queue.done, queue.canSkip, queue.canGoBack, queue.isThrough]),
)
$effect(() => {
  void sign
  untrack(() => steady.touch())
})

// What the queue brought gets the keyboard, unless the person is at work somewhere else.
$effect(() => {
  if (!queue.welcomes()) return
  const isElsewhere =
    withKeyboard()?.matches('iframe, input, textarea, select') &&
    !panel?.contains(document.activeElement)
  if (isElsewhere) return
  void tick().then(() => {
    const heading = panel?.querySelector<HTMLElement>('h2')
    heading?.focus({ preventScroll: true })
    // So that nothing thinks that the person went there themselves.
    heading?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
  })
})

const acts: Record<string, () => void> = {
  j: () => queue.skip(),
  k: () => queue.back(),
  d: () => void queue.finish(),
}
const fields = 'input, textarea, select, [contenteditable], dialog, [role="menu"]'
const others = ['Tab', 'Escape', 'Shift', 'Control', 'Alt', 'Meta']

function onkeydown(event: KeyboardEvent) {
  const { key, target } = event
  if (others.includes(key) || !(target instanceof Element)) return
  // Typed for what was there before. All of it goes nowhere, until they stop.
  if (queue.isTooSoon(event)) {
    event.preventDefault()
    event.stopPropagation()
    return
  }
  if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey || event.repeat) return
  if (event.defaultPrevented || target.closest(fields)) return
  if (key === 'Enter' && target.matches('h2')) {
    event.preventDefault()
    return onEnter()
  }
  const act = acts[key]
  if (!act || !steady.allows(event)) return
  event.preventDefault()
  act()
}
$effect(() => (panel ? on(panel, 'keydown', onkeydown, { capture: true }) : undefined))

/** The second press of a double click doesn't take the keyboard from what came. */
function onmousedown(event: MouseEvent) {
  if (queue.isTooSoon(event)) event.preventDefault()
}

/** Whether it has an end of its own, as a title from a whole sentence. */
const isSaid = (words: string) => /[.?!…]$/.test(words)

const press = (does: () => void) => (event: MouseEvent) => {
  if (!queue.isTooSoon(event) && steady.allows(event)) does()
}
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the buttons in it take the presses) -->
<div class="onward" bind:this={root} {onmousedown}>
  <p role="status">
    {#if queue.problem}
      {queue.problem}
    {:else if queue.isThrough}
      You skipped all that are left.
    {:else if next}
      {isNone ? 'It waits for you' : 'Then'}: <b>{titleOf(next.one)}</b>{isSaid(titleOf(next.one)) ? '' : '.'}
      <span>{reasonWords[next.reason]}{waited}.</span>
    {:else}
      {isNone ? 'Nothing needs you.' : 'Then nothing.'} {atWork}
    {/if}
  </p>
  <span class="acts">
    {#snippet button(words: string, letter: string, does: () => void)}
      <button
        type="button"
        aria-disabled={!steady.ready}
        aria-keyshortcuts={letter || undefined}
        onclick={press(does)}
      >
        {words}{#if letter}<kbd aria-hidden="true">{letter}</kbd>{/if}
      </button>
    {/snippet}
    {#if queue.canGoBack}{@render button('Back', 'K', () => queue.back())}{/if}
    {#if queue.isThrough}{@render button('Begin again', '', () => queue.again())}{/if}
    {#if queue.canSkip}{@render button(skips, 'J', () => queue.skip())}{/if}
    {#if queue.done}
      {@render button(queue.done === 'done' ? 'Done' : 'Not done', 'D', () => void queue.finish())}
    {/if}
  </span>
</div>

<style>
  .onward {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 10px;
    min-height: 30px;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  p {
    flex: 1 1 200px;
    min-width: 0;
    margin: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    color: var(--flab-text);
    font-weight: 600;
    unicode-bidi: isolate;
  }

  .acts {
    display: flex;
    flex: none;
    gap: 6px;
    margin-left: auto;
  }

  button {
    display: flex;
    align-items: center;
    gap: 7px;
    min-height: 28px;
    padding: 0 10px;
    border: 1px solid var(--flab-line);
    border-radius: 999px;
    background: none;
    color: var(--flab-text);
    font-size: 12.5px;
    font-weight: 600;
  }

  button:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  kbd {
    color: var(--flab-text-quiet);
    font: inherit;
    font-weight: 400;
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      min-height: 44px;
      padding: 0 14px;
    }

    kbd {
      display: none;
    }
  }
</style>
