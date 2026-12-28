<script lang="ts">
/**
 * The end of a form that changes a file: the button that asks what would change, and in its place
 * what Flab would do, with the button that does it. Or why Flab refuses it.
 */
import { type Snippet, tick } from 'svelte'
import Words from '../form/Words.svelte'
import Plan from '../ReadyPlan.svelte'
import type { Wisher } from './now.svelte.ts'

interface Props {
  wisher: Wisher
  /** The id of the form. */
  at: string
  /** What the button says. */
  press: string
  /** What the button says that does it, once the person has seen what would change. */
  yes: string
  /** Another form of the page has the main button. */
  main?: boolean
  /** More buttons, after it. */
  children?: Snippet
}

const { wisher, at, press, yes, main = true, children }: Props = $props()

const asked = $derived(wisher.asked?.at === at ? wisher.asked : undefined)

async function leave() {
  wisher.asked = undefined
  await tick()
  document.getElementById(`${at}-ask`)?.focus()
}
</script>

{#if wisher.refused?.at === at}
  <p class="note" role="alert"><Words text={wisher.refused.words} /></p>
{/if}
{#if asked}
  <Plan
    plan={asked.plan}
    isNew={asked.isNew}
    busy={wisher.busy}
    {yes}
    onYes={() => void wisher.agree()}
    onNo={() => void leave()}
  />
{:else}
  <div class="buttons">
    <button id="{at}-ask" class={[main && 'main']}>{press}</button>
    {@render children?.()}
  </div>
{/if}
