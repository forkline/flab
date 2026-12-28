<script lang="ts">
/** Flab in the applications menu. It isn't a thing to do, because Flab works without it. */
import { sentence } from '../api.ts'
import { visibly } from '../visibly.ts'
import type { Page } from './page.ts'
import Thing from './Thing.svelte'

const { page }: { page: Page } = $props()

const menu = $derived(page.now.menu)
let busy = $state(false)
/** What the last press said, if it has something to say. */
let said = $state<string>()

async function change(add: boolean) {
  if (busy) return
  busy = true
  said = undefined
  try {
    const { left } = await page.ready.menu(add)
    said = left.map(sentence).join(' ')
  } catch (error) {
    said = sentence(error instanceof Error ? error.message : String(error))
  }
  await page.lookAgain()
  busy = false
}
</script>

{#if menu}
  {const problem = $derived(said || (menu.problem && sentence(menu.problem)))}
  <h3>Your applications menu</h3>
  <ul class="rows things">
    <Thing
      key="menu"
      name="Flab in the applications menu"
      state={menu.added ? 'Added' : 'Not added'}
      tone={menu.added ? 'good' : 'quiet'}
    >
      {#if menu.added}
        {#if menu.program}<p>It starts <code>{visibly(menu.program)}</code></p>{/if}
        <p class="small quiet">The entry is <code>{visibly(menu.file)}</code></p>
      {:else}
        <p class="small quiet">Opens Flab with a click, like your other programs. It works without this too.</p>
      {/if}
      {#if problem}<p class="note" role="alert">{visibly(problem)}</p>{/if}
      {#snippet actions()}
        {#if menu.added || !menu.problem}
          <button aria-disabled={busy} onclick={() => change(!menu.added)}>
            {menu.added ? 'Remove from the menu' : 'Add to the menu'}
          </button>
        {/if}
      {/snippet}
    </Thing>
  </ul>
{/if}
