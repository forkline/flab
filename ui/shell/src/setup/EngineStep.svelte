<script lang="ts">
/** The step for an engine: get one, choose one that is here, or see that it answers. */
import More from '../form/More.svelte'
import Told from '../form/Told.svelte'
import Words from '../form/Words.svelte'
import { visibly } from '../visibly.ts'
import type { Page } from './page.svelte.ts'
import { engineTitle, installed, mainEngine, missingChosen } from './todos.ts'

const { page }: { page: Page } = $props()

const now = $derived(page.now)
const engine = $derived(mainEngine(now))
const others = $derived(installed(now).filter((one) => one.name !== engine?.name))
const missing = $derived(missingChosen(now))
let looking = $state(false)

async function lookAgain() {
  if (looking) return
  looking = true
  await page.lookAgain()
  looking = false
}
</script>

{#if now.missing_engines.length}
  <p class="note" role="status">
    Your factories ask for {visibly(now.missing_engines.join(', '))}. Add the command under
    <code>engines</code> in {visibly(now.settings.file)}.
  </p>
{/if}
{#each missing as one, index (one.setting)}
  {const talks = $derived(one.setting === 'conversation.engine')}
  <div class="note">
    <p role="status">
      {#if one.set}
        {talks ? 'New conversations use' : 'Tools are made with'} {visibly(engineTitle(one.name))}, which
        isn’t on this computer.
      {:else}
        The model “{visibly(one.model ?? '')}” for {talks ? 'new conversations' : 'making tools'} is one
        of {visibly(engineTitle(one.name))}, which isn’t on this computer.
      {/if}
      {#if one.model !== undefined && engine}
        Another engine also clears {one.set ? `the model “${visibly(one.model)}”` : 'that model'}.
      {/if}
    </p>
    {#if engine}
      <button class={[index === 0 && 'main']} onclick={() => void page.use(one.setting, engine.name)}>
        Use {visibly(engineTitle(engine.name))} {talks ? 'for new conversations' : 'to make tools'}
      </button>
    {/if}
  </div>
{/each}
{#if engine}
  {#if engine.tried && !engine.tried.ok}
    <div class="note" role="status">
      <p><Words text={engine.tried.said ?? 'It didn’t answer.'} /></p>
      {#if engine.tried.details}
        <More label="What it said"><pre>{visibly(engine.tried.details)}</pre></More>
      {/if}
    </div>
  {/if}
  {#if page.wisher.refused?.at === `engine:${engine.name}`}
    <p class="note" role="alert"><Words text={page.wisher.refused.words} /></p>
  {/if}
  <p>Flab starts it and opens an empty session. No model is asked.</p>
  <div class="buttons">
    {#each [engine, ...others] as one, index (one.name)}
      <button
        class={[index === 0 && missing.length === 0 && 'main']}
        aria-disabled={!!page.trying}
        onclick={() => void page.check(one.name)}
      >
        {page.trying === one.name ? 'Starting it…' : `Check ${visibly(engineTitle(one.name))}`}
      </button>
    {/each}
  </div>
{:else}
  <ul class="ways">
    {#each now.engines as one (one.name)}
      <li>
        <b>{visibly(engineTitle(one.name))}</b>
        <Told text={one.install ?? ''} />
      </li>
    {/each}
  </ul>
  <div class="buttons">
    <button class="main" aria-disabled={looking} onclick={() => void lookAgain()}>
      {looking ? 'Looking…' : 'Check again'}
    </button>
  </div>
{/if}

<style>
  .ways {
    display: grid;
    gap: 12px;
  }
</style>
