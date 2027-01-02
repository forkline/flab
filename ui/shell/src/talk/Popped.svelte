<script lang="ts">
/**
 * A quiet button that opens a few choices or facts beside it, and that they close again: with
 * `Escape`, with a press elsewhere, or when the keyboard leaves. It never covers the field.
 */
import { type Snippet, tick, untrack } from 'svelte'
import { withKeyboard } from '../frames.ts'
import { handBack } from '../hands.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  /** What opens, for a screen reader. */
  label: string
  /** For a screen reader, before the words of the button. */
  about?: string | undefined
  title?: string | undefined
  /** Of the button. */
  look?: string
  /** An arrow after the words, because there is something to choose. */
  chooses?: boolean
  /** It closes when this changes, such as when a question comes. */
  closeOn?: string
  width?: number
  /** A key that was meant for a tool. */
  refuses?(event: Event): boolean
  onOpen?(): void
  words: Snippet
  children: Snippet<[close: () => void]>
  open?: boolean
}

let {
  id,
  label,
  about,
  title,
  look = '',
  chooses = false,
  closeOn = '',
  width = 320,
  refuses = () => false,
  onOpen,
  words,
  children,
  open = $bindable(false),
}: Props = $props()

let button: HTMLButtonElement
let panel = $state<HTMLElement>()

/** Above the field or below it, where there is more room. */
function place() {
  if (!panel || !open) return
  const own = button.getBoundingClientRect()
  const field = button.closest('.strip')?.querySelector('[data-field]')?.getBoundingClientRect()
  const isUnder = field && own.top >= field.bottom - 1
  const isIn = field && button.closest('[data-field]')
  const top = isUnder || isIn ? field.top : own.top
  const bottom = isIn ? field.bottom : own.bottom
  const above = top - 12
  const below = innerHeight - bottom - 12
  // Above the field, going below would cover it.
  const needs = field && bottom <= field.top ? 200 : 320
  const isBelow = above < Math.min(needs, below)
  const wide = Math.min(width, innerWidth - 16)
  panel.style.width = `${wide}px`
  const left = own.left + own.width / 2 > innerWidth / 2 && !isUnder ? own.right - wide : own.left
  panel.style.left = `${Math.max(8, Math.min(left, innerWidth - wide - 8))}px`
  panel.style.maxHeight = `${Math.max(0, Math.min(520, isBelow ? below : above))}px`
  panel.style.top = isBelow ? `${bottom + 6}px` : 'auto'
  panel.style.bottom = isBelow ? 'auto' : `${innerHeight - top + 6}px`
}

function close(back = false) {
  if (!open) return
  open = false
  if (back) handBack(button)
}

$effect(() => {
  if (!open) return
  untrack(() => {
    onOpen?.()
    void tick().then(() => {
      if (!panel) return
      if (!panel.matches(':popover-open')) panel.showPopover()
      place()
      const first = panel.querySelector<HTMLElement>('[data-first]')
      ;(first ?? panel).focus({ preventScroll: !first })
    })
  })
})
$effect(() => {
  void closeOn
  untrack(() => close())
})
// The field moves when what is around it does, and what is in here can get longer.
$effect(() => {
  if (!open || !panel) return
  const moved = new ResizeObserver(place)
  const field = button.closest('.strip')
  if (field) moved.observe(field)
  for (const part of panel.children) moved.observe(part)
  return () => moved.disconnect()
})
</script>

<svelte:window
  onresize={place}
  onscrollcapture={(event) => !panel?.contains(event.target as Node) && place()}
  onpointerdowncapture={(event) => {
    const at = event.target as Node
    if (!button.contains(at) && !panel?.contains(at)) close()
  }}
  onblur={() => withKeyboard() instanceof HTMLIFrameElement && close()}
/>

<div
  class="popped"
  onfocusout={({ currentTarget, relatedTarget }) => {
    if (relatedTarget && !currentTarget.contains(relatedTarget as Node)) close()
  }}
