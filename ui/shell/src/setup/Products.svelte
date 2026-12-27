<script lang="ts">
import { tick } from 'svelte'
import { type FlabApi, sentence } from '../api.ts'
import type { ReadyProduct } from '../ready.ts'
import { visibly } from '../visibly.ts'
import ChangeProduct from './ChangeProduct.svelte'
import type { Page } from './page.ts'
import Thing, { type Tone } from './Thing.svelte'
import { byProduct } from './todos.ts'

const { api, page }: { api: FlabApi; page: Page } = $props()

const now = $derived(page.now)
const products = $derived(now.products)

function stateOf(rows: ReadyProduct[]): [string, Tone] {
  if (rows.some((row) => row.problem)) return ['Has a problem', 'bad']
  return rows.every((row) => row.folder) ? ['Ready', 'good'] : ['Folder missing', 'attention']
}

/** What is wrong with any of its repositories, each said once. */
const problemsOf = (rows: ReadyProduct[]) => [
  ...new Set(rows.flatMap((row) => (row.problem ? [row.problem] : []))),
]

/** Closes the form of a product, and goes back to the button that opened it. */
async function cancel(name: string) {
  page.close()
  await tick()
  const row = document.getElementById(`setup-product-${name}`)
  row?.querySelector<HTMLElement>('button[aria-expanded]')?.focus()
}

const automations = ({ automations, elsewhere }: ReadyProduct) =>
  [
    automations &&
      `${automations} ${automations === 1 ? 'automation' : 'automations'} written down, which Flab doesn’t start yet`,
    elsewhere && `${elsewhere} that ${elsewhere === 1 ? 'starts' : 'start'} elsewhere`,
  ]
    .filter(Boolean)
    .join(', ')
</script>

<h3 id="setup-products" tabindex="-1">Products</h3>
<p class="small quiet">What you build: its repository and the checks that must pass.</p>
<ul class="rows things">
  {#if products.length === 0}
    <Thing key="product" name="No product yet" state="Not set up" tone="attention">
      <p class="small quiet">
        {now.flab ? 'Add the folder of something you build.' : 'It is written down in your Flab repository, which comes first.'}
      </p>
      {#snippet actions()}
        <button onclick={() => page.go('product')}>Set it up</button>
      {/snippet}
    </Thing>
  {/if}
  {#each byProduct(products) as rows (rows[0].name)}
    {const product = $derived(rows[0])}
    {const state = $derived(stateOf(rows))}
    {const broken = $derived(rows.some((row) => row.problem))}
    {const key = $derived(`product:${product.name}`)}
    <Thing key="product-{product.name}" name={product.name} state={state[0]} tone={state[1]}>
      {#each problemsOf(rows) as problem (problem)}
        <p class="note">{sentence(visibly(problem))}</p>
      {/each}
      {#each rows as row (row.repository)}
        {#if row.folder}
          <p>
            {#if rows.length > 1}<code>{visibly(row.repository ?? '')}</code> in folder{:else}Folder{/if}
            <code>{visibly(row.folder)}</code>
          </p>
        {:else if row.repository}
          <p>Its repository <code>{visibly(row.repository)}</code> has no folder on this computer.</p>
        {/if}
      {/each}
      {#if !broken}
        {#if product.check_commands.length}
          <ul class="checks">
            {#each product.check_commands as check (check.name)}
              <li><span>{visibly(check.name)}</span> <code>{visibly(check.command)}</code></li>
            {/each}
          </ul>
        {:else}
          <p>No checks. Nothing decides on a change but you.</p>
        {/if}
        <p class="small quiet">
          {product.factory
            ? `Default factory: ${visibly(product.factory.name)}, at commit ${visibly(product.factory.commit)}`
            : 'No default factory: you choose one when you start a run'}
        </p>
        {#if product.automations || product.elsewhere}
          <p class="small quiet">{automations(product)}.</p>
        {/if}
      {/if}
      <p class="small quiet">In <code>{visibly(product.file)}</code></p>
      {#snippet actions()}
        {#if !broken}
          {#if rows.some((row) => !row.folder)}
            <button aria-label="Set up {product.name}" onclick={() => page.go('product')}>Set it up</button>
          {/if}
          <button
            aria-label="Change {product.name}"
            aria-expanded={page.open === key}
            onclick={() => page.toggle(key)}>Change</button
          >
        {/if}
      {/snippet}
      {#snippet below()}
        {#if page.open === key}
          <ChangeProduct
            {api}
            {now}
            {product}
            wisher={page.wisher}
            onDone={() => page.close()}
            onCancel={() => void cancel(product.name)}
          />
        {/if}
      {/snippet}
    </Thing>
  {/each}
</ul>
