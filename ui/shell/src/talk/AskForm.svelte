<script lang="ts">
import type { Agent, OpenRequest } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import { chosenKeys } from '../keys.svelte.ts'
import { chordOf } from '../keys.ts'
import { exactly } from '../visibly.ts'
import { agentIn } from './asks.ts'
import { formOf, keptOf, type Value, valuesOf } from './form.ts'
import type { Answer } from './source.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  id: string
  request: OpenRequest
  agents: readonly Agent[] | undefined
  /** The name of the engine that the person talks to. */
  engine: string
  steady: Steady
  sent: boolean
  problem: string | undefined
  /** What was written before, as JSON. */
  kept: string
  onKeep(json: string): void
  onAnswer(answer: Answer): void
}

const { id, request, agents, engine, steady, sent, problem, kept, onKeep, onAnswer }: Props = $props()

const begun = (words: string) => words.charAt(0).toUpperCase() + words.slice(1)
const form = $derived(formOf(request.request))
/** Other words than the choices of a single question are for the field below. */
const shown = $derived(form.fields.filter(({ name }) => name !== form.own))
const locked = $derived(sent || !steady.ready)
const given = $state<Record<string, Value>>(untrack(() => keptOf(kept)))
let mistake = $state<string>()

function set(name: string, value: Value) {
  given[name] = value
  mistake = undefined
  onKeep(JSON.stringify(given))
}

function tick(name: string, first: Value, value: string, isTicked: boolean) {
  const now = (given[name] ?? first) as string[]
  set(name, isTicked ? [...now, value] : now.filter((one) => one !== value))
}

let element = $state<HTMLFormElement>()
/** Which field the keyboard is in. Its choices have the keys, and those of the first one until then. */
let fieldAt = $state<string>()
const withKeys = $derived.by(() => {
  const withChoices = shown.filter(({ choices }) => choices.length > 0)
  return request.only_skip
    ? undefined
    : (withChoices.find(({ name }) => name === fieldAt) ?? withChoices[0])
})
/** The keys of a choice, unless the person gave them to something else. */
function keysOf(at: number) {
  const chord = `Alt+${at + 1}`
  return at < 9 && !Object.values(chosenKeys.now.keys).includes(chord) ? chord : undefined
}
/** Chooses, and goes there, so that `Enter` answers. The choice itself can still be another one. */
function chooseWithKeys(event: KeyboardEvent) {
  if (!withKeys || event.defaultPrevented || event.repeat) return
  const chord = chordOf(event)
  const at = withKeys.choices.findIndex((_, index) => keysOf(index) === chord)
  const choice = withKeys.choices[at]
  if (!choice || !element || document.querySelector('dialog[open]')) return
  // Two conversations can be side by side. Who is in none of them means the only question there is.
  const { activeElement } = document
  const isHere = element.closest('.strip')?.contains(activeElement) ?? false
  const isOnly = document.querySelectorAll('form[data-asks]').length === 1
  if (!isHere && !(activeElement === document.body && isOnly)) return
  event.preventDefault()
  if (sent || !steady.allows(event)) return
  const { name, type, first } = withKeys
  if (type === 'one') set(name, choice.value)
  else {
    const now = (given[name] ?? first) as string[]
    tick(name, first, choice.value, !now.includes(choice.value))
  }
  element
    .querySelectorAll<HTMLInputElement>(`[id="${id}-${shown.indexOf(withKeys)}"] input`)
    [at]?.focus()
}

function answer(event: Event) {
  event.preventDefault()
  if (sent || !steady.allows(event)) return
  const made = valuesOf(form.fields, given)
  if (made.values) return onAnswer({ values: made.values })
  const at = shown.findIndex(({ name }) => name === made.name)
  const isWhole = shown[at]?.type === 'integer'
  mistake = made.missing
    ? `“${exactly(made.missing)}” needs an answer.`
    : `“${exactly(made.wrong ?? '')}” needs a ${isWhole ? 'whole ' : ''}number.`
  document.querySelector<HTMLElement>(`[id="${id}-${at}"], [id="${id}-${at}"] input`)?.focus()
}
</script>

<svelte:window onkeydown={chooseWithKeys} />

