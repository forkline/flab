<script lang="ts">
/** The checks and the default factory of a product that is there, in the usual two steps. */
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import FormField from '../form/FormField.svelte'
import type { ReadyProduct, Wish } from '../ready.ts'
import { visibly } from '../visibly.ts'
import { watched } from '../watched.svelte.ts'
import Checks from './Checks.svelte'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  api: FlabApi
  product: ReadyProduct
  wisher: Wisher
  /** It is changed. */
  onDone(): void
  /** A conversation in which an agent sets up the checks. */
  onAsk?: (() => void) | undefined
}

const { api, product, wisher, onDone, onAsk }: Props = $props()
const id = $props.id()

const listed = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<{ name: string; commit?: string }[]>),
)
$effect(() => () => listed.close())

const before = untrack(() => product.check_commands.map((one) => ({ ...one })))
const kept = untrack(() => (product.factory ? `${product.factory.name}@${product.factory.commit}` : ''))
/** Each row has its own number, so that removing one leaves the others as they are. */
let checks = $state(before.map((check, key) => ({ ...check, key })))
let factory = $state(kept)
let same = $state(false)

/** Only what is committed can be chosen. */
const offered = $derived((listed.value ?? []).filter((one) => one.commit))

function save(event: Event) {
  event.preventDefault()
  same = false
  const wanted = checks
    .filter(({ name, command }) => name.trim() || command.trim())
    .map(({ name, command }) => ({ name: name.trim(), command }))
  const wish: Wish = { what: 'change_product', product: product.name }
  if (JSON.stringify(wanted) !== JSON.stringify(before)) wish.checks = wanted
  if (factory !== kept) wish.factory = factory || null
  if (wish.checks === undefined && wish.factory === undefined) {
    wisher.forget()
    same = true
    return
  }
  void wisher.wish(id, wish, onDone)
}
</script>

<form
  novalidate
  aria-label="Change {product.name}"
  oninput={() => wisher.edited(id)}
  onsubmit={save}
>
  <Checks {id} bind:checks onEdited={() => wisher.edited(id)}>
    {#if onAsk}
      <button type="button" onclick={onAsk}>Ask an agent to find some</button>
    {/if}
  </Checks>
  <FormField id="{id}-factory" label="Default factory">
    {#snippet children(describes)}
      <select id="{id}-factory" bind:value={factory} aria-describedby={describes}>
        <option value="">None</option>
        {#if kept}<option value={kept}>{visibly(product.factory?.name ?? '')}, at commit {visibly((product.factory?.commit ?? '').slice(0, 7))}</option>{/if}
        {#each offered as one (one.name)}
          <option value={one.name}>{visibly(one.name)}{kept && one.name === product.factory?.name ? ', as committed now' : ''}</option>
        {/each}
      </select>
    {/snippet}
  </FormField>
  {#if same}<p role="status">Nothing is different.</p>{/if}
  <Wished {wisher} at={id} press="Review" yes="Save the changes" />
</form>
