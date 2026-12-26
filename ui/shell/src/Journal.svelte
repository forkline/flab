<script lang="ts">
import type { Ref } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { Asked, FlabApi } from './api.ts'
import { type Adds, howOf, titleOfKind, when, whoOf } from './shared.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  adds: Adds
  onOpenThing(ref: Ref): void
}

/** Every action of a tool that somebody asked for, the newest first. */
const { api, adds, onOpenThing }: Props = $props()

const asked = untrack(() =>
  watched(api, (reader) => reader.list('flab/action', null) as Promise<Asked[]>),
)
$effect(() => () => asked.close())

const values = (one: Asked) =>
  Object.entries(one.values ?? {})
    .map(([name, value]) => `${name}: ${value}`)
    .join(', ')
</script>

{#if asked.problem !== undefined}
  <p class="note" role="status">{visibly(String(asked.problem))}</p>
{/if}
{#if asked.value}
  <ol>
    {#each asked.value as one (one.id)}
      <li>
        <div>
          <strong>{visibly(one.title)}</strong>
          <span class="quiet">{when(one.at)}, by {visibly(whoOf(one.by))}</span>
          {#if values(one)}<span>With {visibly(values(one))}</span>{/if}
          <span>{howOf(one)}</span>
        </div>
        <button
          aria-label="{titleOfKind(one.on.kind, adds)} {visibly(one.on.id)}"
          onclick={() => onOpenThing(one.on)}
        >
          {titleOfKind(one.on.kind, adds)}
        </button>
      </li>
    {:else}
      <li class="quiet">Nobody has asked for an action of a tool yet. Each one is listed here.</li>
    {/each}
  </ol>
{/if}

<style>
  ol {
    display: grid;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 14px;
    padding: 10px var(--flab-space-panel);
    overflow-wrap: anywhere;
  }

  li + li {
    border-top: 1px solid var(--flab-line);
  }

  div {
    display: grid;
    flex: 1 1 220px;
    min-width: 0;
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
