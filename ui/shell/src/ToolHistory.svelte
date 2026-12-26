<script lang="ts">
import { untrack } from 'svelte'
import type { Edits, FlabApi, ToolChange } from './api.ts'
import { when } from './shared.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  edits: Edits
  /** The name of its folder. */
  tool: string
  onGoBack(change: ToolChange): void
}

/** The commits that changed a tool. Each state can come back, as a new commit. */
const { api, edits, tool, onGoBack }: Props = $props()

const history = untrack(() =>
  watched(api, async (reader) => {
    // This is read again when something about a tool changes.
    await reader.tools()
    return edits.changes(tool)
  }),
)
$effect(() => () => history.close())

const changes = $derived(history.value?.changes ?? [])
const uncommitted = $derived(history.value?.uncommitted ?? false)
</script>

{#if history.problem !== undefined}
  <p class="note" role="status">{visibly(String(history.problem))}</p>
{/if}
{#if history.value}
  {#if uncommitted}
    <p class="note">
      The files in the folder are different from the last commit. If you go back to a version, Flab
      commits them first.
    </p>
  {/if}
  <ol>
    {#each changes as change, at (change.commit)}
      {const isNow = $derived(at === 0 && !uncommitted)}
      <li aria-current={isNow || undefined}>
        <div>
          <strong>{visibly(change.message)}</strong>
          <span class="quiet">
            {when(change.at)}, by {visibly(change.by)}, <code>{change.commit.slice(0, 7)}</code>
          </span>
        </div>
        {#if isNow}
          <span class="label">{change.there ? 'This is what you have' : 'It isn’t there now'}</span>
        {:else if change.there}
          <button
            aria-label="Go back to {change.commit.slice(0, 7)}, {change.message}"
            onclick={() => onGoBack(change)}
          >
            Go back to this
          </button>
        {/if}
      </li>
    {:else}
      <li class="quiet">There is no commit with this tool yet.</li>
    {/each}
  </ol>
  <p class="quiet">
    Going back makes a new commit with the files as they were. Nothing in here gets lost.
  </p>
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
    min-height: 60px;
    padding: 8px var(--flab-space-panel);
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

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .note {
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
