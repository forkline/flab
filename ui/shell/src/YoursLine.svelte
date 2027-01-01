<script lang="ts">
/** What is said above the panels about what you arranged. While yours is seen, `YoursButton` does. */
import type { Workspace } from './workspaces.ts'

interface Props {
  workspace: Workspace
  /** You just put it away, in this tab, or into the file. */
  isPutAway: boolean | 'saved'
  /** Missing where there is no repository to save into. */
  onSave: (() => void) | undefined
  onUndo(): void
  /** To how it was before you arranged it in this tab, while that can be done. */
  onPutBack?: (() => void) | undefined
}

const { workspace, isPutAway, onSave, onUndo, onPutBack }: Props = $props()

const yours = $derived(workspace.yours)
const under = $derived(workspace.file ? 'the file' : 'Flab’s own')
</script>

{#if workspace.made}
  <div class="said" role="status">
    <p>
      {#if workspace.file?.moved_from}
        Your Flab repository has <code>workspaces/{workspace.file.moved_from}.yaml</code> now, so
        yours is called {workspace.id}.
      {:else}
        Only on this computer, until you save it.
      {/if}
    </p>
    {#if onPutBack}<button onclick={onPutBack}>Put back</button>{/if}
    {#if onSave && yours?.columns?.length}<button onclick={onSave}>Save to the file</button>{/if}
  </div>
{:else if yours?.unreadable}
  <div class="said" role="status">
    <p>What you arranged here can’t be read. It is kept, and you see {under}.</p>
  </div>
{:else if !yours?.columns && isPutAway && yours?.before}
  <div class="said" role="status">
    <p>{isPutAway === 'saved' ? 'Saved to the file.' : 'Your arrangement is put away.'}</p>
    <button onclick={onUndo}>Bring it back</button>
  </div>
{/if}

<style>
  .said {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  p {
    flex: 0 1 auto;
    min-width: 0;
    max-width: var(--flab-reading-width);
  }
</style>
