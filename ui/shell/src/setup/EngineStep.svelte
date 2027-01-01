<script lang="ts">
/** The step for an engine: get one, choose one that is here, or see which of them answer. */
import Told from '../form/Told.svelte'
import { visibly } from '../visibly.ts'
import EngineResults from './EngineResults.svelte'
import type { Page } from './page.svelte.ts'
import { engineTitle, installed, mainEngine, missingChosen, offered, pressToCheck, undecided } from './todos.ts'

const { page }: { page: Page } = $props()

const now = $derived(page.now)
const engine = $derived(mainEngine(now))
const found = $derived(installed(now))
/** Nothing is left that a press could try. */
const isBusy = $derived(found.every(({ name }) => page.tries.going.has(name)))
const missing = $derived(missingChosen(now))
const other = $derived(offered(now, page.tries.going))
/** Those whose answer would still change the engine of new conversations. */
const waited = $derived(undecided(now, page.tries.going))
const usual = $derived(found.find((one) => one.default))
const model = $derived(now.settings.values['conversation.model'])
const isNamed = $derived(now.settings.values['conversation.engine'].set || model.set)
let looking = $state(false)

async function lookAgain() {
  if (looking) return
  looking = true
  await page.lookAgain()
  looking = false
}
</script>

{#if now.missing_engines.length}
  <div class="note"><p role="status">
    Your factories ask for {visibly(now.missing_engines.join(', '))}. Add the command under
    <code>engines</code> in {visibly(now.settings.file)}.
  </p></div>
{/if}
{#each missing as one, index (one.setting)}
  {const talks = $derived(one.setting === 'conversation.engine')}
  <div class="note">
    <p role="status">
      {#if one.set}
        {talks ? 'New conversations use' : 'Tools are made with'} {visibly(engineTitle(now, one.name))}, which
        isn’t on this computer.
      {:else}
        The model “{visibly(one.model ?? '')}” for {talks ? 'new conversations' : 'making tools'} is one
        of {visibly(engineTitle(now, one.name))}, which isn’t on this computer.
      {/if}
      {#if one.model !== undefined && engine}
        Another engine also clears {one.set ? `the model “${visibly(one.model)}”` : 'that model'}.
      {/if}
    </p>
    {#if engine}
      <button class={[index === 0 && 'main']} onclick={() => void page.use(one.setting, engine.name)}>
        Use {visibly(engine.title)} {talks ? 'for new conversations' : 'to make tools'}
      </button>
    {/if}
  </div>
{/each}
{#if engine}
  <EngineResults {page} />
  {#if other}
    <div class="note">
      <p role="status">
        {#if waited.length > 0}
          {visibly(other.title)} answered.
          {waited.length === 1 ? `If ${visibly(waited[0]?.title ?? '')} answers too, new conversations use that one.` : 'If another one answers too, new conversations may use that one.'}
        {:else if usual}
          {visibly(other.title)} answered, but new conversations use {visibly(usual.title)}.
        {:else}
          {visibly(other.title)} answered, but new conversations don’t use it yet.
        {/if}
        {#if model.set}Another engine also clears the model “{visibly(String(model.value))}”.{/if}
      </p>
      <button class="main" onclick={() => void page.use('conversation.engine', other.name)}>
        Use {visibly(other.title)} for new conversations
      </button>
    </div>
  {/if}
  <p>
    Flab starts {found.length > 1 ? 'each of them' : 'it'} and opens an empty session. No model is asked.
    {#if found.length > 1}
      You can go on as soon as {isNamed && usual ? visibly(usual.title) : 'one'} answers.
    {/if}
  </p>
  <div class="buttons">
    <button
      class={[missing.length === 0 && !other && 'main']}
      aria-disabled={isBusy}
      onclick={() => {
        if (!isBusy) page.checkAll()
      }}
    >
      {isBusy ? 'Checking…' : pressToCheck(now)}
    </button>
  </div>
{:else}
  <ul class="ways">
    {#each now.engines as one (one.name)}
      <li>
        <b>{visibly(one.title)}</b>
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
