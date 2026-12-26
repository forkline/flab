<script lang="ts">
import { untrack } from 'svelte'
import type { AgentBlocks } from './api.ts'
import { copyInstruction } from './talk/copy-blocks.ts'

/** “Visual answers”: whether agents in conversations are told about `flab` blocks. See `docs/decisions/0028`. */
const { blocks }: { blocks: AgentBlocks } = $props()

let about = $state<Awaited<ReturnType<AgentBlocks['read']>>>()
let problem = $state('')
let said = $state('')
let busy = $state(false)

const why = (error: unknown) => (error instanceof Error ? error.message : String(error))

untrack(() => blocks)
  .read()
  .then((read) => {
    about = read
  })
  .catch((error) => {
    problem = why(error)
  })

async function tell(input: HTMLInputElement) {
  const on = input.checked
  busy = true
  problem = ''
  try {
    await blocks.tell(on)
    if (about) about.tell = on
  } catch (error) {
    // It shows what Flab has.
    input.checked = !on
    problem = why(error)
  } finally {
    busy = false
  }
}

const ends = (minutes: number | null) =>
  minutes === null
    ? 'which your settings never do by itself'
    : `after ${minutes} ${minutes === 1 ? 'minute' : 'minutes'} without use`
</script>

<fieldset>
  <legend>Agents</legend>
  {#if about}
    <label>
      <input
        type="checkbox"
        checked={about.tell}
        disabled={busy}
        aria-describedby="tells-what"
        onchange={(event) => tell(event.currentTarget)}
      >
      Visual answers
    </label>
    <p class="small quiet" id="tells-what">Agents can answer with charts, plans and forms.</p>
    <button type="button" onclick={async () => (said = await copyInstruction(blocks))}>
      Copy the instruction for a foreman elsewhere
    </button>
    <p class="small" role="status">{said}</p>
    <details class="small quiet">
      <summary>More</summary>
      <p>
        It counts from the next start of an engine: at once in a new conversation, and in one whose
        engine runs now once that has ended, {ends(about.idle_minutes)}. Runs aren’t told.
      </p>
      <p>
        The instruction is for a foreman elsewhere, such as on Forkline: put it into the
        <code>prompt</code> of its routine. It works whether or not the box is ticked.
      </p>
    </details>
  {/if}
  {#if problem}<p class="small" role="alert">{problem}</p>{/if}
</fieldset>

<style>
  /* Its words take two lines on a phone. */
  button {
    padding-block: 8px;
  }

  fieldset {
    margin: 14px 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    margin: 0;
    accent-color: var(--flab-selected-text);
  }

  p {
    margin: 4px 0 10px;
  }

  [role='status'] {
    margin: 0;
  }

  button {
    width: 100%;
  }

  summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }

  code {
    font: inherit;
    font-family: var(--flab-type-code);
  }
</style>
