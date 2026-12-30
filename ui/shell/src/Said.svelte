<script lang="ts">
import { untrack } from 'svelte'
import { lieBeside } from './said-place.ts'
import { Steady } from './talk/steady.svelte.ts'

/** What just happened because the person asked for it. */
interface Props {
  said: string | undefined
  /** What they can do about that, such as see it or take it back. */
  does?: string | undefined
  onNext(): void
  onHide(): void
}

const { said, does, onNext, onHide }: Props = $props()

let box = $state<HTMLElement>()

/**
 * They come right after a press. Below the page, they take their room from it, so the next press can
 * land on a button here that wasn't there yet when somebody decided on it.
 */
const steady = new Steady(
  () => {
    const { left, right, bottom } = box?.getBoundingClientRect() ?? new DOMRect()
    return [left, right, bottom].map(Math.round).join(' ')
  },
  () => false,
)
$effect(() => {
  void does
  if (said) untrack(() => steady.touch())
})

/** Other words need another place. */
function lie(words: HTMLElement) {
  void [said, does]
  return lieBeside(words, () => steady.look())
}

function press(event: Event, go: () => void) {
  if (steady.allows(event)) go()
}
</script>

<!-- Always there, so that a screen reader says it when it appears. -->
<div role="status">
  {#if said}
    <div class="said" bind:this={box} {@attach lie}><p>{said}</p>
      {#if does}
        <button aria-disabled={!steady.ready} onclick={(event) => press(event, onNext)}>
          {does}
        </button>
      {/if}
      <button aria-disabled={!steady.ready} onclick={(event) => press(event, onHide)}>Hide</button></div>
  {/if}
</div>

<style>
  /* Where they don't lie over the page, they are below it. */
  [role='status'] {
    order: 1;
  }

  .said {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    padding: 6px 6px 6px 14px;
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    overflow-wrap: anywhere;
  }

  .said:global(.over) {
    position: absolute;
    z-index: 1;
    width: max-content;
    border: 1px solid var(--flab-line);
    border-radius: min(18px, var(--flab-shape-panel));
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.18);
  }

  p {
    flex: 1 1 160px;
    min-width: 0;
  }

  button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>
