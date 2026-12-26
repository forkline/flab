<script lang="ts">
import type { Problem } from './api.ts'
import { visibly } from './visibly.ts'

const { problems }: { problems: Problem[] } = $props()

/** One mistake can cause many. The first ones say enough. */
const most = 5
const others = $derived(problems.length - most)
</script>

<ul>
  <!-- No key: the same mistake can be twice on one line. -->
  {#each problems.slice(0, most) as { file, line, message, fix }}
    <li>
      <code>{file}{line === null ? '' : `:${line}`}</code>
      <span>{visibly(message)}</span>
      {#if fix}<span>{visibly(fix)}</span>{/if}
    </li>
  {/each}
</ul>
{#if others > 0}
  <p>And {others} more. <code>flab check</code> shows all of them.</p>
{/if}

<style>
  ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
