<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import type { EditPlan } from './api.ts'
import { visibly } from './visibly.ts'

/** The files that something would change, and how. */
interface Props {
  plan: EditPlan
  /** All of it, as high as it has to be, where the page around it scrolls. */
  whole?: boolean
}

const { plan, whole = false }: Props = $props()

/** A copy can have many files, and their folders say enough. */
const most = 12
const words = { new: 'New', changed: 'Changed', removed: 'Removed' }
const more = $derived(plan.files.length - most)

function showDiff(place: HTMLElement) {
  const block = diff(place, { label: 'What changes' })
  block.show(visibly(plan.diff))
  return () => block.remove()
}
</script>

<!-- The changes name their files too. -->
{#if !whole || !plan.diff}
<ul>
  {#each plan.files.slice(0, most) as { path, what } (path)}
    <li><span class="quiet">{words[what]}</span> <code>{visibly(path)}</code></li>
  {/each}
  {#if more > 0}<li class="quiet">And {more} more files in the same folder.</li>{/if}
</ul>
{/if}
{#if plan.diff}<div class={['changes', whole && 'whole']} {@attach showDiff}></div>{/if}

<style>
  code {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  .changes {
    display: flex;
    min-width: 0;
    max-height: min(340px, 45vh);
  }

  .changes.whole {
    max-height: none;
  }

  .changes > :global(.flab-block) {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
</style>