<form
  bind:this={element}
  data-asks
  aria-labelledby="{id}-title"
  onsubmit={(event) => event.preventDefault()} novalidate>
  <h3 id="{id}-title" tabindex="-1">
    <b>{begun(agentIn(agents, request.agent, engine))} asks:</b>
    <span class="message">{form.message ? exactly(form.message) : ''}</span>
  </h3>
  {#if request.only_skip}
    <p class="small">
      It has a field that this version of Flab doesn’t know, so you can only skip it.
    </p>
  {:else}
    {#each shown as { name, title, about, type, choices, limits, first, ownOf }, index (name)}
      {const value = $derived(given[name] ?? first)}
      {const field = $derived(`${id}-${index}`)}
      {const hint = $derived([about && about !== form.message && exactly(about), limits]
        .filter(Boolean)
        .join('. '))}
      {const isOnly = $derived(form.only?.name === name && form.message !== '')}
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
        {#if about}<p id="{field}-hint" class="quiet">{exactly(about)}</p>{/if}
      {:else if choices.length > 0}
        <fieldset
          id={field}
          aria-describedby="{field}-hint"
          onfocusin={() => {
            fieldAt = name
          }}
        >
          <legend class={{ hidden: isOnly }}>{exactly(title)}</legend>
          {#each choices as choice, at (at)}
            {const keys = $derived(withKeys?.name === name ? keysOf(at) : undefined)}
            <label class="tick">
              <input
                type={type === 'one' ? 'radio' : 'checkbox'}
                name={field}
                aria-keyshortcuts={keys}
                checked={Array.isArray(value) ? value.includes(choice.value) : value === choice.value}
                onchange={(event) =>
                  type === 'one'
                    ? set(name, choice.value)
                    : tick(name, first, choice.value, event.currentTarget.checked)}
              >
              <span>
                {exactly(choice.title)}
                {#if choice.sends}
                  <span class="quiet">sends “{exactly(choice.sends)}”</span>
                {/if}
                {#if choice.about}<small class="quiet">{exactly(choice.about)}</small>{/if}
              </span>
              {#if keys}<kbd class="quiet" aria-hidden="true">{keys}</kbd>{/if}
            </label>
          {/each}
        </fieldset>
        {#if hint}<p id="{field}-hint" class="quiet">{hint}</p>{/if}
      {:else}
        <label for={field} class={{ hidden: isOnly || ownOf }}>{exactly(title)}</label>
        <textarea
          id={field}
          rows="1"
          inputmode={type === 'text' ? 'text' : 'decimal'}
          autocomplete="off"
          placeholder={ownOf && 'Or in your own words'}
          value={String(value)}
          aria-describedby="{field}-hint"
          oninput={(event) => set(name, event.currentTarget.value)}
        ></textarea>
        {#if hint}<p id="{field}-hint" class="quiet">{hint}</p>{/if}
      {/if}
    {/each}
  {/if}
  {#if mistake ?? problem}<p class="problem" role="alert">{mistake ?? problem}</p>{/if}
  <div class="buttons">
    {#if !request.only_skip}
      <!-- The press itself says when it was, and the event of the form doesn’t. -->
      <button type="submit" class="main" aria-disabled={locked} onclick={answer}>
        {shown.length > 1 ? 'Send the answers' : 'Answer'}
      </button>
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
  {#if sent}<p class="quiet" role="status">Your answer is on its way.</p>{/if}
</form>

<style>
  form {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    font-size: 13.5px;
  }

  h3 {
    margin: 0;
    font: inherit;
    overflow-wrap: anywhere;
  }

  h3:focus {
    outline: none;
  }

  b {
    font-weight: 600;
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
    margin-top: 4px;
    padding: 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    padding: 5px 10px;
    border-radius: 9px;
    font-weight: 400;
    cursor: pointer;
  }

  .tick:hover {
    background: var(--flab-quiet);
  }

  .tick:has(:checked) {
    background: var(--flab-selected-fill);
  }

  .tick span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .tick:has(small) {
    align-items: start;
    padding-block: 7px;
  }

  .tick:has(small) input {
    margin-top: 2px;
  }

  kbd {
    flex: none;
    margin-left: auto;
    font: inherit;
    font-size: 12px;
  }

  @media (pointer: coarse) {
    kbd {
      display: none;
    }
  }

  small {
    display: block;
    font-size: 12.5px;
  }

  .hidden {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  input {
    flex: none;
    width: 15px;
    height: 15px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  textarea {
    width: 100%;
    min-height: 36px;
    max-height: 30vh;
    padding: 7px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: 10px;
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    field-sizing: content;
    resize: none;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }

  button {
    min-height: 36px;
    padding: 7px 14px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  @media (pointer: coarse), (width < 760px) {
    button,
    .tick,
    textarea {
      min-height: 44px;
    }

    /* Smaller, and a phone makes the whole page larger when somebody writes. */
    textarea {
      font-size: 16px;
    }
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
