<script lang="ts">
import { visibly } from '../visibly.ts'
import type { ClaudeStarts } from './source.ts'

interface Props {
  starts: ClaudeStarts[] | undefined
  /** The first words of the sentence. */
  who: string
}

const { starts = [], who }: Props = $props()

const kinds: Record<string, string> = {
  hook: 'Hook',
  server: 'MCP server',
  helper: 'Helper',
  variable: 'Variable',
  plugin: 'Plugin',
}
</script>

{#if starts.length > 0}
  <!-- The line at the field leads here. -->
  <div class="attention small" role="status" tabindex="-1" data-starts>
    <p>{who} starts or uses these of the repository without asking you:</p>
    <ul>
      {#each starts as { file, kind, name = '', runs }, index (index)}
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
