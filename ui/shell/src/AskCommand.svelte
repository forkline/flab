<script lang="ts">
import type { ActionValues } from '@forkline/flab-tool/protocol'
import Allows from './Allows.svelte'
import type { CommandQuestion } from './api.ts'
import { modal } from './hands.ts'
import { chosenKeys } from './keys.svelte.ts'
import ToRead from './ToRead.svelte'
import { steadyIn } from './talk/steady.svelte.ts'
import { ToEnd } from './to-end.svelte.ts'
import { quoted } from './visibly.ts'

interface Props {
  /** Of the tool, or of the connection. */
  title: string
  question: CommandQuestion
  /** What the tool chose this time. */
  values: ActionValues
  /** It's how a connection gets its tickets. */
  isConnection?: boolean
  /** The connection gives agents that work elsewhere, and no tickets. */
  isAgents?: boolean
  /** `later` keeps the tool waiting. */
  answer(answer: 'yes' | 'no' | 'later'): void
}

const {
  title,
  question,
  values,
  isConnection = false,
  isAgents = false,
  answer,
}: Props = $props()

const name = $derived(quoted(isConnection ? title : question.command))

const changed = $derived(question.changes !== null)

let dialog = $state<HTMLDialogElement>()
let chosen: 'yes' | 'no' | 'later' = 'later'

const steady = steadyIn(() => dialog)
const read = new ToEnd()

function choose(event: Event, answer: 'yes' | 'no') {
  if (answer === 'yes' && !(read.seen && steady.allows(event))) return
  chosen = answer
  dialog?.close()
}

function show(element: HTMLDialogElement) {
  const back = modal(element)
  // Pressing Enter by accident must not allow it.
  element.querySelector<HTMLElement>('.no')?.focus()
  return back
}

function onkeydown(event: KeyboardEvent) {
  if (chosenKeys.actionFor(event) !== 'commands') return
  event.preventDefault()
  event.stopPropagation()
}
</script>

<dialog
  bind:this={dialog}
  {@attach show}
  aria-labelledby="command-title"
  aria-describedby="command-about"
  closedby="any"
  {onkeydown}
  onclose={() => answer(chosen)}
>
  <h2 id="command-title" class="panel-title">
    {changed ? `${name} has changed. Allow it again?` : `Allow ${name}?`}
  </h2>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
  <section class="all" aria-label="The command" tabindex="0">
    <Allows id="command-about" {title} {question} {values} {isConnection} {isAgents} />
    {#key question}<div class="end" {@attach read.watch}></div>{/key}
  </section>
  <ToRead {read}>Scroll to its end to allow it</ToRead>

  <p class="small quiet">
    {#if question.counts_for === 'making'}
      Your yes is for all commands of the tools that are made here, also when they change. You take it
      back in Tools.
    {:else if !isConnection}
      Your yes is for all commands of this tool, also when they change. You take it back in Tools.
    {:else}
      Flab asks again only if the connection can get at more, such as another server, token or
      command.
    {/if}
  </p>
  <div class="buttons">
    <button class="no" onclick={(event) => choose(event, 'no')}>Don’t allow</button>
    <button class="yes" aria-disabled={!steady.ready || !read.seen} onclick={(event) => choose(event, 'yes')}>Allow</button>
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
    flex: 1;
    min-height: 0;
    margin: 8px -20px 0;
    padding: 0 20px 4px;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  .end {
    height: 1px;
  }

  h2,
  p {
    overflow: clip;
    overflow-wrap: anywhere;
  }

  .small {
    margin-top: 12px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 12px;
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
