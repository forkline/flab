<script lang="ts">
import type { Right } from './rights.ts'
import { inFull } from './visibly.ts'

/** What a tool that an agent wrote may do once it is kept, for who wants to see all of it. */
interface Props {
  rights: readonly Right[]
  /** Those that the tool didn't have before, if this is a change of one. */
  fresh?: readonly Right[] | undefined
  /** Takes back the yes to the commands. Missing where there is none. */
  onWithdraw?: (() => void) | undefined
}

const { rights, fresh, onWithdraw }: Props = $props()
const isNew = $derived(new Set(fresh?.map(({ key }) => key)))
const before = $derived(rights.filter(({ key }) => !isNew.has(key)))
</script>

{#snippet list(some: readonly Right[])}
  <ul>
    {#each some as { key, words, exactly } (key)}
      <li>{words}{#if exactly}<pre>{inFull(exactly)}</pre>{/if}</li>
    {/each}
  </ul>
{/snippet}

<details>
  <summary>It may…{' '}{#if fresh?.length}<strong>{fresh.length} new</strong>{/if}</summary>
  {#if rights.length === 0}
    <p>It reads nothing from Flab, and asks for nothing.</p>
  {:else if fresh}
    {#if fresh.length > 0}<p>New in this change:</p>{@render list(fresh)}{/if}
    {#if before.length > 0}<p>As before:</p>{@render list(before)}{/if}
  {:else}
    {@render list(rights)}
  {/if}
  <p class="quiet">
    That is once you keep it. The preview only reads, and runs a command after your yes. What it writes
    stays in the preview, and it asks before anything else.
  </p>
  {#if onWithdraw}
    <p>
      You allowed the commands of the tools that are made here.
      <button onclick={onWithdraw}>Don’t allow them any more</button>
    </p>
  {/if}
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

  ul {
    display: grid;
    gap: 6px;
    padding-left: 20px;
    list-style: disc;
  }

  pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    overflow: clip;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }
</style>
