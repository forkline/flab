<script lang="ts">
import type { Product, Work } from '@forkline/flab-tool'
import { readWhen } from '@forkline/flab-tool/when'
import { untrack } from 'svelte'
import { type FlabApi, NoReply, type Understood } from './api.ts'
import { modal } from './hands.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  products: Product[]
  /** The name of the product to start with. */
  product: string | undefined
  /** What was written before and not made, because the person closed this. */
  text: string
  /** The work item that the new one is below. */
  below: Work | undefined
  onMade(work: Work): void
  onClose(): void
}

let { api, products, product, text = $bindable(), below, onMade, onClose }: Props = $props()

/** How long to wait after the last key before Flab reads the line. */
const pause = 150

let dialog = $state<HTMLDialogElement>()
let name = $state(untrack(() => below?.product ?? product ?? ''))
/** What Flab made of a line. It can be of an earlier one, while the next answer is on its way. */
let reading = $state.raw<{ line: string; understood: Understood }>()
let day = $state('')
let time = $state('')
/** The person chose the date, or that there is none. What Flab reads doesn't change it any more. */
let isTheirs = $state(false)
/** The words that they chose this instead of. Other words count again. */
let settled = $state<string>()
let sending = $state(false)
let problem = $state<string>()

const understood = $derived(reading?.understood)
/** The words that say when, unless the person said that they don't. */
const words = $derived(
  understood?.look_again && !(isTheirs && !day) ? understood.date_words : undefined,
)
const wish = $derived(words ? (understood?.text ?? '') : text)
const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
const chosen = $derived.by(() => {
  if (!isTheirs) return understood?.look_again
  if (!day) return undefined
  return time ? `${day}T${time}[${timeZone}]` : day
})
const chosenWords = $derived.by(() => {
  // Without a zone, the browser takes the one of this computer.
  const plain = isTheirs ? chosen?.replace(/\[.*/, '') : chosen
  return readWhen(plain)?.words
})

let timer: ReturnType<typeof setTimeout> | undefined
$effect(() => {
  const line = text
  timer = setTimeout(() => void read(line).catch(() => {}), pause)
  return () => clearTimeout(timer)
})

async function read(line: string) {
  const answer = line.trim() ? await api.readLine(line) : { text: line }
  // The person went on writing.
  if (line !== text) return
  reading = { line, understood: answer }
  if (isTheirs && (!answer.date_words || answer.date_words === settled)) return
  isTheirs = false
  day = answer.look_again?.slice(0, 10) ?? ''
  time = answer.look_again?.slice(11, 16) ?? ''
}

function chose() {
  isTheirs = true
  settled = understood?.date_words
  problem = undefined
}

function removeDate() {
  day = ''
  time = ''
  chose()
}

const complain = (words: string, id: string) => {
  problem = words
  document.getElementById(id)?.focus()
}

async function make(event?: Event) {
  event?.preventDefault()
  if (sending) return
  problem = undefined
  if (!text.trim()) return complain('Say what to do first.', 'new-work-text')
  sending = true
  try {
    if (reading?.line !== text) {
      clearTimeout(timer)
      await read(text)
      // Nobody has seen the date yet. It is there now, and the next press makes the item.
      if (understood?.look_again || understood?.unclear) return
    }
    if (!wish.trim()) return complain('This only says when. Say what to do too.', 'new-work-text')
    if (isTheirs && time && !day) return complain('Choose the day too.', 'new-work-day')
    const result = await api.makeWork({
      text: wish,
      ...(name && { product: name }),
      ...(below && { part_of: below.ref.id }),
      ...(chosen && { look_again: chosen }),
    })
    if (result.result === 'done') {
      text = ''
      onMade(result.work)
      return dialog?.close()
    }
    problem =
      result.result === 'refused'
        ? result.reason
        : 'Flab didn’t answer, so the work item may be there or not. Look at your work before you make it again.'
  } catch (error) {
    problem = error instanceof NoReply ? `${error} What you wrote is still here.` : String(error)
  } finally {
    sending = false
  }
}

function onkeydown(event: KeyboardEvent) {
  if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) void make(event)
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="new-work-title"
  onclose={onClose}
>
  <form onsubmit={make} novalidate>
    <h2 id="new-work-title" class="panel-title">New work item</h2>
    {#if below}
      <p class="below">It goes below “{visibly(below.title)}”.</p>
    {/if}

    <label for="new-work-text">What is to be done?</label>
    <!-- svelte-ignore a11y_autofocus: the first thing to do here is writing -->
    <textarea
      id="new-work-text"
      rows="2"
      autofocus
      bind:value={text}
      oninput={() => (problem = undefined)}
      {onkeydown}
      aria-describedby="new-work-hint"
    ></textarea>
    <p id="new-work-hint" class="small quiet">
      Such as “Fix the rounding tomorrow at 10”. Enter makes it, and Shift+Enter starts a new line.
    </p>

    <fieldset>
      <legend>Look at it again</legend>
      <div class="when">
        <input
          id="new-work-day"
          type="date"
          aria-label="Day"
          max="9999-12-31"
          bind:value={day}
          oninput={chose}
        >
        <input type="time" aria-label="Time, if it matters" bind:value={time} oninput={chose}>
        <button type="button" onclick={removeDate} disabled={!day && !time}>No date</button>
      </div>
    </fieldset>
    <!-- Always there, so that a screen reader says what appears in it. -->
    <div class="read" role="status">
      {#if words && !isTheirs}
        <p>
          Flab reads “{words}” as <strong>{chosenWords}</strong>. The item says “{wish.trim() || '…'}”.
        </p>
      {:else if chosenWords}
        <p>
          <strong>{chosenWords}</strong>.
          {#if words}The item says “{wish.trim() || '…'}”.{/if}
        </p>
      {:else if understood?.unclear && !isTheirs}
        <p class="unclear">
          No date yet: {understood.unclear}. Say it in another way, or choose it here.
        </p>
      {/if}
    </div>

    {#if products.length > 0}
      <label for="new-work-product">Product</label>
      <select id="new-work-product" bind:value={name}>
        <option value="">None yet</option>
        {#each products as one (one.name)}
          <option value={one.name}>{one.name}</option>
        {/each}
      </select>
    {/if}

    {#if problem}
      <p class="problem" role="alert">{problem}</p>
    {/if}

    <div class="buttons">
      <button type="button" onclick={() => dialog?.close()}>Close</button>
      <button type="submit" class="main" aria-disabled={sending}>
        {understood?.unclear && !chosen ? 'Make it without a date' : 'Make the work item'}
      </button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 24px);
    padding: 20px;
  }

  form {
    display: grid;
  }

  .below {
    margin-top: 6px;
    overflow-wrap: anywhere;
  }

  fieldset {
    min-width: 0;
    margin: 16px 0 0;
    padding: 0;
    border: 0;
  }

  label,
  legend {
    margin: 0 0 6px;
    padding: 0;
    font-weight: 600;
  }

  label {
    margin-top: 16px;
  }

  textarea,
  select,
  input {
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  textarea,
  select {
    width: 100%;
  }

  textarea {
    resize: vertical;
  }

  .when {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .when input {
    flex: 1 1 130px;
  }

  .when button:disabled {
    opacity: 0.6;
  }

  .small,
  .read p {
    margin-top: 6px;
  }

  .read {
    overflow-wrap: anywhere;
  }

  .unclear,
  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .problem {
    margin-top: 14px;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 20px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
