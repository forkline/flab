<!-- Over a panel while its workspace is arranged: the tool goes on, and gets no click and no key. -->
<script lang="ts">
import { followsWords } from './arranging.svelte.ts'
import { type Board, type Opened, titleOf } from './board.svelte.ts'
import Icon from './Icon.svelte'

interface Props {
  board: Board
  slot: Opened
  /** Something moved a moment ago, and a press of the pointer doesn't count yet. */
  settling: boolean
  onKey(event: KeyboardEvent): void
  onPlace(): void
  onRemove(): void
  /** The pointer takes the panel by its name. */
  onDrag(event: PointerEvent): void
}

const { board, slot, settling, onKey, onPlace, onRemove, onDrag }: Props = $props()

const title = $derived(titleOf(slot))

const said = $derived(followsWords(board, slot))

/** A press of the pointer on what has just moved there was meant for something else. */
const counts = (event: MouseEvent) => event.detail === 0 || !settling
</script>

<div class={['cover', settling && 'settling']}>
  <div class="bar">
    <button
      class="handle"
      aria-label={title}
      aria-describedby="follows-{slot.id}"
      aria-keyshortcuts="Shift+ArrowLeft Shift+ArrowRight Shift+ArrowUp Shift+ArrowDown Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Enter Delete"
      onkeydown={onKey}
      onpointerdown={(event) => counts(event) && onDrag(event)}
      onclick={(event) => event.detail === 0 && onPlace()}
    >
      <span class="panel-title">{title}</span>
      <span class="follows" id="follows-{slot.id}">{said}</span>
    </button>
    <button
      class="press"
      aria-label="Place {title}"
      aria-haspopup="dialog"
      onclick={(event) => counts(event) && onPlace()}
    >
      Place
    </button>
    <button
      class="press"
      aria-label="Remove {title}"
      onclick={(event) => counts(event) && onRemove()}
    >
      <Icon path="M6 6l12 12M18 6L6 18" />
    </button>
  </div>
</div>

<style>
  .cover {
    position: absolute;
    inset: 0;
    z-index: 2;
    overflow: hidden;
    border: 2px dashed var(--flab-text-quiet);
    border-radius: var(--flab-shape-panel);
    /* What is below stays in sight, and is plainly not to be pressed. */
    background: color-mix(in srgb, var(--flab-panel) 55%, transparent);
  }

  .bar {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px;
    background: var(--flab-panel);
    border-bottom: 1px solid var(--flab-line);
  }

  .handle,
  .press {
    /* A bar, and not the round buttons of the theme. */
    border-radius: min(var(--flab-shape-button), 10px);
  }

  .handle {
    display: grid;
    flex: 1 1 140px;
    gap: 2px;
    justify-items: start;
    min-width: 0;
    padding: 4px 10px;
    text-align: left;
    cursor: grab;
    touch-action: none;
  }

  .follows {
    font-size: var(--flab-type-size-small);
    font-weight: 400;
    overflow-wrap: anywhere;
  }

  .press {
    display: grid;
    flex: none;
    place-items: center;
    min-width: 44px;
    padding: 0 10px;
  }

  .settling .press,
  .settling .handle {
    opacity: 0.55;
  }
</style>
