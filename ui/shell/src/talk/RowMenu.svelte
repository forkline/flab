<script lang="ts" module>
export interface Item {
  words: string
  /** Such as the time that it means. */
  detail?: string | undefined
  does(event: MouseEvent): void
}

export interface Items {
  /** Said above them, and to a screen reader. */
  label?: string
  items: Item[]
}
</script>

<script lang="ts">
/**
 * What there is to do with one row of a list. There is only one for the whole list, beside the button
 * that opened it. It closes with `Escape`, `Tab`, a press elsewhere, and when the list moves.
 */
import { onMount } from 'svelte'
import { withKeyboard } from '../frames.ts'
import { byKey, handBack } from '../hands.ts'

interface Props {
  id: string
  label: string
  /** The button that opened it. */
  opener: HTMLElement
  /** Where the other button of the pointer was pressed. Without it, it stands at its button. */
  point?: { x: number; y: number } | undefined
  groups: Items[]
  onClose(): void
}

const { id, label, opener, point, groups, onClose }: Props = $props()

let menu: HTMLElement
const isOfKeys = byKey()
const width = 268

function place() {
  const { top, bottom, right } = point
    ? { top: point.y, bottom: point.y, right: point.x }
    : opener.getBoundingClientRect()
  const above = top - 14
  const below = innerHeight - bottom - 14
  const isBelow = below >= Math.min(menu.scrollHeight, above)
  const wide = Math.min(width, innerWidth - 16)
  menu.style.width = `${wide}px`
  // Beside a narrow list there is room to the right of the button.
  const left = point ? Math.min(point.x, innerWidth - wide - 8) : right - wide < 8 ? Math.min(right - 36, innerWidth - wide - 8) : right - wide
  menu.style.left = `${Math.max(8, left)}px`
  menu.style.maxHeight = `${Math.max(120, isBelow ? below : above)}px`
  menu.style.top = isBelow ? `${bottom + 4}px` : 'auto'
  menu.style.bottom = isBelow ? 'auto' : `${innerHeight - top + 4}px`
}

/** Once it is closed there is no row any more, so what is needed after that is read before. */
function close(does?: () => void) {
  const button = opener
  onClose()
  // Who goes through the list with keys is in it still.
  if (!does && !isOfKeys) return handBack(button)
  button.focus({ preventScroll: true })
  does?.()
}

const items = () => [...menu.querySelectorAll<HTMLElement>('[role=menuitem]')]

function press(event: KeyboardEvent) {
  const all = items()
  const at = all.indexOf(document.activeElement as HTMLElement)
  const to = {
    ArrowDown: (at + 1) % all.length,
    ArrowUp: (at <= 0 ? all.length : at) - 1,
    Home: 0,
    End: all.length - 1,
  }[event.key]
  if (to !== undefined) all[to]?.focus()
  else if (event.key === 'Escape' || event.key === 'Tab') close()
  else return
  event.preventDefault()
  event.stopPropagation()
}

onMount(() => {
  menu.showPopover()
  place()
  items()[0]?.focus({ preventScroll: true })
})
</script>

<svelte:window
  onresize={onClose}
  onscrollcapture={(event) => !menu?.contains(event.target as Node) && onClose()}
  onpointerdowncapture={(event) => {
    const pressed = event.target as Node
    // The button closes it itself.
    if (!menu.contains(pressed) && !opener.contains(pressed)) onClose()
  }}
  onblur={() => withKeyboard() instanceof HTMLIFrameElement && onClose()}
/>

<div
  bind:this={menu}
  {id}
  class="menu"
  popover="manual"
  role="menu"
  aria-label={label}
  tabindex="-1"
  onkeydown={press}
>
  {#each groups as { label: words, items }, at (at)}
    {#if at > 0}<hr>{/if}
    <!-- biome-ignore lint/a11y/useSemanticElements: a menu has groups, and no fields of a form. -->
    <div role="group" aria-label={words}>
      {#if words}<p aria-hidden="true">{words}</p>{/if}
      {#each items as { words, detail, does } (words)}
        <button
          type="button"
          role="menuitem"
          tabindex="-1"
          onclick={(event) => {
            const now = does
            close(() => now(event))
          }}
        >
          <span>{words}</span>
          {#if detail}<small>{detail}</small>{/if}
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 6px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: calc(var(--flab-shape-item) + 2px);
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.2);
    color: var(--flab-text);
    font-size: 13.5px;
  }

  button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 4px 10px;
    border-radius: var(--flab-shape-item);
    background: none;
    font-size: inherit;
    font-weight: 400;
    text-align: left;
  }

  button:hover {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  small,
  p {
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  small {
    font-variant-numeric: tabular-nums;
  }

  p {
    margin: 4px 10px 2px;
    font-weight: 600;
  }

  hr {
    margin: 6px 2px;
    border: 0;
    border-top: 1px solid var(--flab-line);
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      min-height: 44px;
    }
  }
</style>
