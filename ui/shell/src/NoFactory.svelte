<script lang="ts">
/** Above the factories while there is none: the way to the one that comes with Flab. */
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import { type Watched, watched } from './watched.svelte.ts'

const { api, onGetReady }: { api: FlabApi; onGetReady(): void } = $props()

const factories: Watched<unknown[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
</script>

{#if factories.value?.length === 0}
  <p><button onclick={onGetReady}>Use Flab’s first factory</button></p>
{/if}
