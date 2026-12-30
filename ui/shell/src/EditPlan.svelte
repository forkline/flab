<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import type { Snippet } from 'svelte'
import type { EditPlan } from './api.ts'
import { inFull, visibly } from './visibly.ts'

interface Props {
  title: string
  /** What the button that does it says. */
  yes: string
  /** What the person should know besides the files. */
  about?: string | undefined
  /** Where the person can take it back. */
  back?: string
  plan: EditPlan
  /** It's another plan than the one that they just agreed to. */
  isNew: boolean
  /** Does it. Gives back why it didn't happen, if there is something to say. */
  onAgree(plan: EditPlan): Promise<string | undefined>
  onClose(): void
  /** What else to know, above what changes. */
  children?: Snippet
}

const {
  title,
  yes,
  about,
  back = 'You can take it back in the history of the tool.',
  plan,
  isNew,
  onAgree,
  onClose,
  children,
}: Props = $props()

let dialog = $state<HTMLDialogElement>()
let busy = $state(false)
let problem = $state<string>()

/** A copy can have many files, and their folders say enough. */
const most = 12
const words = { new: 'New', changed: 'Changed', removed: 'Removed' }
const more = $derived(plan.files.length - most)

function show(element: HTMLDialogElement) {
  element.showModal()
  element.querySelector<HTMLElement>('.no')?.focus()
}

async function agree() {
  if (busy) return
  busy = true
  problem = undefined
  problem = await onAgree(plan).catch((error) => String(error))
  busy = false
}

function showDiff(place: HTMLElement) {
  const block = diff(place, { label: 'What changes' })
  block.show(visibly(plan.diff))
  return () => block.remove()
}
</script>

<dialog
  bind:this={dialog}
  {@attach show}
  aria-labelledby="plan-title"
  closedby="any"
  onclose={onClose}
>
  <h2 id="plan-title" class="panel-title">{title}</h2>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
  <section class="all" aria-label="What Flab will do" tabindex="0">
    {#if isNew}
      <p class="note" role="status">Something changed meanwhile, so nothing happened. This is what Flab would do now.</p>
    {/if}
    {#if about}<p>{about}</p>{/if}
    {@render children?.()}
    {#if plan.lost.length > 0}
      <div class="note">
        <p>These comments would not be in the file any more:</p>
        <pre>{visibly(plan.lost.join('\n'))}</pre>
      </div>
    {/if}
    <p>
      In your Flab repository <code>{visibly(plan.folder)}</code>:
    </p>
    <ul>
      {#each plan.files.slice(0, most) as { path, what } (path)}
        <li><span class="quiet">{words[what]}</span> <code>{visibly(path)}</code></li>
      {/each}
      {#if more > 0}<li class="quiet">And {more} more files in the same folder.</li>{/if}
    </ul>
    {#if plan.diff}<div class="changes" {@attach showDiff}></div>{/if}
    {#if plan.stays.length > 0}
      <p>
        This stays in the folder, because Git doesn’t keep it:
        <code>{visibly(plan.stays.join(', '))}</code>
      </p>
    {/if}
    {#if plan.first.length > 0}
      <p>
        You changed {plan.first.length === 1 ? 'this file' : 'these files'} by hand and didn’t commit
        that yet: <code>{visibly(plan.first.join(', '))}</code>. Flab commits that first, so you can go
        back to it.
      </p>
    {/if}
    <p>Flab makes {plan.commits.length === 1 ? 'one commit' : 'two commits'} on your current branch, with only these files:</p>
    <ol>
      {#each plan.commits as message (message)}<li><code>{visibly(message)}</code></li>{/each}
    </ol>
    {#each plan.notes as note (note)}<p>{note}</p>{/each}
    <p class="quiet">Flab pushes nothing. {back}</p>
  </section>
  {#if plan.runs?.length}
    <div class="note runs">
      <p>“{yes}” is also your yes to what it runs on your computer, where it can do whatever you can:</p>
      {#each plan.runs as command, at (at)}<pre>{inFull(command)}</pre>{/each}
      <p>It is for all commands of this tool, also when they change. You take it back in Tools.</p>
    </div>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
  <div class="buttons">
    <button class="no" onclick={() => dialog?.close()}>Leave it as it is</button>
    <button class="yes" aria-disabled={busy} onclick={agree}>{busy ? 'Working…' : yes}</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(720px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  .all {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr);
    align-content: start;
    gap: 12px;
    min-height: 0;
    margin: 8px -20px 0;
    padding: 0 20px 4px;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  code,
  pre {
    margin: 0;
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  ol {
    padding-left: 22px;
    list-style: decimal;
  }

  .changes {
    display: flex;
    max-height: min(340px, 45vh);
  }

  .changes > :global(.flab-block) {
    flex: 1;
    min-height: 0;
  }

  /* Beside the button, whatever is above. */
  .runs {
    max-height: 30vh;
    margin-top: 10px;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  .note {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .all + .note {
    margin-top: 10px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 14px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
