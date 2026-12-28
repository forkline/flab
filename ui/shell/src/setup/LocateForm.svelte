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

const { ready, now, product, wisher, main = true, onDone }: Props = $props()
const id = $props.id()
let folder = $state('')
</script>

<form
  novalidate
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'locate', repository: product.repository ?? '', folder }, onDone)
  }}
>
  {#if product.problem}<p class="note" role="status">{sentence(visibly(product.problem))}</p>{/if}
  <div class="field">
    <FolderField {ready} id="{id}-folder" label="Folder of {product.name}" choose={now.choose_folder} bind:value={folder}>
      Your clone of <code>{visibly(product.repository ?? '')}</code>
    </FolderField>
  </div>
  <Wished {wisher} at={id} press="Review" yes="Use this folder" {main} />
</form>
