<script lang="ts">
/** How old a list of models is, or why there is nothing newer, and the button to have it asked. */
import { visibly } from '../visibly.ts'
import type { KnownModels } from './models.svelte.ts'

interface Props {
  /** The engine, as people know it. */
  engine: string
  known: KnownModels
  /** Has the engine say its models anew. */
  onAsk(): void
}

const { engine, known, onAsk }: Props = $props()

const when = (time: string) =>
  new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(Date.parse(time))
</script>

<div class="from small quiet" role="status">
  {#if known.problem}
    <p class="problem">{visibly(known.problem)}</p>
  {:else if known.list?.at}
    <p>{known.list.models.length} {known.list.models.length === 1 ? 'model' : 'models'}, as of {when(known.list.at)}</p>
  {/if}
  <button type="button" aria-disabled={known.asking} onclick={() => known.asking || onAsk()}>
    {known.asking ? 'Asking…' : known.list?.at ? 'Ask again' : `Ask ${visibly(engine)} for its models`}
  </button>
</div>

<style>
  .from {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    overflow-wrap: anywhere;
  }
</style>
