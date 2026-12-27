<script lang="ts">
/** Every thing that can be set up: what it is for, when it pays off, and a button that leads there. */
import type { FlabApi } from '../api.ts'
import type { ReadyConnector } from '../ready.ts'
import { visibly } from '../visibly.ts'
import AddProduct from './AddProduct.svelte'
import type { Actions } from './actions.ts'
import type { Page } from './page.ts'
import { byProduct, toDos } from './todos.ts'

const { api, page, actions }: { api: FlabApi; page: Page; actions: Actions } = $props()

const now = $derived(page.now)
const repository = $derived(now.flab ? undefined : 'your Flab repository')
const forProduct = $derived(repository ?? (now.git.ok ? undefined : 'Git’s name for you'))
const forChecks = $derived(now.products.length ? undefined : 'a product')
/** While the form to add one is under "To do", it is led to. */
const todoProduct = $derived(
  toDos(now).some(({ part }) => part === 'product') &&
    !now.products.some((one) => !one.folder && one.repository),
)
/** With one product, the agent is told which. */
const onlyProduct = $derived.by(() => {
  const [only, ...others] = byProduct(now.products)
  return others.length === 0 ? only?.[0].name : undefined
})
const hasDaily = $derived(now.settings.values.daily_file.set)

const connectorAbout: Record<string, string> = {
  github:
    'Issues and pull requests of GitHub, on your pages and in conversations. Worth it if your work is written down there.',
  forgejo:
    'Issues and pull requests of a Forgejo server, such as Codeberg. Public repositories need no sign-in.',
  forkline:
    'The agents that work on Forkline, seen and answered from here. Worth it if you have some there.',
}

const ORDER = Object.keys(connectorAbout)
const placeOf = (one: ReadyConnector) =>
  one.builtin && ORDER.includes(one.name) ? ORDER.indexOf(one.name) : ORDER.length
const connectors = $derived(
  api.connections
    ? now.connectors.filter((one) => !one.problem).sort((a, b) => placeOf(a) - placeOf(b))
    : [],
)
const about = (connector: ReadyConnector) =>
  (connector.builtin ? connectorAbout[connector.name] : undefined) ??
  'A connector from your Flab repository.'
const lacking = (connector: ReadyConnector) =>
  connector.programs.filter((one) => one.path === null).map(({ name }) => name)

function addProduct() {
  if (todoProduct) page.go('product')
  else page.toggle('add-product')
}
</script>

