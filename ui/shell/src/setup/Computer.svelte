<script lang="ts">
/** All that Flab found and has set up, seen at once, and where each comes from. */
import type { FlabApi } from '../api.ts'
import { visibly } from '../visibly.ts'
import Elsewhere from './Elsewhere.svelte'
import Engines from './Engines.svelte'
import FlabForm from './FlabForm.svelte'
import GitForm from './GitForm.svelte'
import InMenu from './InMenu.svelte'
import Products from './Products.svelte'
import type { Page } from './page.ts'
import Thing from './Thing.svelte'
import { toDos } from './todos.ts'

const { api, page }: { api: FlabApi; page: Page } = $props()

const now = $derived(page.now)
const todo = $derived(new Set(toDos(now).map(({ part }) => part)))
/** How often "Look again" was pressed, for what is asked of the engines. */
let turn = $state(0)
let looking = $state(false)

async function lookAgain() {
  if (looking) return
  looking = true
  await page.lookAgain()
  turn += 1
  looking = false
}

const git = $derived(now.git)
const from = $derived(
  [...new Set([git.name_from, git.email_from].filter((file) => file !== null))],
)
</script>

<section class="card" aria-labelledby="setup-computer">
  <div class="flab-beside">
    <h2 id="setup-computer" class="panel-title">On this computer</h2>
    <button aria-disabled={looking} onclick={lookAgain}>{looking ? 'Looking…' : 'Look again'}</button>
  </div>

  <h3>Git and your Flab repository</h3>
  <ul class="rows things">
    <Thing key="git" name="Git’s name for you" state={git.ok ? 'Ready' : 'Needs a value'} tone={git.ok ? 'good' : 'attention'}>
      {#if git.name || git.email}
        <p>{visibly(git.name ?? 'No name')} &lt;{visibly(git.email ?? 'no email')}&gt;</p>
        {#each from as file (file)}<p class="small quiet">From <code>{visibly(file)}</code></p>{/each}
      {:else}
        <p class="small quiet">Git doesn’t know your name yet.</p>
      {/if}
      {#snippet actions()}
        {#if todo.has('git')}
          <button onclick={() => page.go('git')}>Set it up</button>
        {:else}
          <button aria-expanded={page.open === 'git'} onclick={() => page.toggle('git')}>Change</button>
        {/if}
      {/snippet}
      {#snippet below()}
        {#if page.open === 'git' && !todo.has('git')}
          <GitForm {now} wisher={page.wisher} onDone={() => page.close()} />
        {/if}
      {/snippet}
    </Thing>

    <Thing
      key="flab"
      name="Your Flab repository"
      state={now.flab ? 'Ready' : now.flab_problem ? 'Has a problem' : 'Not set up'}
      tone={now.flab ? 'good' : 'attention'}
    >
      {#if now.flab}
        <p><code>{visibly(now.flab)}</code></p>
        <p class="small quiet">Named in <code>{visibly(now.settings.file)}</code></p>
      {:else}
        <p class="small quiet">The folder where products and factories are written down.</p>
      {/if}
      {#snippet actions()}
        {#if todo.has('flab')}
          <button onclick={() => page.go('flab')}>Set it up</button>
        {:else}
          <button aria-expanded={page.open === 'flab'} onclick={() => page.toggle('flab')}>Change</button>
        {/if}
      {/snippet}
      {#snippet below()}
        {#if page.open === 'flab' && !todo.has('flab')}
          <FlabForm ready={page.ready} {now} wisher={page.wisher} onDone={() => page.close()} />
        {/if}
      {/snippet}
    </Thing>
  </ul>

  <Engines {api} {page} {turn} />
  <Products {api} {page} />
  <Elsewhere {api} {page} />
  <InMenu {page} />
</section>
