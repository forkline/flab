<script lang="ts">
/** The checks and the default factory of a product that is there, in the usual two steps. */
import { tick, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import type { Check, ReadyProduct, ReadyState, Wish } from '../ready.ts'
import { visibly } from '../visibly.ts'
import { watched } from '../watched.svelte.ts'
import GoodChecks from './GoodChecks.svelte'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  api: FlabApi
  now: ReadyState
  product: ReadyProduct
  wisher: Wisher
  /** It is changed. */
  onDone(): void
  onCancel(): void
}

const { api, now, product, wisher, onDone, onCancel }: Props = $props()
const id = $props.id()

const listed = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<{ name: string; commit?: string }[]>),
)
$effect(() => () => listed.close())

const before = untrack(() => product.check_commands.map((one) => ({ ...one })))
const kept = untrack(() => (product.factory ? `${product.factory.name}@${product.factory.commit}` : ''))
/** Each row has its own number, so that removing one leaves the others as they are. */
let next = 0
const row = (check: Check) => ({ ...check, key: next++ })
const checks = $state(untrack(() => before.map(row)))
let factory = $state(untrack(() => kept))
let same = $state(false)

/** Only what is committed can be chosen. */
const offered = $derived((listed.value ?? []).filter((one) => one.commit))

function add() {
  wisher.edited(id)
  checks.push(row({ name: '', command: '' }))
}

/** The keyboard goes on at the row that took its place, or else at the one before. */
async function remove(at: number) {
  wisher.edited(id)
  checks.splice(at, 1)
  const next = checks[at] ?? checks[at - 1]
  await tick()
  document.getElementById(next ? `${id}-name-${next.key}` : `${id}-add`)?.focus()
}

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
  class="form"
  aria-label="Change {product.name}"
  oninput={() => wisher.edited(id)}
  onsubmit={save}
>
  <div class="with-advice">
    <div class="form">
      <fieldset>
        <legend>Checks that Flab runs on each change</legend>
        {#if checks.length === 0}<p class="small quiet">It has none.</p>{/if}
        {#each checks as check, at (check.key)}
          <div class="check">
            <input
              id="{id}-name-{check.key}"
              class="name"
              aria-label="Name of check {at + 1}"
              placeholder="Name, such as test"
              spellcheck="false"
              autocapitalize="off"
              bind:value={check.name}
            >
            <input
              class="command"
              aria-label="Command of {check.name || `check ${at + 1}`}"
              placeholder="Command, such as just test"
              spellcheck="false"
              autocapitalize="off"
              bind:value={check.command}
            >
            <button type="button" aria-label="Remove {check.name || `check ${at + 1}`}" onclick={() => void remove(at)}>
              Remove
            </button>
          </div>
        {/each}
        <button id="{id}-add" type="button" onclick={add}>Add a check</button>
      </fieldset>
      <div class="field">
        <label for="{id}-factory">Default factory</label>
        <select id="{id}-factory" bind:value={factory}>
          <option value="">None: you choose when you start a run</option>
          {#if kept}<option value={kept}>{visibly(product.factory?.name ?? '')}, as at commit {visibly(product.factory?.commit ?? '')}</option>{/if}
          {#each offered as one (one.name)}
            <option value={one.name}>{visibly(one.name)}{kept && one.name === product.factory?.name ? ', as committed now' : ''}</option>
          {/each}
        </select>
        <p class="small quiet">A run of this product uses it unless you choose another. It stays at the commit you pick here.</p>
      </div>
    </div>
    <GoodChecks />
  </div>
  {#if same}<p role="status">Nothing is different.</p>{/if}
  {#if now.git.ok}
    <div class="buttons">
      <button id="{id}-ask">Show what it would change</button>
      <button type="button" onclick={onCancel}>Cancel</button>
    </div>
  {:else}
    <p role="status">Git needs your name first.</p>
    <button type="button" onclick={onCancel}>Cancel</button>
  {/if}
  <Wished {wisher} at={id} />
</form>
