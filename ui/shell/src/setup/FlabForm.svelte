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
  onDone?: () => void
}

const { ready, now, wisher, onDone }: Props = $props()
const id = $props.id()

let folder = $state(untrack(() => now.flab ?? now.suggested_flab))
</script>

<form
  novalidate
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'flab', folder }, onDone)
  }}
>
  {#if now.flab_problem}<p class="note" role="status">{sentence(visibly(now.flab_problem))}</p>{/if}
  <div class="field">
    <FolderField {ready} id="{id}-folder" label="Folder" choose={now.choose_folder} bind:value={folder}>
      A new or empty folder, or a repository that you or your team have.
    </FolderField>
  </div>
  <Wished {wisher} at={id} press="Review" yes="Use this folder" />
</form>
