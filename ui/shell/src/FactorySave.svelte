<script lang="ts">
import type { ActionResult, Ref } from '@forkline/flab-tool'
import type { ActionValues } from '@forkline/flab-tool/protocol'
import { untrack } from 'svelte'
import { type FlabApi, NoReply, Refusal } from './api.ts'
import Conflict from './Conflict.svelte'
import EditPlan from './EditPlan.svelte'
import { Editor } from './editor.svelte.ts'
import { modal } from './hands.ts'
import { quoted, visibly } from './visibly.ts'

/** Saving a factory: the plan, or both sides if the file changed. See decision 0004. */
const { api }: { api: FlabApi } = $props()

type Wanted = { revision: number; base?: string }
const editor = new Editor<Wanted>(
  untrack(() => async (name, wanted, agree) => {
    if (!api.saveFactory) throw new Refusal(400, 'This page has no Flab repository to save in.')
    return api.saveFactory(name, wanted, agree)
  }),
)
/** The file changed since the draft began, and the person says which one goes on. */
let changed = $state.raw<{ diff: string; answer(how: 'mine' | 'theirs' | 'later'): void }>()
let isAsking = $state(false)

export const isOpen = () => isAsking

export async function save(tool: string, target: Ref, values: ActionValues = {}): Promise<ActionResult> {
  const revision = values.revision
  if (target.kind !== 'flab/factory' || typeof revision !== 'number') {
    return { result: 'refused', reason: 'This needs a factory and the revision of its draft.' }
  }
  if (isAsking) return { result: 'declined' }
  isAsking = true
  try {
    return await ask(tool, target, { revision })
  } catch (error) {
    if (error instanceof NoReply) return { result: 'unknown', reason: error.message }
    return { result: 'refused', reason: error instanceof Error ? error.message : String(error) }
  } finally {
    isAsking = false
  }
}

async function ask(tool: string, target: Ref, wanted: Wanted): Promise<ActionResult> {
  const how = await editor.do({
    tool: target.id,
    edit: wanted,
    title: `Save the factory “${visibly(target.id)}”?`,
    yes: 'Save it',
    about: `The tool ${quoted(tool)} asks for this. Runs that start from now on can use it.`,
  })
  if (how === 'done' || how === 'same') return { result: 'done' }
  if (how === 'no') return { result: 'declined' }
  const choice = await new Promise<'mine' | 'theirs' | 'later'>((resolve) => {
    changed = { diff: how.diff, answer: resolve }
  })
  changed = undefined
  if (choice === 'mine') return ask(tool, target, { ...wanted, base: how.base ?? '' })
  // Their choice, so the draft goes away.
  if (choice === 'theirs') await api.act(null, 'flab/factory.draft', target, { ...wanted })
  return { result: 'declined' }
}
</script>

{#if editor.open}
  <EditPlan
    {...editor.open.wish}
    back="You can take it back with Git."
    plan={editor.open.plan}
    isNew={editor.open.isNew}
    onAgree={editor.agree}
    onClose={editor.close}
  />
{/if}
{#if changed}
  <dialog aria-label="The file has changed" closedby="any" onclose={() => changed?.answer('later')} {@attach modal}>
    <Conflict
      changes={changed.diff}
      what="The file changed since your draft began"
      theirs="Take the file, and forget mine"
      mine="Put mine over it"
      onReload={() => changed?.answer('theirs')}
      onOverwrite={() => changed?.answer('mine')}
    />
    <button type="button" onclick={() => changed?.answer('later')}>Decide later</button>
  </dialog>
{/if}

<style>
  dialog {
    width: min(720px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  button {
    margin-top: 12px;
  }
</style>
