<script lang="ts">
/** What to write, and where, before the first run. */
interface Props {
  /** What Flab said when it looked for products, with the file it needs. */
  problem?: string
  /** Opens Setup, which adds one. Missing with sample data. */
  onSetUp?: (() => void) | undefined
  /** There is no Flab repository yet, which Setup makes, so what Flab said of that isn't needed. */
  noRepository?: boolean
  onLookAgain(): void
}

const { problem, onSetUp, noRepository = false, onLookAgain }: Props = $props()
/** What the page can't put right, such as a mistake in a file. */
const said = $derived(noRepository ? undefined : problem)

const settings = `{
  "flab_repository": "/home/you/flab",
  "repositories": {
    "github.com/acme/shop": "/home/you/shop"
  }
}`

const product = `name: shop
repositories: [github.com/acme/shop]
checks: { test: npm test }`

const factory = `name: feature
start: build
stages:
  build:
    worker: builder
    checks: [test]
    next: { passed: ship, failed: build }
  ship:
    ask: Accept this change?
    next: { accept: done, reject: build }`

const worker = `---
engine: opencode
model: provider/model
---
Implement the work item. Add a test that fails without your change.`
</script>

<section aria-labelledby="no-product">
  <h2 id="no-product" class="panel-title">
    {said ? 'Flab can’t read your products yet' : 'There is no product yet'}
  </h2>
  {#if said}
    <p class="problem" role="status">{said}</p>
  {/if}
  <p>
    A product is something you build, and a factory says how work on it gets done.{onSetUp
      ? ' Setup adds your first product.'
      : ''}
  </p>
  {#if onSetUp}<button class="open" onclick={onSetUp}>Open Setup</button>{/if}
  <details open={!onSetUp}>
    <summary>Or write the files yourself</summary>
    <ol>
      {#if !onSetUp}
        <li>
          <h3>Where things are on this computer</h3>
          <p class="small quiet">In settings.json in Flab’s data folder.</p>
          <pre>{settings}</pre>
        </li>
      {/if}
      <li>
        <h3>A product</h3>
        <p class="small quiet">In products/shop/product.yaml in your Flab repository.</p>
        <pre>{product}</pre>
      </li>
      <li>
        <h3>A factory</h3>
        <p class="small quiet">In factories/feature/factory.yaml in your Flab repository.</p>
        <pre>{factory}</pre>
      </li>
      <li>
        <h3>Its worker</h3>
        <p class="small quiet">
          In factories/feature/workers/builder.md. Put a model there that your engine knows.
        </p>
        <pre>{worker}</pre>
      </li>
    </ol>
    <p>
      Commit your Flab repository, because Flab reads factories from its latest commit. Then run
      <code>flab check</code> in it, which finds mistakes in these files.
    </p>
    <button onclick={onLookAgain}>Look again</button>
  </details>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 14px;
    align-content: start;
    justify-items: start;
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
    padding: var(--flab-space-panel);
    border: var(--flab-shape-border) solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  details,
  summary {
    width: 100%;
  }

  summary {
    min-height: 44px;
    cursor: pointer;
  }

  .open {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  ol {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    width: 100%;
  }

  h3 {
    margin: 0;
    font-size: inherit;
    font-weight: 600;
  }

  pre {
    margin: 6px 0 0;
    padding: 10px 12px;
    overflow-x: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    line-height: 1.55;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }
</style>
