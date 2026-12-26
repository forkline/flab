<script lang="ts">
/** A few rows on Today that are ticked by what happened, and closed for good with one press. */
import { untrack } from 'svelte'
import type { Ready, ReadyState } from './ready.ts'

interface Props {
  ready: Ready
  /** Another text whenever something that ticks a row may have happened. */
  stamp: string
  onLook(): void
  onGetReady(): void
  /** Whether there are rows is known, or can't be. */
  onRead?: () => void
}

const { ready, stamp, onLook, onGetReady, onRead }: Props = $props()

let steps = $state.raw<ReadyState['steps']>()

$effect(() => {
  void stamp
  untrack(() => {
    ready.state().then(
      (now) => {
        onRead?.()
        steps = now.steps
        // It ends by itself, and stays ended.
        const { product, talked, ran, closed } = now.steps
        if (product && talked && ran && !closed) void ready.closeSteps().catch(() => {})
      },
      () => onRead?.(),
    )
  })
})

const rows = $derived(
  steps
    ? [
        { done: steps.product, words: 'Add a product', press: 'Get ready', go: onGetReady },
        { done: steps.talked, words: 'Look at it in a conversation', press: 'Look at this repository', go: onLook },
        { done: steps.ran, words: 'Finish a run of a factory', press: 'Start a small task', go: onGetReady },
      ]
    : [],
)
const shown = $derived(!!steps && !steps.closed && rows.some(({ done }) => !done))

async function close() {
  await ready.closeSteps()
  steps = steps && { ...steps, closed: true }
}
</script>

{#if shown}
  <section aria-labelledby="first-steps">
    <h2 id="first-steps" class="panel-title">First steps</h2>
    <ul>
      {#each rows as { done, words, press, go } (words)}
        <li class={[done && 'done']}>
          <span class="mark" aria-hidden="true">{done ? '✓' : '○'}</span>
          <span class="words">{words}{#if done}<span class="unseen">, done</span>{/if}</span>
          {#if !done}<button onclick={go}>{press}</button>{/if}
        </li>
      {/each}
    </ul>
    <button class="close" onclick={close}>Don’t show this again</button>
  </section>
{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: var(--flab-space-panel);
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  h2 {
    margin: 0;
  }

  ul {
    display: grid;
    gap: 6px;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  /* The two marks aren't equally wide. */
  .mark {
    width: 1em;
    text-align: center;
  }

  .words {
    flex: 1 1 12em;
  }

  .done .words {
    color: var(--flab-text-quiet);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .close {
    justify-self: start;
  }
</style>
