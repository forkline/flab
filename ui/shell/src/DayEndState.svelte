<script lang="ts">
/** How far today's eod is, and nothing that Flab doesn't know. "Done" says that the engine
    finished, not that its work is good. */
import type { Ref } from '@forkline/flab-tool'
import type { EodFinish } from './api.ts'
import { visibly } from './visibly.ts'

interface Props {
  finish: EodFinish
  onShow(conversation: Ref): void
}

const { finish, onShow }: Props = $props()
</script>

<div class="finish" role="status">
  {#if finish.state === 'working'}
    <p class="attention">Working. Don’t close your laptop yet.</p>
  {:else if finish.state === 'asking'}
    <div class="attention">
      {#each finish.asks ?? [] as ask, index (index)}
        <p>It asks: {visibly(ask)}</p>
      {/each}
      <p>Don’t close your laptop yet.</p>
      <button type="button" class="small" onclick={() => onShow(finish.conversation)}>Answer</button>
    </div>
  {:else if finish.state === 'answered'}
    <p class="attention">
      The engine has answered. Flab can’t tell whether agents of it still work.
    </p>
  {:else if finish.state === 'done'}
    <p class="done">Done. You can close your laptop.</p>
  {:else}
    <p class="attention">It failed: {visibly((finish.why ?? '').replace(/\.$/, ''))}.</p>
  {/if}
  {#if finish.others > 0 && finish.state !== 'failed'}
    <p class="small quiet">
      {finish.others === 1
        ? '1 other run or conversation still works on this computer. It pauses when it sleeps.'
        : `${finish.others} other runs or conversations still work on this computer. They pause when it sleeps.`}
    </p>
  {/if}
</div>

<style>
  .finish {
    display: grid;
    justify-items: start;
    gap: 6px;
    min-width: 0;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .attention {
    display: grid;
    justify-items: start;
    gap: 6px;
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .done {
    font-weight: 600;
  }
</style>
