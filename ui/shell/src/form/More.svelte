<script lang="ts">
/** What few need, one press away: “More options” for fields, and “Details” for facts. */
import type { Snippet } from 'svelte'

interface Props {
  label?: string
  open?: boolean
  children: Snippet
}

let { label = 'Details', open = $bindable(false), children }: Props = $props()
</script>

<details class="more" bind:open>
  <summary>{label}</summary>
  <div class="inside">{@render children()}</div>
</details>

<style>
  /* Its line is higher than its words, so at the end of a card it would leave too much below. */
  .more:last-child:not([open]) {
    margin-bottom: -12px;
  }

  summary {
    width: fit-content;
    min-height: 44px;
    align-content: center;
    cursor: pointer;
    color: var(--flab-text-quiet);
    font-weight: 600;
  }

  .inside {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
    padding-top: 4px;
  }
</style>
