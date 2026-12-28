<script lang="ts">
import { untrack } from 'svelte'
import type { ReadyState } from '../ready.ts'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  now: ReadyState
  wisher: Wisher
  /** It's the one main action of the page. */
  main?: boolean
  onDone?: () => void
}

const { now, wisher, main = false, onDone }: Props = $props()
const id = $props.id()

let name = $state(untrack(() => now.git.name ?? ''))
let email = $state(untrack(() => now.git.email ?? ''))
</script>

<form
  class="form"
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'git_name', name, email }, onDone)
  }}
>
  <div class="field">
    <label for="{id}-name">Name</label>
    <input id="{id}-name" autocomplete="name" bind:value={name}>
  </div>
  <div class="field">
    <label for="{id}-email">Email</label>
    <input id="{id}-email" type="email" autocomplete="email" bind:value={email}>
  </div>
  <button id="{id}-ask" class={[main && wisher.asked?.at !== id && 'main']}>Show what it would write</button>
  <Wished {wisher} at={id} />
</form>
