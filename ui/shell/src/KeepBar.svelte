<script lang="ts">
/**
 * The bar below what an agent makes. It is the same for one tool and for a workspace, and at the same
 * place, so “Keep” doesn’t move when one becomes the other.
 */
import type { Snippet } from 'svelte'

interface Props {
  /** For whoever has to know where it is. */
  element?: HTMLElement | undefined
  /** It may stand somewhere else now, such as when the field below it got lower. */
  onMoved(): void
  /** A text first, then the buttons. */
  children: Snippet
}

let { element = $bindable(), onMoved, children }: Props = $props()

$effect(() => {
  if (!element) return
  const looks = new ResizeObserver(() => onMoved())
  looks.observe(element)
  if (element.parentElement) looks.observe(element.parentElement)
  return () => looks.disconnect()
})
</script>

<fieldset class="keep" aria-label="What to do with it" bind:this={element}>
  {@render children()}
</fieldset>

<style>
  .keep {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 36px;
    margin: 0;
    padding: 0 0 0 4px;
    border: 0;
    font-size: 13.5px;
  }

  .keep > :global(p) {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .keep :global(strong) {
    font-weight: 600;
  }

  .keep > :global(:is(button, a)),
  .keep > :global(div > button) {
    flex: none;
    min-height: 36px;
  }

  /* A link that stands beside buttons looks like one. */
  .keep > :global(a) {
    display: inline-flex;
    align-items: center;
    padding: 0 19px;
    border-radius: var(--flab-shape-button);
    font-weight: 600;
    text-decoration: none;
  }

  .keep :global(.main) {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .keep :global([aria-disabled='true']) {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  /* A finger needs more than a pointer. */
  @media (pointer: coarse), (width < 760px) {
    .keep {
      min-height: 44px;
    }

    .keep > :global(:is(button, a)),
    .keep > :global(div > button) {
      min-height: 44px;
    }
  }

  /* What it says has a line of its own if three buttons leave no room for it. */
  @media (width < 760px) {
    .keep {
      flex-wrap: wrap;
      justify-content: flex-end;
      row-gap: 0;
    }

    .keep > :global(p) {
      flex: 1 1 auto;
    }
  }
</style>
