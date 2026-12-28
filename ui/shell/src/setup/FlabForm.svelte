<script lang="ts">
import { untrack } from 'svelte'
import { sentence } from '../api.ts'
import FolderField from '../FolderField.svelte'
import type { Ready, ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  ready: Ready
  now: ReadyState
  wisher: Wisher
  main?: boolean
  onDone?: () => void
}

const { ready, now, wisher, main = false, onDone }: Props = $props()
const id = $props.id()

let folder = $state(untrack(() => now.flab ?? now.suggested_flab))
</script>

<form
  class="form"
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'flab', folder }, onDone)
  }}
>
  {#if now.flab_problem}<p class="note" role="status">{sentence(visibly(now.flab_problem))}</p>{/if}
  <p class="small quiet">
    Flab makes one in an empty or new folder, or uses one that you or your team have.
  </p>
  <FolderField
    {ready}
    id="{id}-folder"
    label="Folder"
    choose={now.choose_folder}
    bind:value={folder}
  />
  <button id="{id}-ask" class={[main && wisher.asked?.at !== id && 'main']}>Show what it would do</button>
  <Wished {wisher} at={id} />
</form>
