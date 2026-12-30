<script lang="ts">
import type { Right } from './rights.ts'
import { inFull } from './visibly.ts'

/** What a tool may do. */
interface Props {
  rights: readonly Right[]
  /** Those that the tool didn't have before, if this is a change of one. */
  fresh?: readonly Right[] | undefined
}

const { rights, fresh }: Props = $props()
const isNew = $derived(new Set(fresh?.map(({ key }) => key)))
const before = $derived(rights.filter(({ key }) => !isNew.has(key)))
</script>

{#snippet list(some: readonly Right[])}
  <ul>
    {#each some as { key, words, exactly } (key)}
      <li>{words}{#if exactly}<pre>{inFull(exactly)}</pre>{/if}</li>
    {/each}
  </ul>
{/snippet}

{#if rights.length === 0}
  <p>It reads nothing from Flab, and asks for nothing.</p>
{:else if fresh}
  {#if fresh.length > 0}<p>New in this change:</p>{@render list(fresh)}{/if}
  {#if before.length > 0}<p>As before:</p>{@render list(before)}{/if}
{:else}
  {@render list(rights)}
{/if}
<p class="quiet">
  That is once you keep it. The preview only reads: what it writes stays in the preview, and it asks
  before anything else.
</p>

<style>
  ul {
    display: grid;
    gap: 6px;
    padding-left: 20px;
    list-style: disc;
  }

  pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    overflow: clip;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }
</style>
