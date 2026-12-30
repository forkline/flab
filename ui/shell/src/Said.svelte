<script lang="ts">
/**
 * What just happened because the person asked for it. It lies over the page, so that nothing moves away
 * under their next press: beside the title of the workspace, where Flab has nothing to press.
 */
interface Props {
  said: string | undefined
  /** What they can do about that, such as see it or take it back. */
  does?: string | undefined
  onNext(): void
  onHide(): void
}

const { said, does, onNext, onHide }: Props = $props()
</script>

<!-- Always there, so that a screen reader says it when it appears. -->
<div class="place" role="status">
  {#if said}
    <div class="said"><p>{said}</p>
      {#if does}<button onclick={onNext}>{does}</button>{/if}
      <button onclick={onHide}>Hide</button></div>
  {/if}
</div>

<style>
  .place {
    position: absolute;
    z-index: 2;
    top: 10px;
    right: var(--flab-space-page);
    display: flex;
    justify-content: flex-end;
    max-width: min(560px, 55%);
  }

  .said {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    padding: 6px 6px 6px 14px;
    border: 1px solid var(--flab-line);
    border-radius: min(18px, var(--flab-shape-panel));
    background: var(--flab-selected-fill);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.18);
    color: var(--flab-selected-text);
    overflow-wrap: anywhere;
  }

  p {
    flex: 1 1 160px;
    min-width: 0;
  }

  button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  /* Over the title, and beside the two buttons that are always there. */
  @media (width < 760px) {
    .place {
      right: 138px;
      left: 8px;
      justify-content: flex-start;
      max-width: none;
    }

    p {
      flex-basis: 100%;
    }
  }
</style>
