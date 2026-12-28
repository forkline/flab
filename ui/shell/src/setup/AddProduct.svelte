<script lang="ts">
import FolderField from '../FolderField.svelte'
/** A folder of the person's, and what Flab would write about it. */
import FormField from '../form/FormField.svelte'
import type { Check, FolderLook, Ready, ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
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

const { ready, now, wisher, main = true, given = '', onDone }: Props = $props()
const id = $props.id()

let folder = $derived(given)
let found = $state.raw<FolderLook>()
let name = $state('')
let checks = $state<(Check & { on: boolean; from: string })[]>([])
let looking = $state(false)

async function lookAt() {
  if (looking) return
  wisher.forget()
  looking = true
  try {
    const seen = await ready.look(folder)
    found = seen
    name = seen.name
    checks = seen.checks.map((check) => ({ ...check }))
  } catch (error) {
    wisher.fail(id, error)
  }
  looking = false
}

function add(event: Event) {
  event.preventDefault()
  if (!found) return void lookAt()
  const chosen = checks.filter(({ on }) => on).map(({ name, command }) => ({ name, command }))
  const wish = { what: 'product', folder: found.folder, name, checks: chosen } as const
  void wisher.wish(id, wish, () => {
    found = undefined
    folder = ''
    onDone?.()
  })
}
</script>

<form novalidate oninput={() => wisher.edited(id)} onsubmit={add}>
  <!-- Another folder is another product, so what was found in the first one goes. -->
  <div class="field" oninput={() => (found = undefined)}>
    <FolderField {ready} id="{id}-folder" label="Folder of the product" choose={now.choose_folder} bind:value={folder}>
      {#if given && folder === given}
        <span role="status">The address filled this in{visibly(given) === given ? '' : `: ${visibly(given)}`}. Flab reads it when you press the button.</span>
      {:else}A repository that Git keeps. Nothing in it runs now.{/if}
    </FolderField>
  </div>
  {#if found?.product}
    <p role="status">
      Your Flab repository has it already, as <b>{visibly(found.product)}</b>. Flab only writes down
      where it is.
    </p>
  {:else if found}
    <FormField id="{id}-name" label="Name">
      <input id="{id}-name" spellcheck="false" bind:value={name}>
    </FormField>
    <fieldset>
      <legend>Checks</legend>
      <p class="help small quiet">
        {checks.length === 0
          ? 'Flab found none here. You can add them later.'
          : 'Commands that have to pass on each change.'}
      </p>
      {#each checks as check (check.name)}
        <div class="check">
          <label class="choice">
            <input type="checkbox" bind:checked={check.on}>
            <span>{visibly(check.name)}</span>
          </label>
          <input class="command" aria-label="Command of {check.name}" title="From {check.from}" bind:value={check.command}>
        </div>
      {/each}
      {#each found.hints as hint (hint)}<p class="small quiet">{visibly(hint)}</p>{/each}
    </fieldset>
  {/if}
  <Wished {wisher} at={id} press={found ? 'Review' : looking ? 'Looking…' : 'Next'} yes={found?.product ? 'Use this folder' : 'Add the product'} {main} />
</form>

<style>
  .check {
    display: grid;
    grid-template-columns: minmax(88px, 1fr) minmax(0, 3fr);
    gap: 8px 12px;
  }

  .command {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
