<script lang="ts">
import { untrack } from 'svelte'
import type { ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Wisher } from './now.svelte.ts'
import { engineTitle, installed, mainEngine, runnable } from './todos.ts'
import Wished from './Wished.svelte'

interface Props {
  now: ReadyState
  wisher: Wisher
  /** Opens the form that starts a run, with this factory. */
  onStartRun(product: string, factory: string): void
}

const { now, wisher, onStartRun }: Props = $props()
const id = $props.id()

let product = $state(untrack(() => runnable(now)[0]?.name ?? ''))
let engine = $state(untrack(() => mainEngine(now)?.name ?? ''))
let model = $state('')

$effect(() => {
  const tried = now.engines.find((one) => one.name === engine)?.tried?.model
  if (tried && !untrack(() => model)) model = tried
})

function start(event: Event) {
  event.preventDefault()
  const chosen = product
  void wisher.wish(id, { what: 'first_run', product, engine, model }, (factory) => {
    if (factory) onStartRun(chosen, factory)
  })
}
</script>

<form class="form" oninput={() => wisher.edited(id)} onsubmit={start}>
  <p>
    A factory that comes with Flab: an agent makes a small change in a copy of your product, its
    checks run, and you accept it or send it back.
  </p>
  <div class="row">
    <div class="field">
      <label for="{id}-product">Product</label>
      <select id="{id}-product" bind:value={product}>
        {#each runnable(now) as one (one.name)}<option value={one.name}>{visibly(one.name)}</option>{/each}
      </select>
    </div>
    <div class="field">
      <label for="{id}-engine">Engine</label>
      <select id="{id}-engine" bind:value={engine}>
        {#each installed(now) as one (one.name)}
          <option value={one.name}>{visibly(engineTitle(one.name))}</option>
        {/each}
      </select>
    </div>
    <div class="field">
      <label for="{id}-model">Model, as the engine calls it</label>
      <input id="{id}-model" spellcheck="false" bind:value={model}>
    </div>
  </div>
  <button id="{id}-ask" class={[wisher.asked?.at !== id && 'main']}>Start a small task</button>
  <Wished {wisher} at={id} />
</form>
