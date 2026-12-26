<script lang="ts">
/** One thing that Flab needs, with its state. What is done folds. */
import type { Snippet } from 'svelte'
import { untrack } from 'svelte'

interface Props {
  title: string
  done: boolean
  /** Such as "Done" or "To do", in words. */
  state: string
  /** One line that is seen also while it's folded. */
  about?: string
  children: Snippet
}

const { title, done, state: words, about, children }: Props = $props()

let open = $state(untrack(() => !done))
// Folds when it becomes done, and opens again if it isn't any more.
let was = untrack(() => done)
$effect(() => {
  if (done === was) return
  was = done
  open = !done
})
</script>

<details bind:open>
  <summary>
    <h2>{title}</h2>
    <span class={['state', done && 'done']}>{words}</span>
    {#if about}<span class="about small quiet">{about}</span>{/if}
  </summary>
  <div class="body">{@render children()}</div>
</details>

<style>
  details {
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  summary {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 12px;
    min-height: 44px;
    padding: 12px var(--flab-space-panel);
    cursor: pointer;
    overflow-wrap: anywhere;
  }

  summary::before {
    content: '▸';
    color: var(--flab-text-quiet);
  }

  details[open] > summary::before {
    content: '▾';
  }

  h2 {
    margin: 0;
    font-size: inherit;
    font-weight: 600;
  }

  .state {
    padding: 0 8px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .state.done {
    background: none;
    color: var(--flab-text-quiet);
  }

  .about {
    flex-basis: 100%;
  }

  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    justify-items: start;
    gap: 10px;
    padding: 0 var(--flab-space-panel) var(--flab-space-panel);
    overflow-wrap: anywhere;
  }
</style>
