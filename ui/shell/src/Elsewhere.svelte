<!-- On the button of the commands: how many need you where only they lead, see `elsewhere`. -->
<script lang="ts">
import { elsewhere } from './elsewhere.svelte.ts'
</script>

{#if elsewhere.count}<span class="elsewhere" aria-hidden="true">{elsewhere.count}</span>{/if}

<style>
  :global(button:has(> .elsewhere)) {
    position: relative;
  }

  .elsewhere {
    position: absolute;
    top: -4px;
    right: -4px;
    min-width: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: 12px;
    font-weight: 700;
    line-height: 20px;
    text-align: center;
  }
</style>
