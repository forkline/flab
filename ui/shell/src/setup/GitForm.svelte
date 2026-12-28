<script lang="ts">
import { untrack } from 'svelte'
import FormField from '../form/FormField.svelte'
import type { ReadyState } from '../ready.ts'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  now: ReadyState
  wisher: Wisher
  onDone?: () => void
}

const { now, wisher, onDone }: Props = $props()
const id = $props.id()

let name = $state(untrack(() => now.git.name ?? ''))
let email = $state(untrack(() => now.git.email ?? ''))
</script>

<form
  novalidate
  oninput={() => wisher.edited(id)}
  onsubmit={(event) => {
    event.preventDefault()
    void wisher.wish(id, { what: 'git_name', name, email }, onDone)
  }}
>
  <FormField id="{id}-name" label="Name">
    <input id="{id}-name" autocomplete="name" bind:value={name}>
  </FormField>
  <FormField id="{id}-email" label="Email">
    <input id="{id}-email" type="email" autocomplete="email" bind:value={email}>
  </FormField>
  <Wished {wisher} at={id} press="Review" yes="Save the name" />
</form>
