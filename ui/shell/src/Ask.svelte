<script lang="ts" module>
import type { More } from './host.ts'

/** Something that a person has to agree to first. */
export interface Asking {
  title: string
  text: string
  /** Shown in full and as it is, such as an address. */
  exactly?: string
  more?: More | undefined
  /** The words on the button that does it. Without them, there is only a way back. */
  yes?: string
  /** Done in the press on that button itself, such as opening a window. */
  press?: () => void
  no: string
  answer(agreed: boolean): void
}
</script>

<script lang="ts">
import { modal } from './hands.ts'
import { steadyIn } from './talk/steady.svelte.ts'
import Values from './Values.svelte'
import { inFull } from './visibly.ts'

const { title, text, exactly, more, yes, press, no, answer }: Asking = $props()

let dialog = $state<HTMLDialogElement>()
let agreed = false
const steady = steadyIn(() => dialog)

function agree(event: Event) {
  if (!steady.allows(event)) return
  agreed = true
  press?.()
  dialog?.close()
}

function show(element: HTMLDialogElement) {
  const back = modal(element)
  // Pressing Enter by accident must not do it.
  element.querySelector<HTMLElement>('.no')?.focus()
  return back
}
</script>

<dialog
  bind:this={dialog}
  {@attach show}
  aria-labelledby="ask-title"
  aria-describedby="ask-text"
  closedby="any"
  onclose={() => answer(agreed)}
>
  <h2 id="ask-title" class="panel-title">{title}</h2>
  <p id="ask-text">{text}</p>
  {#if exactly !== undefined}
    <pre>{inFull(exactly)}</pre>
  {/if}
  {#if more}
    <p>{more.label}</p>
    {#if more.text !== undefined}<pre>{inFull(more.text)}</pre>{/if}
    {#if more.values}<Values values={more.values} />{/if}
  {/if}
  <div>
    <button class="no" onclick={() => dialog?.close()}>{no}</button>
    {#if yes}
      <button class="yes" aria-disabled={!steady.ready} onclick={agree}>{yes}</button>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(520px, 100vw - 24px);
    padding: 20px;
  }

  /* A tool chose some of the words, and one of them can be longer than the line. */
  h2,
  p {
    overflow: clip;
    overflow-wrap: anywhere;
  }

  p {
    margin-top: 8px;
  }

  pre {
    max-height: 40vh;
    margin: 12px 0 0;
    padding: 10px 12px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  div {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 18px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>
