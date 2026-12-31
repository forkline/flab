<script lang="ts">
/** Why a yes waits, while the end of what it is for hasn't been in sight. */
import type { Snippet } from 'svelte'
import type { ToEnd } from './to-end.svelte.ts'

interface Props {
  read: ToEnd
  children: Snippet
}

const { read, children }: Props = $props()
</script>

<!-- It keeps its place, so that nothing moves under a finger. -->
{#if read.isLong}
  <p class={['quiet', read.seen && 'seen']} role="status">
    {#if read.seen}That is all of it.{:else}{@render children()}{/if}
  </p>
{/if}

<style>
  p {
    flex: none;
    margin-top: 10px;
    font-size: 13.5px;
  }

  .seen {
    visibility: hidden;
  }
</style>
