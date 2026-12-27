<script lang="ts">
/**
 * Above the factories: an agent can make one with you, and while there is none, there is the way to
 * the one that comes with Flab.
 */
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import type { ReadyNow } from './setup/now.svelte.ts'
import { placed } from './setup/todos.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  ready: ReadyNow
  onSetUp(part: string): void
  onAsk(): void
}

const { api, ready, onSetUp, onAsk }: Props = $props()

const factories: Watched<unknown[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
/** Without a product there is nothing for a factory to work on. */
const hasProduct = $derived(!!ready.now && placed(ready.now).length > 0)
</script>

{#if factories.value && ready.now}
  {#if factories.value.length === 0 && !hasProduct}
    <p class="flab-beside">
      <span>A factory says how work on a product gets done. Flab has one to begin with, once you have a product.</span>
      <button onclick={() => onSetUp('')}>Open Setup</button>
    </p>
  {:else}
    <p>
      {#if factories.value.length === 0}
        <button onclick={() => onSetUp('first-run')}>Use Flab’s first factory</button>
      {/if}
      <button onclick={onAsk}>Make a factory with an agent</button>
    </p>
  {/if}
{/if}
