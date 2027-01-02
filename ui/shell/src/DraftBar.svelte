<script lang="ts">
/**
 * What there is to do with a workspace in the making: take back the last step, or keep all of it, the
 * tools and where they are. See decision 0099.
 */
import type { Drafting } from './drafting.svelte.ts'
import KeepBar from './KeepBar.svelte'
import { Steady } from './talk/steady.svelte.ts'
import { quoted, visibly } from './visibly.ts'

interface Props {
  drafting: Drafting
  /** Where the person is already, so nothing has to lead there. */
  isThere?: boolean
  /** The page has the workspace that was kept, so it can lead there. */
  isListed: boolean
  onKeep(): void
}

const { drafting, isThere = false, isListed, onKeep }: Props = $props()

const { draft } = $derived(drafting)
const kept = $derived(drafting.isKept ? draft?.kept : undefined)
const also = $derived.by(() => {
  const count = kept?.tools.length ?? 0
  return count === 0 ? '' : count === 1 ? ', and a tool' : `, and ${count} tools`
})
const list = new Intl.ListFormat('en', { type: 'conjunction' })
/** “Keep” is no yes to commands, so it says who will ask for one. */
const asks = $derived.by(() => {
  const names = drafting.tools.filter((tool) => tool.asks).map(({ title }) => quoted(title))
  if (names.length === 0) return ''
  return names.length === 1
    ? ` ${names[0]} runs commands, and asks you at its first one.`
    : ` ${list.format(names)} run commands, and each asks you at its first one.`
})
/** What “Keep” does beside the panels that are on the screen. */
const does = $derived.by(() => {
  if (drafting.isBehind) return '“Keep” waits until the newest version of each tool is shown here.'
  const [added, changed] = [true, false].map((isNew) =>
    drafting.tools.filter((tool) => tool.isNew === isNew).map(({ title }) => quoted(title)),
  ) as [string[], string[]]
  const says = [
    added.length > 0 && `adds ${list.format(added)} to your tools`,
    changed.length > 0 && `changes your ${changed.length > 1 ? 'tools' : 'tool'} ${list.format(changed)}`,
  ]
  const words = says.filter(Boolean).join(', and ')
  return words && `“Keep” ${words}.${asks}`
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
  void [low, drafting.canKeep, drafting.version, isListed]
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
{#if draft && !kept}
  {#if draft.changed && draft.name}
    <p class="failed" role="status">
      This workspace was changed outside of this draft. “Keep” puts the draft in its place.
    </p>
  {/if}
  {#if does}<p class="does">{does}</p>{/if}
{/if}
{#snippet redo()}
  {#if draft?.can_redo}
    <button aria-disabled={isOff(true)} onclick={press(true, () => void drafting.redo())}>
      Redo
    </button>
  {/if}
{/snippet}
<KeepBar bind:element={low} onMoved={() => steady.look()}>
  {#if kept}
    <p role="status"><strong>Kept.</strong> <span class="quiet">The workspace{also}</span></p>
    {@render redo()}
    <button aria-disabled={isOff(true)} onclick={press(true, () => void drafting.takeBack())}>
      Take it back
    </button>
    {#if !isThere && isListed}<a class="button main" href="#{kept.name}">Open it</a>{/if}
  {:else}
    <p role="status"><strong>Not kept yet</strong></p>
    <button
      aria-disabled={isOff(draft?.can_undo)}
      onclick={press(draft?.can_undo, () => void drafting.undo())}
    >
      Undo
    </button>
    {@render redo()}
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

  .does {
    flex: none;
    padding-left: 4px;
    color: var(--flab-text-quiet);
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }

  /* There is no room for it beside two buttons, and it is right above. */
  @media (width < 760px) {
    .quiet {
      display: none;
    }
  }
</style>
