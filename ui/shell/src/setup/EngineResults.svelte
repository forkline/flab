<script lang="ts">
/** The engines on this computer, each with what its last try said. */
import More from '../form/More.svelte'
import Words from '../form/Words.svelte'
import type { ReadyEngine } from '../ready.ts'
import { visibly } from '../visibly.ts'
import type { Page } from './page.svelte.ts'
import { installed } from './todos.ts'

const { page }: { page: Page } = $props()

function wordFor({ name, tried }: ReadyEngine) {
  // Flab couldn't try it, or didn't let it be used. That says nothing about the engine.
  if (page.tries.elsewhere.has(name)) return 'Being tried…'
  if (page.tries.going.has(name)) return 'Starting it…'
  if (page.tries.why(name) !== undefined) return 'That didn’t work'
  if (!tried) return 'Not checked yet'
  return tried.ok ? 'Answered' : 'Didn’t answer'
}
</script>

<ul class="results" aria-label="Engines on this computer">
  {#each installed(page.now) as one (one.name)}
    {const isTried = $derived(page.tries.going.has(one.name))}
    {const refused = $derived(page.tries.why(one.name))}
    {const hasFailed = $derived(refused !== undefined || one.tried?.ok === false)}
    <li>
      <div class="line">
        <b>{visibly(one.title)}</b>
        <span role="status" class={['small', hasFailed && !isTried ? 'label bad' : 'quiet']}>
          {wordFor(one)}
        </span>
      </div>
      {#if hasFailed && !isTried}
        <div class="note">
          <p><Words text={refused ?? one.tried?.said ?? 'It didn’t answer.'} /></p>
          {#if refused === undefined && one.tried?.details}
            <More label="What it said"><pre>{visibly(one.tried.details)}</pre></More>
          {/if}
        </div>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .results,
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    gap: 6px;
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 4px 12px;
    min-height: 28px;
  }

  b {
    min-width: 0;
    font-weight: 600;
  }
</style>
