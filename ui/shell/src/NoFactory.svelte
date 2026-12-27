<script lang="ts">
/**
 * Above the factories: an agent can make one with you, and while there is none, there is the way to
 * the one that comes with Flab.
 */
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  onGetReady(): void
  onAsk(): void
}

const { api, onGetReady, onAsk }: Props = $props()

const factories: Watched<unknown[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
</script>

{#if factories.value}
  <p>
    {#if factories.value.length === 0}
      <button onclick={onGetReady}>Use Flab’s first factory</button>
    {/if}
    <button onclick={onAsk}>Make a factory with an agent</button>
  </p>
{/if}