>
  <button
    bind:this={button}
    type="button"
    class={['opener', look, chooses && 'chooses']}
    aria-haspopup="dialog"
    aria-expanded={open}
    aria-controls={open ? id : undefined}
    {title}
    onclick={(event) => {
      if (open) close(true)
      else if (!refuses(event)) open = true
    }}
  >
    {#if about}<span class="hidden">{about}{look === 'icon' ? '' : ': '}</span>{/if}
    {@render words()}
  </button>
  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      bind:this={panel}
      {id}
      class="panel"
      popover="manual"
      role="dialog"
      aria-label={label}
      tabindex="-1"
      onkeydown={(event) => {
        if (event.key !== 'Escape') return
        event.preventDefault()
        event.stopPropagation()
        close(true)
      }}
    >
      {@render children(() => close(true))}
    </div>
  {/if}
</div>

<style>
  .popped {
    display: flex;
    min-width: 0;
  }

  .opener {
    /* What is hidden from the eye in it is placed within it, so it can’t widen the page. */
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    min-height: 32px;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
  }

  .opener:hover,
  .opener[aria-expanded='true'] {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .opener > :global(span:not(.hidden, .wraps)) {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .opener > :global(svg) {
    flex: none;
    width: 14px;
    height: 14px;
  }

  .chooses::after {
    content: '';
    flex: none;
    width: 6px;
    height: 6px;
    margin: -4px 3px 0 2px;
    border: solid currentColor;
    border-width: 0 1.8px 1.8px 0;
    rotate: 45deg;
  }

  /* The one line below the field, which says where it works. */
  .line {
    min-height: 24px;
    padding: 0 4px;
    font-size: 12.5px;
    font-weight: 400;
  }

  /* A word of a heading. */
  .heading {
    min-height: 0;
    padding: 0 4px;
    border-radius: 6px;
    color: var(--flab-text);
    font-size: inherit;
    line-height: inherit;
  }

  .heading.chooses::after {
    width: 8px;
    height: 8px;
    margin: -6px 4px 0 3px;
    color: var(--flab-text-quiet);
  }

  .line:hover {
    background: none;
    color: var(--flab-text);
  }

  .icon {
    display: grid;
    place-items: center;
    width: 36px;
    min-height: 36px;
    padding: 0;
  }

  .icon > :global(svg) {
    width: 18px;
    height: 18px;
    stroke-width: 3.5;
  }

  .hidden {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .panel {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 8px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: calc(var(--flab-shape-item) + 2px);
    background: var(--flab-panel);
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.2);
    color: var(--flab-text);
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }

  .panel:focus-visible {
    outline: none;
  }

  /* What is in it: headings, facts, and rows to press. */
  .panel :global(:is(h3, h4, legend)) {
    margin: 6px 10px 4px;
    padding: 0;
    color: var(--flab-text-quiet);
    font: inherit;
    font-size: 12px;
    font-weight: 600;
  }

  .panel :global(p) {
    padding: 4px 10px;
  }

  .panel :global(.pop-row) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    width: 100%;
    min-height: 34px;
    padding: 6px 10px;
    border-radius: 9px;
    background: none;
    font-size: inherit;
    font-weight: 400;
    text-align: left;
  }

  .panel :global(.pop-row:hover) {
    background: var(--flab-quiet);
    box-shadow: none;
  }

  .panel :global(.pop-row:has(input:checked)) {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
    font-weight: 600;
  }

  .panel :global(.pop-row small) {
    display: block;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    font-weight: 400;
  }

  .panel :global(hr) {
    margin: 6px 2px;
    border: 0;
    border-top: 1px solid var(--flab-line);
  }

  .panel :global(fieldset) {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  @media (pointer: coarse), (width < 760px) {
    .opener {
      min-height: 44px;
    }

    .icon {
      width: 44px;
    }

    .panel :global(.pop-row) {
      min-height: 44px;
    }
  }
</style>