{#snippet needs(what: string)}
  <p class="small quiet">Needs {what} first.</p>
{/snippet}

<section class="card" aria-labelledby="setup-add">
  <h2 id="setup-add" class="panel-title" tabindex="-1">Add something new</h2>

  <h3>What you build, and how</h3>
  <ul class="rows flab-aligned">
    <li id="setup-add-product" tabindex="-1" aria-label="Product">
      <div class="facts">
        <p class="name"><b>Product</b></p>
        <p>Something you build, with its repository and checks. Add each one that Flab should work on.</p>
        {#if forProduct}{@render needs(forProduct)}{/if}
      </div>
      {#if !forProduct}
        <div class="flab-act buttons">
          <button aria-expanded={todoProduct ? undefined : page.open === 'add-product'} onclick={addProduct}>
            Add a product
          </button>
        </div>
      {/if}
      {#if page.open === 'add-product' && !todoProduct}
        <div class="below">
          <AddProduct ready={page.ready} {now} wisher={page.wisher} given={page.folder} onDone={() => page.close()} />
        </div>
      {/if}
    </li>
    <li aria-label="Checks for a product">
      <div class="facts">
        <p class="name"><b>Checks for a product</b></p>
        <p>Commands that Flab runs on each change, such as its tests. Worth it for every product.</p>
        {#if forChecks}{@render needs(forChecks)}{/if}
      </div>
      {#if !forChecks}
        <div class="flab-act buttons">
          <button onclick={() => page.go('checks')}>Change checks</button>
          <button aria-label="Ask an agent to set up checks" onclick={() => actions.askAgent('checks', onlyProduct)}>
            Ask an agent
          </button>
        </div>
      {/if}
    </li>
    <li aria-label="Factory">
      <div class="facts">
        <p class="name"><b>Factory</b></p>
        <p>
          The stages that work goes through: an agent, the checks, and your yes. Worth it for work
          that you do again and again.
        </p>
        {#if repository}{@render needs(repository)}{/if}
      </div>
      {#if !repository}
        <div class="flab-act buttons">
          <button onclick={() => actions.goTo('factories')}>Open Factories</button>
          <button aria-label="Ask an agent to make a factory" onclick={() => actions.askAgent('factory')}>
            Ask an agent
          </button>
        </div>
      {/if}
    </li>
    <!-- Flab starts nothing else by itself yet, so no other automation is offered. -->
    {#if actions.endOfDay}
      <li aria-label="The end of your day">
        <div class="facts">
          <p class="name"><b>The end of your day</b></p>
          <p>A conversation that closes your day, started by itself at a time that you choose.</p>
        </div>
        <div class="flab-act buttons">
          <button onclick={actions.endOfDay}>Set up the end of the day</button>
        </div>
      </li>
    {/if}
  </ul>

  {#if connectors.length}
    <h3 id="setup-add-connection" tabindex="-1">From elsewhere</h3>
    <ul class="rows flab-aligned">
      {#each connectors as connector (connector.name)}
        {const missing = $derived(lacking(connector))}
        <li aria-label={visibly(connector.title)}>
          <div class="facts">
            <p class="name"><b>{visibly(connector.title)}</b></p>
            <p>{about(connector)}</p>
            {#if missing.length}
              <p class="small quiet">Needs <code>{visibly(missing.join(', '))}</code>, which isn’t on this computer.</p>
            {/if}
          </div>
          <div class="flab-act buttons">
            <a class="button" href="#tools/connect/new/{encodeURIComponent(connector.name)}">
              Set up {visibly(connector.title)}
            </a>
          </div>
        </li>
      {/each}
    </ul>
  {/if}

  <h3>Your own pages and more</h3>
  <ul class="rows flab-aligned">
    {#if api.edits}
      <li aria-label="Tool or panel">
        <div class="facts">
          <p class="name"><b>Tool or panel</b></p>
          <p>A panel that shows what you choose, or a tool that an agent writes for you. For what Flab doesn’t show yet.</p>
          {#if repository}{@render needs(repository)}{/if}
        </div>
        {#if !repository}
          <div class="flab-act buttons">
            <a class="button" href="#tools/new">Make a panel</a>
            <a class="button" href="#tools/ask" aria-label="Ask an agent for a tool">Ask an agent</a>
          </div>
        {/if}
      </li>
    {/if}
    {#if actions.newWorkspace}
      <li aria-label="Workspace">
        <div class="facts">
          <p class="name"><b>Workspace</b></p>
          <p>A page of your own with the panels that you want side by side, for one job or one product.</p>
        </div>
        <div class="flab-act buttons">
          <button onclick={actions.newWorkspace}>New workspace</button>
        </div>
      </li>
    {/if}
    {#if api.added}
      <li aria-label="Extension">
        <div class="facts">
          <p class="name"><b>Extension</b></p>
          <p>Tools, connectors and more that others made. You see what each may do before you take it.</p>
        </div>
        <div class="flab-act buttons">
          <a class="button" href="#tools/others">Extensions of others</a>
        </div>
      </li>
    {/if}
    <li aria-label="Daily file">
      <div class="facts">
        <p class="name"><b>Daily file</b></p>
        <p>If you keep a Markdown file for each day, Today shows its agenda and tasks. Flab only reads it.</p>
      </div>
      <div class="flab-act buttons">
        <a class="button" href="#settings/daily-file">{hasDaily ? 'Change your file' : 'Choose your file'}</a>
      </div>
    </li>
  </ul>
</section>
