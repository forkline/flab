<script lang="ts">
import { diff } from '@forkline/flab-tool/diff'
import { type ActionValues, opensCommands } from '@forkline/flab-tool/protocol'
import type { CommandQuestion } from './api.ts'
import Words from './form/Words.svelte'
import { steadyIn } from './talk/steady.svelte.ts'
import { inFull, quoted, visibly } from './visibly.ts'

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
  /** In a preview, each time has a yes of its own. This one is for the command. */
  isPreview?: boolean
  /** `later` keeps the tool waiting. */
  answer(answer: 'yes' | 'no' | 'later'): void
}

const {
  title,
  question,
  values,
  isConnection = false,
  isAgents = false,
  isPreview = false,
  answer,
}: Props = $props()

const name = $derived(isConnection ? visibly(title) : question.command)

const files = $derived(Object.entries(question.files))
const changed = $derived(question.changes !== null)
/** A connector in TypeScript, or a program that asks Flab. */
const says = $derived(question.says ?? [])
/** Not locked in, so it can do whatever the person can. */
const program = $derived(!question.code)
/** Only a connector that can do no more than read one server comes without its files. */
const readsOnly = $derived(!program && files.length === 0)
/** A locked connector without programs starts nothing on the computer. */
const starts = $derived(program || question.text !== '')

let dialog = $state<HTMLDialogElement>()
let chosen: 'yes' | 'no' | 'later' = 'later'

const steady = steadyIn(() => dialog)

function choose(event: Event, answer: 'yes' | 'no') {
  if (answer === 'yes' && !steady.allows(event)) return
  chosen = answer
  dialog?.close()
}

function show(element: HTMLDialogElement) {
  element.showModal()
  // Pressing Enter by accident must not allow it.
  element.querySelector<HTMLElement>('.no')?.focus()
}

function showChanges(place: HTMLElement) {
  const block = diff(place, { label: 'What changed' })
  // It keeps line breaks and tabs, so this is still a diff.
  block.show(visibly(question.changes ?? ''))
  return () => block.remove()
}

function onkeydown(event: KeyboardEvent) {
  if (!opensCommands(event)) return
  event.preventDefault()
  event.stopPropagation()
}
</script>

{#snippet details()}
    <dl>
      {#if question.values.length > 0}
        <dt>The tool chooses</dt>
        <dd>
          {#each question.values as name (name)}
            <div><code>{`{${name}}`}</code>, this time <code class="value">{inFull(String(values[name] ?? ''))}</code></div>
          {/each}
          {isPreview
            ? 'The preview asks each time. Once you keep the tool, any other value is allowed too.'
            : 'Any other value is allowed too.'}
        </dd>
      {/if}
      {#if question.also?.length}
        <dt>Settings</dt>
        <dd>{#each question.also as one (one)}<div>{visibly(one)}</div>{/each}</dd>
      {/if}
      <dt>{isConnection ? 'Comes from' : 'Folder of the tool'}</dt>
      <dd><code>{visibly(question.folder)}</code></dd>
      {#if starts}
        <dt>Runs in</dt>
        <dd>
          A new, empty folder{files.length > 0 ? ' with copies of the files below' : ''}. Flab removes
          it afterwards.
        </dd>
      {/if}
      {#if question.environment.length > 0}
        <dt>Gets from Flab’s environment</dt>
        <dd><code>{question.environment.join(', ')}</code></dd>
      {/if}
      {#if !starts}
        <!-- Nothing to say about an end. -->
      {:else if question.follows}
        <dt>Ends</dt>
        <dd>
          Not by itself. Flab ends it when you close the tool, select something else or press “Stop”.
        </dd>
      {:else}
        <dt>Ends after</dt>
        <dd>{question.seconds} seconds, or {question.megabytes} MB of output</dd>
      {/if}
    </dl>

    {#each files as [name, text] (name)}
      {#if changed}
        <details>
          <summary>All of <code>{visibly(name)}</code></summary>
          <pre>{inFull(text)}</pre>
        </details>
      {:else}
        <h3><code>{visibly(name)}</code></h3>
        <pre>{inFull(text)}</pre>
      {/if}
    {/each}
{/snippet}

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
    {changed ? `“${name}” has changed. Allow it again?` : `Allow “${name}”?`}
  </h2>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
  <section class="all" aria-label="The command" tabindex="0">
    <p id="command-about">
      {#if !program}
        Flab uses it while you look at its {isAgents ? 'agents' : 'tickets'}.
      {:else}
        {#if isConnection}
          Flab gets the tickets of this connection with the command below. It runs on your computer
          while you look at them.
        {:else}
          The tool {quoted(title)} wants to run this on your computer.
        {/if}
        Flab has no sandbox, so it can do whatever you can: read and change your files, use your
        sign-ins, and send things away.
      {/if}
    </p>
    {#if says.length > 0}
      <ul>
        {#each says as one (one)}
          <li><Words text={one} /></li>
        {/each}
      </ul>
    {/if}

    {#if changed}
      <h3>What changed since you allowed it</h3>
      <div class="changes" {@attach showChanges}></div>
      <h3>{program ? 'The command now' : 'What it is now'}</h3>
    {/if}
    {#if program}<pre>{inFull(question.text)}</pre>{/if}

    {#if isConnection && !program && !changed}
      <!-- What it may do is above. This is how, for who wants to read all of it. -->
      <details>
        <summary>Details</summary>
        {@render details()}
      </details>
    {:else}
      {@render details()}
    {/if}
  </section>

  <p class="small quiet">
    {#if readsOnly}
      Flab asks again when the token’s file, its server or what the connector may do changes.
    {:else if !program}
      Flab asks again when the connector, one of its files or a setting changes.
    {:else if says.length > 0}
      Flab asks again when the command, one of its files or a setting changes.
    {:else}
      Flab asks again when the command{files.length > 0 ? ' or one of its files' : ''} changes.
    {/if}
  </p>
  <div class="buttons">
    <button class="no" onclick={(event) => choose(event, 'no')}>Don’t allow</button>
    <button class="yes" aria-disabled={!steady.ready} onclick={(event) => choose(event, 'yes')}>Allow</button>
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

  h2,
  p,
  dd {
    overflow: clip;
    overflow-wrap: anywhere;
  }

  h3 {
    margin-top: 16px;
    font-size: inherit;
  }

  ul {
    margin: 10px 0 0;
    padding-left: 20px;
    overflow-wrap: anywhere;
    list-style: disc;
  }

  /* One box, whatever is in it. */
  .value {
    display: inline-block;
    max-width: 100%;
    padding: 0 6px;
    overflow: clip;
    border-radius: 4px;
    background: var(--flab-code);
    unicode-bidi: isolate;
    vertical-align: top;
    white-space: pre-wrap;
  }

  pre {
    margin: 10px 0 0;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  code,
  pre {
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
  }

  .changes {
    display: flex;
    max-height: min(320px, 45vh);
    margin-top: 10px;
  }

  .changes > :global(.flab-block) {
    flex: 1;
    min-height: 0;
  }

  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 16px;
    margin-top: 14px;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    min-width: 0;
    margin: 0;
  }

  summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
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

  @media (max-width: 760px) {
    dl {
      grid-template-columns: 1fr;
      gap: 0;
    }

    dd {
      margin-bottom: 8px;
    }
  }
</style>
