<script lang="ts">
/** One quiet line below the field, once the context of the conversation gets full. */
import { type ContextUse, fullLine } from './context.ts'

interface Props {
  context: ContextUse | undefined
  /** How the engine is called. */
  engine: string
  isWorking: boolean
  /** Something has to be answered, which gets the room. */
  isAsked: boolean
}

const { context, engine, isWorking, isAsked }: Props = $props()

const line = $derived(fullLine(context, engine, isWorking))
</script>

<!-- Once for a screen reader, and not again with each number. -->
<p class="words" role="status">{line ? 'The context gets full.' : ''}</p>
{#if line && !isAsked}<p class="full">{line}</p>{/if}

<style>
  .full {
    margin: 0;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    margin: 0;
    clip-path: inset(50%);
  }

  /* The keyboard of a phone is open. What counts now is the field. */
  @media (height < 480px) {
    .full {
      display: none;
    }
  }
</style>
