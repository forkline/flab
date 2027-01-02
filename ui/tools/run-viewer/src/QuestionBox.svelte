<script lang="ts">
import {
  type ActionResult,
  type ContextEntry,
  type FileWarning,
  type Question,
  type RunStage,
  setPrinted,
  type Visit,
} from '@forkline/flab-tool'
import { whereTo, word } from './format.ts'

interface Props {
  question: Question
  /** The stage that asks. */
  stage: RunStage | undefined
  visits: Visit[]
  warning: FileWarning[]
  context: ContextEntry[]
  answer(answer: string, message: string | undefined): Promise<ActionResult>
  /** What is typed for the next worker. It is kept outside, because this goes with its question. */
  message: string
  onMessage(text: string): void
  /** Where a press on an address in the output of a check leads. */
  onOpen(address: string): void
}

const { question, stage, visits, warning, context, answer, message, onMessage, onOpen }: Props = $props()

let sending = $state<string>()
let result = $state<string>()

const title = $derived(
  question.about === 'stage'
    ? `${word(question.stage)} waits for you`
    : question.about === 'trouble'
      ? 'Something went wrong, and Flab needs to know how to go on'
      : 'The run reached a limit',
)
const hint = $derived(question.about === 'stage' ? whereTo(stage, visits) : undefined)

const SHOWN = 3
const warningText = $derived.by(() => {
  if (warning.length === 0) return ''
  const shown = warning.slice(0, SHOWN)
  const parts = shown.map((file) => {
    const kind = file.binary ? 'binary' : 'large'
    const size = file.size !== null ? sizeWords(file.size) : 'unknown size'
    return `${file.name} (${kind}: ${size})`
  })
  const more = warning.length - SHOWN
  if (more > 0) parts.push(`and ${more} more`)
  return `Warning: the result has ${parts.join(', ')}`
})

function sizeWords(bytes: number): string {
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`
  if (bytes >= 1_000) return `${Math.round(bytes / 1_000)} KB`
  return `${bytes} bytes`
}

async function send(option: string) {
  if (sending !== undefined) return
  sending = option
  result = undefined
  const sent = message
  const got = await answer(option, sent.trim() || undefined)
  // It reached the worker. One that was typed since is for later.
  if (got.result === 'done' && message === sent) onMessage('')
  sending = undefined
  result = {
    done: `Answered with “${word(option)}”. The run goes on.`,
    refused: got.result === 'refused' ? `That didn’t count. ${got.reason}` : '',
    // Only a work item can be out of date.
    outdated: '',
    declined: '',
    unknown:
      'Flab didn’t answer, so nobody knows whether this arrived. You can press again: a question takes only one answer.',
  }[got.result]
}
</script>

<section aria-labelledby="question">
  <h2 id="question">{title}</h2>
  <p class="text">{question.text}</p>
  {#each context as entry (entry.stage)}
    <div class="context">
      <p class="context-heading">Last time `{entry.stage}`:</p>
      {#if entry.said}
        <p>
          It said{entry.said.shortened ? ' (shortened)' : ''}
        </p>
        <pre class="context-text">{entry.said.text}</pre>
        {#if entry.said.shortened && entry.said.full_at}
          <p class="small quiet">The whole text is at {entry.said.full_at}</p>
        {/if}
      {/if}
      {#each entry.failed_checks as check (check.name)}
        <p>
          Check `{check.name}` failed{check.output.shortened ? ' (shortened)' : ''}
        </p>
        <!-- A shortened one is the end of it, so an address at its start may be a part of one. -->
        <pre
          class="context-text"
          {@attach (pre) => setPrinted(pre, check.output.text, onOpen, { start: check.output.shortened })}
        ></pre>
        {#if check.output.shortened && check.output.full_at}
          <p class="small quiet">The whole output is at {check.output.full_at}</p>
        {/if}
      {/each}
    </div>
  {/each}
  {#if warningText}
    <p class="warning">{warningText}</p>
  {/if}
  <label for="message">Message for the next worker, if you like</label>
  <textarea
    id="message"
    rows="1"
    value={message}
    oninput={(event) => onMessage(event.currentTarget.value)}
  ></textarea>
  <div>
    {#each question.options as option, index (option)}
      <button
        class={{ main: index === 0 }}
        aria-disabled={sending !== undefined}
        onclick={() => send(option)}
      >
        {sending === option ? 'Sending…' : word(option)}
      </button>
    {/each}
  </div>
  {#if hint}
    <p class="small">{hint}</p>
  {/if}
  <p role="status">{result}</p>
</section>

<style>
  section {
    display: grid;
    flex: none;
    gap: 8px;
    padding: 14px 18px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  h2 {
    font-size: 1em;
    font-weight: 600;
  }

  .text {
    color: var(--flab-text);
    font-size: 1.1em;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  .warning {
    font-size: var(--flab-type-size-small);
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .context {
    display: grid;
    gap: 4px;
    min-width: 0;
    font-size: var(--flab-type-size-small);
    overflow-wrap: anywhere;
  }

  .context-heading {
    font-weight: 600;
  }

  .context-text {
    margin: 0;
    padding: 8px 12px;
    background: var(--flab-panel);
    border-radius: var(--flab-shape-item);
    color: var(--flab-text);
    overflow: auto;
    max-height: 12em;
    white-space: pre-wrap;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  label {
    font-size: var(--flab-type-size-small);
  }

  textarea {
    width: 100%;
    padding: 8px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: var(--flab-text);
    font: inherit;
    resize: vertical;
  }

  div {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  button {
    background: var(--flab-panel);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  [role='status']:empty {
    display: none;
  }
</style>
