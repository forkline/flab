<script lang="ts">
/** A folder of the person's, and what Flab would write about it. */
import FolderField from '../FolderField.svelte'
import type { Check, FolderLook, Ready, ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import GoodChecks from './GoodChecks.svelte'
import type { Wisher } from './now.svelte.ts'
import Wished from './Wished.svelte'

interface Props {
  ready: Ready
  now: ReadyState
  wisher: Wisher
  main?: boolean
  /** A folder that the address gave. It is only filled in. */
  given?: string
  onDone?: () => void
}

const { ready, now, wisher, main = false, given = '', onDone }: Props = $props()
const id = $props.id()

let folder = $derived(given)
let found = $state.raw<FolderLook>()
let name = $state('')
let checks = $state<(Check & { on: boolean; from: string })[]>([])

async function lookAt(event: Event) {
  event.preventDefault()
  wisher.forget()
  found = undefined
  try {
    const seen = await ready.look(folder)
    found = seen
    name = seen.name
    checks = seen.checks.map((check) => ({ ...check }))
  } catch (error) {
    wisher.fail(id, error)
  }
}

function add() {
  if (!found) return
  const chosen = checks.filter(({ on }) => on).map(({ name, command }) => ({ name, command }))
  const wish = { what: 'product', folder: found.folder, name, checks: chosen } as const
  void wisher.wish(id, wish, () => {
    found = undefined
    folder = ''
    onDone?.()
  })
}
</script>

<div class="form" oninput={() => wisher.edited(id)}>
  <form class="form" onsubmit={lookAt}>
    <p class="small quiet">Choose its folder, which Git keeps. Nothing from it runs now.</p>
    {#if given && folder === given}
      <p class="small" role="status">
        The address filled in the folder{visibly(given) === given ? '' : `, which is ${visibly(given)}`}.
        Flab reads it when you press the button.
      </p>
    {/if}
    <FolderField
      {ready}
      id="{id}-folder"
      label="Folder of a product to add"
      choose={now.choose_folder}
      bind:value={folder}
    />
    <button class={[main && !found && 'main']}>Look at the folder</button>
  </form>
  {#if found}
    {#if found.product}
      <p role="status">
        Your Flab repository has the product <b>{visibly(found.product)}</b> with this repository.
        Flab only writes down where it is.
      </p>
    {:else}
      <div class="field">
        <label for="{id}-name">Name of the product</label>
        <input id="{id}-name" bind:value={name}>
      </div>
      <div class="with-advice">
        <fieldset>
          <legend>Checks that Flab runs on each change</legend>
          {#if checks.length === 0}
            <p class="small quiet">Flab found none here. You can add them later, under Change.</p>
          {/if}
          {#each checks as check (check.name)}
            <label class="check">
              <input type="checkbox" bind:checked={check.on}>
              <span>{check.name}</span>
              <input class="command" aria-label="Command of {check.name}" bind:value={check.command}>
              <span class="small quiet">from {check.from}</span>
            </label>
          {/each}
          {#each found.hints as hint (hint)}<p class="small quiet">{visibly(hint)}</p>{/each}
        </fieldset>
        <GoodChecks />
      </div>
    {/if}
    {#if now.git.ok}
      <button id="{id}-ask" class={[main && wisher.asked?.at !== id && 'main']} onclick={add}>
        Show what Flab would add
      </button>
    {:else}
      <p role="status">Git needs your name first.</p>
    {/if}
  {/if}
  <Wished {wisher} at={id} />
</div>
