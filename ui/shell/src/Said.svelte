<script lang="ts">
import { lieBeside } from './said-place.ts'

/** What just happened because the person asked for it. */
interface Props {
  said: string | undefined
  /** What they can do about that, such as see it or take it back. */
  does?: string | undefined
  onNext(): void
  onHide(): void
}

const { said, does, onNext, onHide }: Props = $props()

/** Other words need another place. */
function lie(words: HTMLElement) {
  void [said, does]
  return lieBeside(words)
}
</script>

<!-- Always there, so that a screen reader says it when it appears. -->
<div role="status">
  {#if said}
    <div class="said" {@attach lie}><p>{said}</p>
      {#if does}<button onclick={onNext}>{does}</button>{/if}
      <button onclick={onHide}>Hide</button></div>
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
</style>
