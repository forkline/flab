<script lang="ts" module>
import type { Workspace } from './workspaces.ts'

/** Whether what you arranged is beside something newer. */
export const whatChanged = (workspace: Workspace) =>
  workspace.yours?.base === workspace.base?.revision
    ? undefined
    : workspace.file
      ? 'The file changed'
      : 'Flab’s own one is different now'
</script>

<script lang="ts">
/** Beside “Arrange”: that you arranged this workspace yourself, and what can be done about it. */
import Popped from './talk/Popped.svelte'

interface Props {
  workspace: Workspace
  /** Missing where there is no repository to save into. */
  onSave: (() => void) | undefined
  onBack(): void
  onDifference(): void
  /** To how it was before you arranged it in this tab, while that can be done. */
  onPutBack?: (() => void) | undefined
}

const { workspace, onSave, onBack, onDifference, onPutBack }: Props = $props()

const changed = $derived(whatChanged(workspace))
const sentence = $derived(
  changed ? `${changed}. You see yours.` : 'Arranged only on this computer.',
)
</script>

<!-- For a screen reader, which hears it when it comes. -->
<span class="unseen" role="status">{sentence}</span>
<div class={[changed && 'changed']}>
<Popped id="yours-{workspace.id}" label="Your arrangement" chooses width={280}>
  {#snippet words()}<span>{changed ?? 'Arranged by you'}</span>{/snippet}
  {#snippet children(close)}
    {#snippet row(words: string, does: () => void)}
      <button
        class="pop-row"
        onclick={() => {
          close()
          does()
        }}
      >
        {words}
      </button>
    {/snippet}
    <p>{sentence}</p>
    {#if onPutBack}{@render row('Put back', onPutBack)}{/if}
    {@render row('Show the difference', onDifference)}
    {#if onSave}{@render row('Save to the file', onSave)}{/if}
    {@render row(workspace.file ? 'Use the file' : 'Back to Flab’s', onBack)}
  {/snippet}
</Popped>
</div>

<style>
  p {
    color: var(--flab-text-quiet);
  }

  .changed :global(.opener) {
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .unseen {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }
</style>
