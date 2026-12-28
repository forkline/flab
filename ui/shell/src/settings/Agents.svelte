<script lang="ts">
/** Whether agents are told about `flab` blocks. See `docs/decisions/0028`. */
import { untrack } from 'svelte'
import type { AgentBlocks } from '../api.ts'
import More from '../form/More.svelte'
import { copyInstruction } from '../talk/copy-blocks.ts'
import { visibly } from '../visibly.ts'
import Saved from './Saved.svelte'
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
</script>

<section class="card" aria-label="Agents">
  {#if about}
    <div class="setting">
      <label class="choice">
        <input
          id="tells-agents"
          type="checkbox"
          checked={about.tell}
          disabled={saving.busy}
          aria-describedby="tells-agents-help"
          onchange={(event) => void tell(event.currentTarget.checked)}
        >
        Charts, plans and forms in answers
      </label>
      <p id="tells-agents-help" class="help small quiet">Counts from the next start of an engine.</p>
      <Saved {saving} title="the answers" />
      {#if saving.problem}<p class="note" role="alert">{visibly(saving.problem)}</p>{/if}
    </div>
    <More label="More options">
      <div class="group">
        <h3>For an agent elsewhere</h3>
        <p class="help small quiet">
          Put it into the prompt of an agent that plans work, such as a routine on Forkline, and it
          answers with charts and forms too.
        </p>
        <div class="buttons">
          <button type="button" onclick={async () => (said = await copyInstruction(blocks))}>
            Copy the instruction
          </button>
          <span class="small" role="status">{said}</span>
        </div>
      </div>
    </More>
  {/if}
  {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
</section>
