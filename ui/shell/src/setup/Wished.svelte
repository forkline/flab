<script lang="ts">
/** Below the button that asked: why Flab refuses it, or what it would do. */
import { tick } from 'svelte'
import Plan from '../ReadyPlan.svelte'
import { visibly } from '../visibly.ts'
import type { Wisher } from './now.svelte.ts'

const { wisher, at }: { wisher: Wisher; at: string } = $props()

async function leave() {
  wisher.asked = undefined
  await tick()
  document.getElementById(`${at}-ask`)?.focus()
}
</script>

{#if wisher.refused?.at === at}
  <p class="note" role="alert">{visibly(wisher.refused.words)}</p>
{/if}
{#if wisher.asked?.at === at}
  <Plan
    plan={wisher.asked.plan}
    isNew={wisher.asked.isNew}
    busy={wisher.busy}
    onYes={() => void wisher.agree()}
    onNo={() => void leave()}
  />
{/if}
