<script lang="ts">
/** Only what is needed and missing, in an order that works, and then the first run. */
import { visibly } from '../visibly.ts'
import AddProduct from './AddProduct.svelte'
import FirstRun from './FirstRun.svelte'
import FlabForm from './FlabForm.svelte'
import GitForm from './GitForm.svelte'
import LocateForm from './LocateForm.svelte'
import type { Page } from './page.ts'
import {
  engineTitle,
  installed,
  mainEngine,
  missingChosen,
  runnable,
  toDos,
} from './todos.ts'

interface Props {
  page: Page
  /** The first run was asked for, also if one has succeeded before. */
  wantsRun: boolean
  /** Without a product it goes on to the conversation that was asked for. */
  thenLook: boolean
  onStartRun(product: string, factory: string): void
}

const { page, wantsRun, thenLook, onStartRun }: Props = $props()

const now = $derived(page.now)
const todos = $derived(toDos(now))
/** The first that can be done now has the one main action. */
const main = $derived(todos.find((one) => !one.waits)?.part)
const unlocated = $derived(now.products.filter((one) => !one.folder && one.repository))
const engine = $derived(mainEngine(now))
const canRun = $derived(todos.length === 0 && runnable(now).length > 0 && installed(now).length > 0)
const showsRun = $derived(canRun && (!now.steps.ran || wantsRun))
</script>

<section class="card" aria-labelledby="setup-todo">
  <h2 id="setup-todo" class="panel-title">To do</h2>
  {#if thenLook}
    <p role="status">Once there is a product, Flab goes on to the conversation.</p>
  {/if}
  {#if todos.length === 0}
    <p>Nothing is left to do. Flab has all that it needs.</p>
    {#if showsRun}
      <section id="setup-first-run" class="form" tabindex="-1" aria-labelledby="first-run">
        <h3 id="first-run">A first run</h3>
        <FirstRun {now} wisher={page.wisher} {onStartRun} />
      </section>
    {/if}
  {:else}
    {#if wantsRun}<p role="status">A first run comes after these.</p>{/if}
    <ol class="todos">
      {#each todos as todo (todo.part)}
        <li id="setup-todo-{todo.part}" tabindex="-1" aria-labelledby="todo-{todo.part}">
          <h3 id="todo-{todo.part}">{todo.title}</h3>
          <p>{todo.why}</p>
          {#if todo.waits}
            <p class="quiet"><span class="label">Waits</span> After {todo.waits}.</p>
          {:else if todo.part === 'git'}
            <GitForm {now} wisher={page.wisher} main={main === 'git'} />
          {:else if todo.part === 'flab'}
            <FlabForm ready={page.ready} {now} wisher={page.wisher} main={main === 'flab'} />
          {:else if todo.part === 'engine'}
            {#if now.missing_engines.length}
              <p class="note" role="status">
                Your factories ask for engines that aren’t here: {visibly(now.missing_engines.join(', '))}.
                Add their commands to <code>engines</code> in {visibly(now.settings.file)}.
              </p>
            {/if}
            {#each missingChosen(now) as one (one.setting)}
              {const talks = $derived(one.setting === 'conversation.engine')}
              <p class="note" role="status">
                {#if one.set}
                  {talks ? 'New conversations are set to use' : 'Tools are set to be made with'}
                  {visibly(engineTitle(one.name))} in {visibly(now.settings.file)}, and it isn’t on this
                  computer.
                {:else}
                  The model “{visibly(one.model ?? '')}” for
                  {talks ? 'new conversations' : 'making tools'} has no engine of its own in
                  {visibly(now.settings.file)}, so it goes to {engineTitle(one.name)}, which isn’t on
                  this computer.
                {/if}
                {#if one.model !== undefined}
                  Using another engine also clears {one.set ? `the model “${visibly(one.model)}”` : 'that model'}.
                {/if}
              </p>
              {#if engine}
                <button
                  onclick={() => void (talks ? page.useEngine(engine.name) : page.useMaker(engine.name))}
                >
                  Use {engineTitle(engine.name)} {talks ? 'for new conversations' : 'to make tools'}
                </button>
              {/if}
            {/each}
            {#if engine}
              {#if engine.tried && !engine.tried.ok}
                <p class="note">
                  {visibly(engine.tried.said ?? 'It didn’t answer.')} All that it said is under
                  Engines, below.
                </p>
              {/if}
              <div class="buttons">
                {#each installed(now) as one (one.name)}
                  <button
                    class={[main === 'engine' && one.name === engine.name && 'main']}
                    aria-disabled={!!page.trying}
                    onclick={() => void page.check(one.name)}
                  >
                    {page.trying === one.name ? 'Starting it…' : `Check ${engineTitle(one.name)}`}
                  </button>
                {/each}
              </div>
              <p class="small quiet">It starts it and opens one session. No model is asked.</p>
              {#if page.wisher.refused?.at === `engine:${engine.name}`}
                <p class="note" role="alert">{visibly(page.wisher.refused.words)}</p>
              {/if}
            {:else}
              <ul class="install">
                {#each now.engines as one (one.name)}
                  <li><b>{visibly(engineTitle(one.name))}</b>: {visibly(one.install ?? '')}</li>
                {/each}
              </ul>
              <button class={[main === 'engine' && 'main']} onclick={() => void page.lookAgain()}>
                Look again
              </button>
            {/if}
          {:else if unlocated.length}
            {#each unlocated as product, index (`${product.name}\n${product.repository}`)}
              <LocateForm ready={page.ready} {now} {product} wisher={page.wisher} main={main === 'product' && index === 0} />
            {/each}
          {:else}
            <AddProduct ready={page.ready} {now} wisher={page.wisher} main={main === 'product'} given={page.folder} />
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
</section>
