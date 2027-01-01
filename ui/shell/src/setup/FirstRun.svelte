<script lang="ts">
import { untrack } from 'svelte'
import FormField from '../form/FormField.svelte'
import { leadTo } from '../form/lead.ts'
import ModelField from '../form/ModelField.svelte'
import { ModelsOf } from '../form/models.svelte.ts'
import type { ReadyState } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Page } from './page.svelte.ts'
import { engineTitle, installed, mainEngine, runnable } from './todos.ts'
import Wished from './Wished.svelte'

interface Props {
  page: Page
  now: ReadyState
  /** Opens the form that starts a run, with this factory. */
  onStartRun(product: string, factory: string): void
}

const { page, now, onStartRun }: Props = $props()
const wisher = $derived(page.wisher)
const id = $props.id()
const models = untrack(() => new ModelsOf(page.ready))

let product = $state(untrack(() => runnable(now)[0]?.name ?? ''))
let engine = $state(untrack(() => mainEngine(now)?.name ?? ''))
const known = $derived(models.of(engine))
/**
 * Empty for the usual one of the engine. Without that, the one that it said it uses, because the file
 * of a factory has to name one.
 */
const usual = $derived(known.list?.usual)
/** What the person chose for this engine. What Flab hears of the engines later doesn't change it. */
let chosen = $state.raw<{ engine: string; model: string }>()
const model = $derived.by(() => {
  if (chosen?.engine === engine) return chosen.model
  if (usual) return ''
  return known.list?.own ?? now.engines.find((one) => one.name === engine)?.tried?.model ?? ''
})
$effect(() => void untrack(() => models.read()))

let missing = $state(false)

const products = $derived(runnable(now))
const engines = $derived(installed(now))

function start(event: Event) {
  event.preventDefault()
  missing = !usual && !model.trim()
  if (missing) return void leadTo(`${id}-model`)
  const its = product
  const wish = { what: 'first_run', product, engine, ...(model && { model }) } as const
  void wisher.wish(id, wish, (factory) => {
    if (factory) onStartRun(its, factory)
  })
}
</script>

<form novalidate oninput={() => wisher.edited(id)} onsubmit={start}>
  <p>An agent makes a small change in a copy of your product, and you keep it or send it back.</p>
  <!-- With only one of them there is nothing to choose. -->
  {#if products.length > 1}
    <FormField id="{id}-product" label="Product">
      <select id="{id}-product" bind:value={product}>
        {#each products as one (one.name)}<option value={one.name}>{visibly(one.name)}</option>{/each}
      </select>
    </FormField>
  {/if}
  {#if engines.length > 1}
    <FormField id="{id}-engine" label="Engine">
      <select id="{id}-engine" bind:value={engine}>
        {#each engines as one (one.name)}
          <option value={one.name}>{visibly(one.title)}</option>
        {/each}
      </select>
    </FormField>
  {/if}
  <ModelField
    id="{id}-model"
    engine={engineTitle(now, engine)}
    {known}
    value={model}
    {usual}
    required={!usual}
    error={missing && !model ? 'Choose a model.' : undefined}
    onAsk={known.list && !known.list.at ? () => void models.ask(engine) : undefined}
    onChange={(value) => {
      chosen = { engine, model: value }
      wisher.edited(id)
    }}
  />
  <Wished {wisher} at={id} press="Start a small task" yes="Add the factory and start" />
</form>
