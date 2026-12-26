<!--
  One line on Today and in Tools when somebody else added or updated an extension, such as after a
  `git pull`. Nothing is fetched before the press.
-->
<script lang="ts">
import { getContext } from 'svelte'
import type { Adding } from './added.svelte.ts'

const adding = getContext<Adding | undefined>('adding')
const count = $derived(adding?.waiting.length ?? 0)
</script>

{#if adding?.isNews}
  <div class="waiting">
    <button class="look" onclick={() => adding.takeNew()}>
      {count === 1 ? '1 extension waits' : `${count} extensions wait`} for your yes
    </button>
    <button onclick={() => adding.putOff()}>Not now</button>
  </div>
{/if}

<style>
  .waiting {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .look {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-weight: 600;
  }
</style>
