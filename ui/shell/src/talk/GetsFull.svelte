<script lang="ts">
/** One quiet line below the field, once the context of the conversation gets full. */
import { type ContextUse, fullLine } from './context.ts'

interface Props {
  context: ContextUse | undefined
  /** How the engine is called. */
  engine: string
  /** It can be from before the latest turn. */
  isOld: boolean
  /** Something has to be answered, which gets the room. */
  isAsked: boolean
}

const { context, engine, isOld, isAsked }: Props = $props()

const line = $derived(fullLine(context, engine, isOld))
</script>

<!-- Once for a screen reader, and not again with each number. -->
<p class="words" role="status">{line ? 'The context gets full.' : ''}</p>
<!-- It has the room of its longer words all the time, so that the field stays where it is when a
     turn begins and ends. -->
{#if line && !isAsked}
  <p class="full" data-room={fullLine(context, engine, true)}><span>{line}</span></p>
{/if}

<style>
  .full {
    display: grid;
    margin: 0;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }

  .full > span,
  .full::before {
    grid-area: 1 / 1;
    min-width: 0;
  }

  .full::before {
    visibility: hidden;
    content: attr(data-room);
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
