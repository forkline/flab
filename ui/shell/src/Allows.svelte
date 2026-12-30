<script lang="ts">
/** What a person says yes to, in the question and in the form of a connection. */
import { diff } from '@forkline/flab-tool/diff'
import type { ActionValues } from '@forkline/flab-tool/protocol'
import type { CommandQuestion } from './api.ts'
import Words from './form/Words.svelte'
import { inFull, quoted, visibly } from './visibly.ts'

interface Props {
  /** Of its first paragraph. */
  id: string
  /** Of the tool, or of the connection. */
  title: string
  question: CommandQuestion
  /** What the tool chose this time. */
  values?: ActionValues
  /** It's how a connection gets its tickets. */
  isConnection?: boolean
  /** The connection gives agents that work elsewhere, and no tickets. */
  isAgents?: boolean
  /** The details open with a press, whatever it is. */
  folded?: boolean
}

const {
  id,
  title,
  question,
  values = {},
  isConnection = false,
  isAgents = false,
  folded = false,
}: Props = $props()

const files = $derived(Object.entries(question.files))
const changed = $derived(question.changes !== null)
/** A connector in TypeScript, or a program that asks Flab. */
const says = $derived(question.says ?? [])
/** Not locked in, so it can do whatever the person can. */
const program = $derived(!question.code)
const others = $derived(question.others ?? [])
/** A locked connector without programs starts nothing on the computer. */
const starts = $derived(program || question.text !== '')

function showChanges(place: HTMLElement) {
  const block = diff(place, { label: 'What changed' })
  // It keeps line breaks and tabs, so this is still a diff.
  block.show(visibly(question.changes ?? ''))
  return () => block.remove()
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
        Any other value is allowed too.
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

<p {id}>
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
{#if others.length > 0}
  <p>Your yes is also for {others.length === 1 ? 'its other command' : 'its other commands'}:</p>
  <!-- One line for each, whatever a tool wrote into them. -->
  {#each others as one, at (at)}<pre class="other">{inFull(one)}</pre>{/each}
{/if}

{#if folded || (!changed && (!isConnection || !program))}
  <!-- What it may do is above. This is how, for who wants to read all of it. -->
  <details>
    <summary>Details</summary>
    {@render details()}
  </details>
{:else}
  {@render details()}
{/if}

<style>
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

  .other {
    margin-top: 4px;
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
