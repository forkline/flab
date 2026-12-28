<script lang="ts">
import { type FlabApi, sentence } from '../api.ts'
import More from '../form/More.svelte'
import Row from '../form/Row.svelte'
import type { ReadyProduct } from '../ready.ts'
import AddProduct from '../setup/AddProduct.svelte'
import ChangeProduct from '../setup/ChangeProduct.svelte'
import LocateForm from '../setup/LocateForm.svelte'
import type { Page } from '../setup/page.svelte.ts'
import { byProduct } from '../setup/todos.ts'
import { visibly } from '../visibly.ts'

interface Props {
  api: FlabApi
  page: Page
  /** A folder that an address gave for a new one. */
  folder: string
  /** A conversation in which an agent sets up the checks. */
  onAsk(product: string): void
}

const { api, page, folder, onAsk }: Props = $props()

const now = $derived(page.now)
/** What has to be there before a product can be. */
const waits = $derived(!now.flab ? 'your Flab repository' : now.git.ok ? undefined : 'your name in Git')

function stateOf(rows: ReadyProduct[]): string | undefined {
  if (rows.some((row) => row.problem)) return 'Has a problem'
  return rows.every((row) => row.folder) ? undefined : 'Folder missing'
}

/** What is wrong with any of its repositories, each said once. */
const problemsOf = (rows: ReadyProduct[]) => [
  ...new Set(rows.flatMap((row) => (row.problem ? [row.problem] : []))),
]
const checksOf = ({ checks }: ReadyProduct) =>
  checks.length === 0 ? 'No checks' : checks.length === 1 ? '1 check' : `${checks.length} checks`
</script>

{#if waits}
  <div class="card">
    <p>First, Flab needs {waits}.</p>
    <div class="buttons"><a class="button main" href="#setup">Open Setup</a></div>
  </div>
{:else}
  <ul class="card rows" aria-label="Products">
    {#each byProduct(now.products) as rows (rows[0].name)}
      {const product = $derived(rows[0])}
      {const broken = $derived(rows.some((row) => row.problem))}
      {const key = $derived(`product-${product.name}`)}
      <Row
        {key}
        title={product.name}
        value={broken ? undefined : checksOf(product)}
        state={stateOf(rows)}
        tone={broken ? 'bad' : 'attention'}
        open={page.open === key}
        fresh={page.saved[key]}
        onToggle={() => page.toggle(key)}
      >
        {#each problemsOf(rows) as problem (problem)}
          <p class="note">{sentence(visibly(problem))}</p>
        {/each}
        {#if !broken}
          {#each rows.filter((row) => !row.folder && row.repository) as row (row.repository)}
            <LocateForm ready={page.ready} {now} product={row} wisher={page.wisher} />
          {:else}
            <ChangeProduct
              {api}
              {product}
              wisher={page.wisher}
              onDone={() => void page.close(key)}
              onAsk={() => onAsk(product.name)}
            />
          {/each}
        {/if}
        <More>
          <dl class="facts small">
            {#each rows as row (row.repository)}
              {#if row.folder}<dt>Folder</dt><dd><code>{visibly(row.folder)}</code></dd>{/if}
              {#if row.repository}<dt>Repository</dt><dd><code>{visibly(row.repository)}</code></dd>{/if}
            {/each}
            <dt>File</dt>
            <dd><code>{visibly(product.file)}</code></dd>
            {#if product.automations}<dt>Automations</dt><dd>{product.automations}, which Flab doesn’t start yet</dd>{/if}
            {#if product.elsewhere}<dt>Start elsewhere</dt><dd>{product.elsewhere}</dd>{/if}
          </dl>
        </More>
      </Row>
    {/each}
    <Row
      key="new"
      title="Add a product"
      open={page.open === 'new' || now.products.length === 0}
      onToggle={() => page.toggle('new')}
    >
      <AddProduct ready={page.ready} {now} wisher={page.wisher} given={folder} onDone={() => (page.open = undefined)} />
    </Row>
  </ul>
{/if}
