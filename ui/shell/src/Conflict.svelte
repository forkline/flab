<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import { visibly } from './visibly.ts'

interface Props {
  /** From the file as it is now to what the form or the agent would make of it. */
  changes: string
  what?: string
  /** The words for keeping the file, and for writing over it. */
  theirs?: string
  mine?: string
  onReload(): void
  onOverwrite(): void
}

const {
  changes,
  what = 'The file changed on the disk since you opened this form',
  theirs = 'Take the file, and forget mine',
  mine = 'Put mine over it',
  onReload,
  onOverwrite,
}: Props = $props()

function showDiff(place: HTMLElement) {
  const block = diff(place, { label: 'The file now, and yours' })
  block.show(visibly(changes))
  return () => block.remove()
}
</script>

<section role="alert" aria-label="The file has changed" tabindex="-1" {@attach (place) => place.focus()}>
  <p>
    <strong>{what},</strong> so nothing was saved.
    {#if changes}Lines with a minus are in the file now. Lines with a plus are new.{/if}
  </p>
  {#if changes}<div {@attach showDiff}></div>{/if}
  <p class="buttons">
    <button type="button" onclick={onReload}>{theirs}</button>
    <button type="button" onclick={onOverwrite}>{mine}</button>
  </p>
  <p class="small">If you put the new one over it, Flab commits the file as it is now first.</p>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  div {
    display: flex;
    max-height: 300px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  div > :global(.flab-block) {
    flex: 1;
    min-height: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 10px;
  }

  button {
    background: var(--flab-panel);
  }
</style>
