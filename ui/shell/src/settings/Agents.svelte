<script lang="ts">
/** Whether agents are told about `flab` blocks. See `docs/decisions/0028`. */
import { untrack } from 'svelte'
import type { AgentBlocks } from '../api.ts'
import { copyInstruction } from '../talk/copy-blocks.ts'
import { visibly } from '../visibly.ts'
import Setting from './Setting.svelte'
import { Saving } from './saving.svelte.ts'

const { blocks }: { blocks: AgentBlocks } = $props()

let about = $state<Awaited<ReturnType<AgentBlocks['read']>>>()
let problem = $state('')
let said = $state('')
const saving = new Saving()

untrack(() => blocks)
  .read()
  .then((read) => {
    about = read
  })
  .catch((error) => {
    problem = error instanceof Error ? error.message : String(error)
  })

async function tell(on: boolean) {
  if (!about) return
  const before = about.tell
  await saving.save(async () => {
    await blocks.tell(on)
    if (about) about.tell = on
    return async () => {
      await blocks.tell(before)
      if (about) about.tell = before
    }
  })
  // It shows what Flab has.
  const box = document.getElementById('tells-agents') as HTMLInputElement | null
  if (box && about) box.checked = about.tell
}

const ends = (minutes: number | null) =>
  minutes === null
    ? 'which your settings never do by itself'
    : `after ${minutes} ${minutes === 1 ? 'minute' : 'minutes'} without use`
</script>

<section class="card" id="settings-agents" aria-labelledby="agents-title">
  <h2 id="agents-title" class="panel-title">Agents</h2>
  {#if about}
    <Setting
      title="Charts and forms in answers"
      about="Agents can answer with charts, plans and forms."
      {saving}
      usual={about.tell ? undefined : 'on'}
      onUsual={() => void tell(true)}
    >
      {#snippet children(ids)}
        <label class="check">
          <input
            id="tells-agents"
            type="checkbox"
            checked={about?.tell}
            disabled={saving.busy}
            aria-describedby={ids.about}
            onchange={(event) => void tell(event.currentTarget.checked)}
          >
          Visual answers
        </label>
        <details class="small">
          <summary>More</summary>
          <p>
            It counts from the next start of an engine: at once in a new conversation, and in one
            whose engine runs now once that has ended, {ends(about?.idle_minutes ?? null)}. Runs
            aren’t told.
          </p>
        </details>
      {/snippet}
    </Setting>
    <div class="setting">
      <h3>A foreman elsewhere</h3>
      <p>
        A foreman is an agent that plans work and hands it to others, such as a routine on Forkline.
        If you have one, put this instruction into its <code>prompt</code>, and it answers with charts
        and forms too. It works whether or not the box above is ticked.
      </p>
      <button type="button" onclick={async () => (said = await copyInstruction(blocks))}>
        Copy the instruction for a foreman elsewhere
      </button>
      <p class="small" role="status">{said}</p>
    </div>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
</section>
