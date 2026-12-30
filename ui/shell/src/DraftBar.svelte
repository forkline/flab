<script lang="ts">
/**
 * What there is to do with a workspace in the making: take back the last step, or keep all of it, the
 * tools and where they are. See decision 0099.
 */
import type { Drafting } from './drafting.svelte.ts'
import KeepBar from './KeepBar.svelte'
import { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  drafting: Drafting
  /** Where the person is already, so nothing has to lead there. */
  isThere?: boolean
  onKeep(): void
}

const { drafting, isThere = false, onKeep }: Props = $props()

const { draft } = $derived(drafting)
const kept = $derived(drafting.isKept ? draft?.kept : undefined)
const also = $derived.by(() => {
  const count = kept?.tools.length ?? 0
  return count === 0 ? '' : count === 1 ? ', and a tool' : `, and ${count} tools`
})
let low = $state<HTMLElement>()
// The bar comes and changes by itself, so no press that was meant for something else counts.
const steady = new Steady(
  () => {
    const { right, y } = low?.getBoundingClientRect() ?? new DOMRect()
    return [right, y].map(Math.round).join(' ')
  },
  () => false,
)
$effect(() => {
  void [low, drafting.isKept, drafting.canKeep, draft?.turn]
  steady.touch()
})
const press = (can: boolean | undefined, what: () => void) => (event: Event) => {
  if (steady.allows(event) && can && !drafting.busy) what()
}
const isOff = (can: boolean | undefined) => !can || drafting.busy || !steady.ready
</script>

{#if drafting.failed}
  <div class="failed" role="alert">
    <p>{visibly(drafting.failed)}</p>
    <button onclick={() => (drafting.failed = undefined)}>Hide</button>
  </div>
{/if}
<KeepBar bind:element={low} onMoved={() => steady.look()}>
  {#if kept}
    <p role="status"><strong>Kept.</strong> <span class="quiet">The workspace{also}</span></p>
    <button aria-disabled={isOff(true)} onclick={press(true, () => void drafting.takeBack())}>
      Take it back
    </button>
    {#if !isThere}<a class="button main" href="#{kept.name}">Open it</a>{/if}
  {:else}
    <p role="status"><strong>Not kept yet</strong></p>
    <button
      aria-disabled={isOff(draft?.can_undo)}
      onclick={press(draft?.can_undo, () => void drafting.undo())}
    >
      Undo
    </button>
    <button
      class="main"
      aria-disabled={isOff(drafting.canKeep)}
      onclick={press(drafting.canKeep, onKeep)}
    >
      Keep
    </button>
  {/if}
</KeepBar>

<style>
  .failed {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    padding: 8px var(--flab-space-panel);
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .failed p {
    flex: 1;
  }

  /* There is no room for it beside two buttons, and it is right above. */
  @media (width < 760px) {
    .quiet {
      display: none;
    }
  }
</style>
