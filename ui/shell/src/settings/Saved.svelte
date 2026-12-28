<script lang="ts">
/** What became of a change that was saved at once, with the way back. */
import { visibly } from '../visibly.ts'
import type { Saving } from './saving.svelte.ts'

const { saving, title }: { saving: Saving; /** Of what. */ title: string } = $props()
</script>

<p class="saved small" role="status">
  {#if saving.saved}
    <span>Saved{saving.note ? `. ${visibly(saving.note)}` : ''}</span>
    <button aria-label="Undo the change of {title}" onclick={() => void saving.undo()}>Undo</button>
  {/if}
</p>

<style>
  .saved {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 12px;
  }

  .saved:empty {
    display: none;
  }
</style>
