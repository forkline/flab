<script lang="ts">
/**
 * In the field: adds what the panels beside it have selected to the message, and names it. See
 * `docs/decisions/0057-the-field-is-flabs.md#what-goes-along`.
 */
import Icon from '../Icon.svelte'
import { exactly } from '../visibly.ts'
import { mostCards } from './drafts.svelte.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  id: string
  /** How many things are selected. */
  selected: number
  /** The titles of the cards that a press would make, once Flab has said them. */
  naming: { titles: readonly string[]; without: readonly string[]; failed: boolean } | undefined
  adding: boolean
  adds: Steady
  onAdd(event: MouseEvent): void
}

const { id, selected, naming, adding, adds, onAdd }: Props = $props()

const isTooMany = $derived(selected > mostCards)
/** What the button names. Nothing, as long as Flab hasn’t said. */
const titles = $derived(isTooMany ? [] : (naming?.titles ?? []))
const without = $derived(isTooMany ? [] : (naming?.without ?? []))
/** Once it was there, the button stays: a tool that selects and lets go would move all around it. */
let offered = $state(false)
$effect(() => {
  if (selected > 0) offered = true
})
/** All that would be added, and what wouldn't, for the tooltip and a screen reader. */
const about = $derived(
  [
    isTooMany && `${selected} things are selected`,
    ...titles.map((title) => exactly(title)),
    ...without.map((reason) => `Not added: ${exactly(reason)}`),
  ]
    .filter(Boolean)
    .join('\n'),
)
</script>

{#if offered || selected > 0}
  <div class="adds">
    <button
      type="button"
      class="add"
      aria-disabled={!adds.ready ||
        adding ||
        selected === 0 ||
        isTooMany ||
        (titles.length === 0 && !naming?.failed)}
      aria-describedby={selected > 0 && about ? `${id}-names` : undefined}
      title={about || undefined}
      onclick={onAdd}
    >
      <Icon path="M12 5v14M5 12h14" size={15} />
      <span class="what">
        {#if isTooMany}
          At most {mostCards} at once
        {:else if titles.length === 1}
          <span class="words">Add </span>{exactly(titles[0] as string)}
        {:else if titles.length > 1}
          <span class="words">Add </span>{titles.length} things
        {:else}
          Add what is selected
        {/if}
      </span>
    </button>
    <span id="{id}-names" class="words">{about}</span>
  </div>
{/if}

<style>
  /* It has the room that the model and the mode leave, so what it names gives way before they do.
     Where only a few letters of it would be left, the plus stands alone. */
  .adds {
    container: adds / inline-size;
    position: relative;
    display: flex;
    flex: 1000 1 0;
    min-width: 32px;
    margin-left: -4px;
  }

  .add {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: min(100%, 360px);
    min-height: 32px;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
  }

  .add:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
    white-space: pre;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (pointer: coarse), (width < 760px) {
    .adds {
      min-width: 44px;
    }

    .add {
      justify-content: center;
      min-width: 44px;
      min-height: 44px;
    }
  }

  @container adds (width < 110px) {
    .what {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }
  }
</style>
