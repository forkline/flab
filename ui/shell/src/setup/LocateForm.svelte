<script lang="ts">
import { sentence } from '../api.ts'
import FolderField from '../FolderField.svelte'
import type { Ready, ReadyProduct, ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  ready: Ready
  now: ReadyState
  product: ReadyProduct
  wisher: Wisher
  main?: boolean
  onDone?: () => void
}

const { ready, now, product, wisher, main = false, onDone }: Props = $props()
const id = $props.id()
let folder = $state('')
</script>

<form
  class="form"
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'locate', repository: product.repository ?? '', folder }, onDone)
  }}
>
  <p>
    Your Flab repository has <b>{visibly(product.name)}</b>. Where is
    <code>{visibly(product.repository ?? '')}</code> on this computer?
  </p>
  {#if product.problem}<p class="note" role="status">{sentence(visibly(product.problem))}</p>{/if}
  <FolderField
    {ready}
    id="{id}-folder"
    label="Folder of {product.name}"
    choose={now.choose_folder}
    bind:value={folder}
  />
  <button id="{id}-ask" class={[main && wisher.asked?.at !== id && 'main']}>Show what it would write</button>
  <Wished {wisher} at={id} />
</form>
