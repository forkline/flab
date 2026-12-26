<script lang="ts">
/**
 * What came of a conversation: the work items that were made from it, their runs, and branches. The
 * work items say where they came from, so nothing else has to keep a list.
 */
import type { Conversation, Ref, RunSummary } from '@forkline/flab-tool'
import { type Made, madeFrom } from '@forkline/flab-tool/made'
import { onDestroy, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'

interface Props {
  api: FlabApi
  talk: Conversation
  onOpen(thing: Ref): void
}

const { api, talk, onOpen }: Props = $props()

const found: Watched<Made[]> = untrack(() => {
  const id = talk.ref.id
  return watched(api, (reader) =>
    madeFrom({ list: (kind) => reader.list(kind, null) as Promise<never> }, id),
  )
})
onDestroy(() => found.close())

const branches = $derived((talk.branches ?? []).filter((one) => one.name || one.failed))
const count = $derived(
  (found.value ?? []).reduce((sum, { runs }) => sum + 1 + runs.length, 0) + branches.length,
)
const state = (run: RunSummary) => run.result ?? run.state
</script>

{#if count > 0}
  <details class="made">
    <summary>Made from this conversation: {count}</summary>
    <ul aria-label="Made from this conversation">
      {#each found.value ?? [] as { work, runs } (work.ref.id)}
        <li>
          <span>Work item</span>
          <button onclick={() => onOpen(work.ref)}>{visibly(work.title)}</button>
          <span class="small quiet">{work.state}</span>
        </li>
        {#each runs as run (run.ref.id)}
          <li>
            <span>Run</span>
            <button onclick={() => onOpen(run.ref)}>{visibly(run.title)}</button>
            <span class="small quiet">{state(run)}</span>
          </li>
        {/each}
      {/each}
      {#each branches as branch (branch.id)}
        <li>
          {#if branch.name}
            <span>Branch</span>
            <code>{visibly(branch.name)}</code>
          {:else}
            <span class="small">No branch: {visibly(branch.failed ?? '')}</span>
          {/if}
        </li>
      {/each}
    </ul>
  </details>
{/if}

<style>
  .made {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  summary {
    min-height: 44px;
    line-height: 44px;
  }

  ul {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    min-height: 32px;
  }

  /* One line each, however long the title is. The whole of it is on the thing itself. */
  button {
    min-width: 0;
    overflow: hidden;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    text-align: left;
    text-decoration: underline;
    text-overflow: ellipsis;
    text-underline-offset: 3px;
    white-space: nowrap;
  }

  li > span {
    flex: none;
    white-space: nowrap;
  }

  code {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Why there is no branch is read whole. */
  li > span:only-child {
    white-space: normal;
  }
</style>
