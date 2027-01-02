<script lang="ts">
import type { Conversation } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import ChangedWords from './ChangedWords.svelte'

/** What a conversation changed in a folder that nothing has to be kept from. */
interface Props {
  api: FlabApi
  talk: Conversation
  isWorking: boolean
  onChange(): void
}

const { api, talk, isWorking, onChange }: Props = $props()

let found = $state.raw<{ files: number; added: number; removed: number }>()

// It is counted when a turn has ended. The tree of a turn can come a moment later.
const sign = $derived(isWorking ? undefined : `${talk.turns} ${talk.changed}`)
const tries = [0, 1_500, 5_000]
$effect(() => {
  if (!sign) return
  const ref = untrack(() => talk.ref)
  const waits = tries.map((wait) =>
    setTimeout(async () => {
      const now = await api.changes(ref).catch(() => undefined)
      if (!now || now.missing) return
      found = {
        files: now.files.length + now.more_files,
        added: now.files.reduce((sum, { added = 0 }) => sum + added, 0),
        removed: now.files.reduce((sum, { removed = 0 }) => sum + removed, 0),
      }
    }, wait),
  )
  return () => waits.forEach(clearTimeout)
})
</script>

{#if found && found.files > 0}
  <p class="changed">
    <ChangedWords files={found.files} {onChange} />
    {found.added || found.removed ? `+${found.added} −${found.removed}` : ''}
  </p>
{/if}

<style>
  .changed {
    margin: 0;
    font-size: var(--flab-type-size-small);
  }
</style>
