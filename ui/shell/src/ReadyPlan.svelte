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
  /** What the button does, such as “Add the product”. */
  yes: string
  onYes(): void
  onNo(): void
}

const { plan, isNew, busy, yes, onYes, onNo }: Props = $props()

function showDiff(text: string) {
  return (place: HTMLElement) => {
    // One file each, and it is agreed to, so no line is cut or left for later.
    const block = diff(place, { label: 'What changes', files: false, whole: true })
    block.show(visibly(text))
    // Git's own lines are said in words above. Between two places that change there is a sign.
    const ends = place.querySelectorAll('.row.note').length
    for (const row of place.querySelectorAll('.row.file, .row.hunk, .row.note')) {
      const said = row.querySelector('.text')
      if (row.matches('.note') && said?.textContent?.startsWith('No newline')) {
        // It says so for both sides if that doesn't change.
        if (ends > 1) row.remove()
        else said.textContent = 'The file ends without a line break'
        continue
      }
      if (row.matches('.hunk') && row.previousElementSibling?.matches('.same, .added, .removed')) {
        if (said) said.textContent = '…'
      } else if (!row.matches('.note') || /^(new|deleted) file/.test(said?.textContent ?? ''))
        row.remove()
    }
    return () => block.remove()
  }
}

/** What happens to the file itself, which Git says above the lines. */
function whole(diff: string) {
  const [head = ''] = diff.split('\n@@', 1)
  const mode = (which: string) => head.match(new RegExp(`^${which} mode (\\d+)$`, 'm'))?.[1]
  const runs = (mode: string | undefined) => mode === '100755'
  if (mode('deleted file')) return 'This file is deleted'
  if (mode('new file')) return runs(mode('new file')) ? 'New file, which can run as a program' : 'New file'
  if (mode('new'))
    return runs(mode('new')) ? 'It can run as a program from now on' : 'It can’t run as a program any more'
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
    {const what = $derived(whole(file.diff))}
    <p class="file">
      <code>{visibly(file.path)}</code>{#if what}<span>{what}</span>{/if}
    </p>
    {#if file.diff}<div class="changes" {@attach showDiff(file.diff)}></div>{/if}
  {/each}
  <div class="buttons">
    <!-- In a form, a button without a type would send that too, and ask for another plan. -->
    <button type="button" class="yes" aria-disabled={busy} onclick={onYes}>{busy ? 'Working…' : yes}</button>
    <button type="button" onclick={onNo}>Leave it as it is</button>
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

  .file {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 2px 12px;
  }

  .file span {
    color: var(--flab-text-quiet);
    font-size: var(--flab-type-size-small);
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
