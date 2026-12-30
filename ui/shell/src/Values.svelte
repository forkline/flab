<script lang="ts">
import type { More } from './host.ts'
import { exactly, inFull } from './visibly.ts'

/**
 * What a tool gives to something that needs a yes. A line break in one value could make it look like
 * two, so each has a box of its own, below its name in Flab's words.
 */
const { values }: { values: NonNullable<More['values']> } = $props()
</script>

<dl>
  {#each values as { name, value }, at (at)}
    <div>
      {#if name !== undefined}<dt class="small">{exactly(name)}</dt>{/if}
      <dd>
        {#if value.trim() === '' && !inFull(value).trim()}
          <span class="small quiet">Nothing</span>
        {:else}
          <pre>{inFull(value)}</pre>
        {/if}
      </dd>
    </div>
  {/each}
</dl>

<style>
  dl {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    margin: 0;
  }

  dt,
  dd {
    margin: 0;
    overflow: clip;
    overflow-wrap: anywhere;
    unicode-bidi: isolate;
  }

  pre {
    margin: 0;
    padding: 6px 10px;
    overflow: clip;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }
</style>
