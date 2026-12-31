<script lang="ts">
import { visibly } from '../visibly.ts'
import type { RepositoryStarts } from './source.ts'

interface Props {
  /** What there is for one harness. */
  found: RepositoryStarts | undefined
  /** Only some of the workers can be this one. */
  worker?: boolean
}

const { found, worker = false }: Props = $props()

const kinds: Record<string, string> = {
  hook: 'Hook',
  server: 'MCP server',
  helper: 'Helper',
  variable: 'Variable',
  plugin: 'Plugin',
}
</script>

{#if found && found.starts.length > 0}
  {const who = $derived(visibly(found.name))}
  <!-- The line at the field leads here. -->
  <div class="attention small" role="status" tabindex="-1" data-starts>
    <p>{worker ? `A worker that is ${who}` : who} starts or uses these of the repository without asking you:</p>
    <ul>
      {#each found.starts as { file, kind, name = '', runs }, index (index)}
        <li>
          {#if kind === 'unknown'}
            <code>{visibly(file)}</code>, and Flab can’t say all that is in it
          {:else}
            {kinds[kind] ?? visibly(kind)}
            {visibly(name)}{#if runs}: <code>{visibly(runs)}</code>{/if}
            <span class="quiet">({visibly(file)})</span>
          {/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .attention {
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  ul {
    max-height: 12rem;
    padding-left: 1.2em;
    overflow: auto;
    list-style: disc;
  }

  .quiet {
    color: inherit;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
  }
</style>
