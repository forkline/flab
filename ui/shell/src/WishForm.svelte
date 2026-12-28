<script lang="ts">
import type { Snippet } from 'svelte'
import { type Chosen, nameOf } from './asked.ts'
import type { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  label: string
  hint?: string
  /** What the button says. */
  yes: string
  text: string
  /** The part of the tool that this is about. */
  chosen?: Chosen | undefined
  /** Whether there is a tool on the page where a part can be chosen. */
  canPoint?: boolean
  pointing?: boolean
  /** Something is going on, and maybe not this. */
  busy: boolean
  /** What it would start isn't to be seen yet, so nothing is sent. */
  unseen?: boolean
  /** For a button that becomes available by itself. See `talk/steady.svelte.ts`. */
  steady?: Steady
  onSend(): Promise<void>
  /** What the person should see or choose before the button. */
  before?: Snippet
}

let {
  label,
  hint,
  yes,
  text = $bindable(),
  chosen = $bindable(),
  canPoint = false,
  pointing = $bindable(false),
  busy,
  unseen = false,
  steady,
  onSend,
  before,
}: Props = $props()

const id = $props.id()
const isEmpty = $derived(text.trim() === '')

let sending = $state(false)

async function send(event: Event) {
  event.preventDefault()
  if (busy || isEmpty || unseen) return
  sending = true
  await onSend()
  sending = false
}

function onkeydown(event: KeyboardEvent) {
  if (event.key !== 'Enter' || !(event.ctrlKey || event.metaKey)) return
  if (!steady || (!event.repeat && steady.allows(event))) send(event)
}
</script>

<form novalidate onsubmit={send}>
  <label for="{id}-text">{label}</label>
  {#if hint}<p id="{id}-hint" class="quiet small">{hint}</p>{/if}
  <textarea
    id="{id}-text"
    aria-describedby={hint ? `${id}-hint` : undefined}
    rows="4"
    bind:value={text}
    {onkeydown}
  ></textarea>
  {#if canPoint}
    <div class="part">
      <button type="button" aria-pressed={pointing} onclick={() => (pointing = !pointing)}>
        {pointing ? 'Stop choosing' : chosen ? 'Choose another part' : 'Choose a part of the tool'}
      </button>
      <span role="status">
        {#if pointing}
          Click a part of the tool. With the keyboard: Tab to the next one, Enter to choose, Escape to
          stop.
        {:else if chosen}
          About <strong>{visibly(nameOf(chosen))}</strong>{chosen.place
            ? `, from ${visibly(chosen.place.file)}, line ${chosen.place.line}`
            : ''}
        {/if}
      </span>
      {#if chosen && !pointing}
        <button type="button" onclick={() => (chosen = undefined)}>Not about a part</button>
      {/if}
    </div>
  {/if}
  {@render before?.()}
  <button
    class="yes"
    aria-disabled={busy || isEmpty || unseen || steady?.ready === false}
    onclick={(event) => {
      if (steady && !steady.allows(event)) event.preventDefault()
    }}
  >
    {sending ? 'Working…' : yes}
  </button>
</form>

<style>
  form {
    display: grid;
    gap: 10px;
    justify-items: start;
  }

  label {
    font-weight: 600;
  }

  textarea {
    width: 100%;
    padding: 10px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    resize: vertical;
  }

  .part {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  [aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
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
