<script lang="ts">
import RightsList from './RightsList.svelte'
import type { Right } from './rights.ts'

/** What a tool that an agent wrote may do once it is kept, for who wants to see all of it. */
interface Props {
  rights: readonly Right[]
  /** Those that the tool didn't have before, if this is a change of one. */
  fresh?: readonly Right[] | undefined
  /** Takes back the yes to the commands. Missing where there is none. */
  onWithdraw?: (() => void) | undefined
}

const { rights, fresh, onWithdraw }: Props = $props()
</script>

<details>
  <summary>It may…{' '}{#if fresh?.length}<strong>{fresh.length} new</strong>{/if}</summary>
  <RightsList {rights} {fresh} {onWithdraw} />
</details>

<style>
  details {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }

  details > :global(* + *) {
    margin-top: 6px;
  }

  strong {
    padding: 1px 8px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
