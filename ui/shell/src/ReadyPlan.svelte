<script lang="ts">
/** What a change would do: each file before and after. Nothing happens until the person says so. */
import { diff } from '@forkline/flab-tool/diff'
import Words from './form/Words.svelte'
import type { ReadyPlan } from './ready.ts'
import { visibly } from './visibly.ts'

interface Props {
  plan: ReadyPlan
  /** It's another plan than the one that they just agreed to. */
  isNew: boolean
  busy: boolean
  onYes(): void
  onNo(): void
}

const { plan, isNew, busy, onYes, onNo }: Props = $props()

function showDiff(text: string) {
  return (place: HTMLElement) => {
    // One file each, and it is agreed to, so no line is cut or left for later.
    const block = diff(place, { label: 'What changes', files: false, whole: true })
    block.show(visibly(text))
    return () => block.remove()
  }
}

function hear(element: HTMLElement) {
  element.focus({ preventScroll: true })
  element.scrollIntoView({ block: 'nearest' })
}
</script>

<section class="plan" aria-label="What Flab will do" tabindex="-1" {@attach hear}>
  {#if isNew}
    <p role="status">Something changed meanwhile, so nothing happened. This is what Flab would do now.</p>
  {/if}
  {#each plan.says as line (line)}<p><Words text={line} /></p>{/each}
  {#each plan.files as file (file.path)}
    <p><code>{visibly(file.path)}</code></p>
    {#if file.diff}<div class="changes" {@attach showDiff(file.diff)}></div>{/if}
  {/each}
  <div class="buttons">
    <button class="yes" aria-disabled={busy} onclick={onYes}>{busy ? 'Working…' : 'Do it'}</button>
    <button onclick={onNo}>Leave it as it is</button>
  </div>
</section>

<style>
  .plan {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    width: 100%;
    padding: 12px;
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    overflow-wrap: anywhere;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .changes {
    min-width: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
