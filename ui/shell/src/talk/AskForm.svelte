<script lang="ts">
import type { Agent, OpenRequest } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import { exactly } from '../visibly.ts'
import { agentIn } from './asks.ts'
import { formOf, type Value, valuesOf } from './form.ts'
import type { Answer } from './source.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  id: string
  request: OpenRequest
  agents: readonly Agent[] | undefined
  steady: Steady
  sent: boolean
  problem: string | undefined
  /** What was written before, as JSON. */
  kept: string
  onKeep(json: string): void
  onAnswer(answer: Answer): void
}

const { id, request, agents, steady, sent, problem, kept, onKeep, onAnswer }: Props = $props()

const form = $derived(formOf(request.request))
const locked = $derived(sent || !steady.ready)
const given = $state<Record<string, Value>>(untrack(read))
let mistake = $state<string>()

function read(): Record<string, Value> {
  try {
    return JSON.parse(kept || '{}')
  } catch {
    return {}
  }
}

function set(name: string, value: Value) {
  given[name] = value
  mistake = undefined
  onKeep(JSON.stringify(given))
}

function tick(name: string, first: Value, value: string, isTicked: boolean) {
  const now = (given[name] ?? first) as string[]
  set(name, isTicked ? [...now, value] : now.filter((one) => one !== value))
}

function answer(event: Event) {
  event.preventDefault()
  if (sent || !steady.allows(event)) return
  const made = valuesOf(form.fields, given)
  if (made.values) return onAnswer({ values: made.values })
  const at = form.fields.findIndex(({ name }) => name === made.name)
  const isWhole = form.fields[at]?.type === 'integer'
  mistake = made.missing
    ? `“${exactly(made.missing)}” needs an answer.`
    : `“${exactly(made.wrong ?? '')}” needs a ${isWhole ? 'whole ' : ''}number.`
  document.querySelector<HTMLElement>(`[id="${id}-${at}"], [id="${id}-${at}"] input`)?.focus()
}
</script>

<form aria-labelledby="{id}-title" onsubmit={(event) => event.preventDefault()} novalidate>
  <h3 id="{id}-title" tabindex="-1">{agentIn(agents, request.agent)} has a question</h3>
  {#if form.message}<p class="message">{exactly(form.message)}</p>{/if}
  {#if request.only_skip}
    <p class="small">
      It has a field that this version of Flab doesn’t know, so you can only skip it.
    </p>
  {:else}
    {#each form.fields as { name, title, about, type, choices, isRequired, limits, first }, index (name)}
      {const value = $derived(given[name] ?? first)}
      {const field = $derived(`${id}-${index}`)}
      {const hint = $derived([about && exactly(about), limits, !isRequired && 'You can leave it out']
        .filter(Boolean)
        .join('. '))}
      {#if type === 'yes-no'}
        <label class="tick">
          <input
            id={field}
            type="checkbox"
            checked={value === true}
            aria-describedby="{field}-hint"
            onchange={(event) => set(name, event.currentTarget.checked)}
          >
          <span>{exactly(title)}</span>
        </label>
        {#if about}<p id="{field}-hint" class="small quiet">{exactly(about)}</p>{/if}
      {:else if choices.length > 0}
        <fieldset id={field} aria-describedby="{field}-hint">
          <legend>{exactly(title)}</legend>
          {#each choices as choice, at (at)}
            <label class="tick">
              <input
                type={type === 'one' ? 'radio' : 'checkbox'}
                name={field}
                checked={Array.isArray(value) ? value.includes(choice.value) : value === choice.value}
                onchange={(event) =>
                  type === 'one'
                    ? set(name, choice.value)
                    : tick(name, first, choice.value, event.currentTarget.checked)}
              >
              <span>
                {exactly(choice.title)}
                {#if choice.title !== choice.value}
                  <span class="quiet">sends “{exactly(choice.value)}”</span>
                {/if}
              </span>
            </label>
          {/each}
        </fieldset>
        {#if hint}<p id="{field}-hint" class="small quiet">{hint}</p>{/if}
      {:else}
        <label for={field}>{exactly(title)}</label>
        <textarea
          id={field}
          rows="1"
          inputmode={type === 'text' ? 'text' : 'decimal'}
          autocomplete="off"
          value={String(value)}
          aria-describedby="{field}-hint"
          oninput={(event) => set(name, event.currentTarget.value)}
        ></textarea>
        {#if hint}<p id="{field}-hint" class="small quiet">{hint}</p>{/if}
      {/if}
    {/each}
  {/if}
  <p class="small quiet">
    The engine asks this, and not Flab. A model reads your answer, so don’t enter passwords or keys.
  </p>
  {#if mistake ?? problem}<p class="problem" role="alert">{mistake ?? problem}</p>{/if}
  <div class="buttons">
    {#if !request.only_skip}
      <!-- The press itself says when it was, and the event of the form doesn’t. -->
      <button type="submit" aria-disabled={locked} onclick={answer}>Send these answers</button>
    {/if}
    <button
      type="button"
      aria-disabled={locked}
      onclick={(event) => {
        if (!sent && steady.allows(event)) onAnswer({ values: null })
      }}
    >
      Skip
    </button>
  </div>
  {#if sent}<p class="small" role="status">Your answer is on its way.</p>{/if}
</form>

<style>
  form {
    display: grid;
    gap: 6px;
    min-width: 0;
  }

  h3 {
    margin: 0;
    font: inherit;
    font-weight: 650;
    overflow-wrap: anywhere;
  }

  h3:focus {
    outline: none;
  }

  p {
    overflow-wrap: anywhere;
  }

  .message {
    white-space: pre-wrap;
  }

  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend,
  form > label {
    margin-top: 6px;
    padding: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    font-weight: 400;
  }

  .tick span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  textarea {
    width: 100%;
    min-height: 44px;
    max-height: 30vh;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    font-size: max(16px, var(--flab-type-size));
    field-sizing: content;
    resize: none;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
