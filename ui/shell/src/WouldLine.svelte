<script lang="ts">
/**
 * What a preview would do, in a line of Flab's over the lower part of its panel. Nothing happened yet,
 * and nothing of it is a dialog: the person goes on looking at the preview. See decision 0015.
 *
 * Most of its words are the tool's. So they stay in a box that they can't leave, and the button that
 * does it counts only after the person had all of them in sight.
 */
import type { Would } from './host.ts'
import { Steady } from './talk/steady.svelte.ts'
import Values from './Values.svelte'
import { inFull } from './visibly.ts'

interface Props {
  what: Would | undefined
  /** Whether the person pressed something for it, so that it may scroll into sight. */
  isAsked(): boolean
  answer(yes: boolean): void
  /** Somebody used the keyboard, and the button that it was on is gone. */
  onLeave(): void
  /** Opens the preview where there is more room. Missing where it already is. */
  onLarge?: (() => void) | undefined
}

const { what, isAsked, answer, onLeave, onLarge }: Props = $props()

let root = $state<HTMLElement>()
let words = $state<HTMLElement>()
let start = $state<HTMLElement>()
let end = $state<HTMLElement>()
let buttons = $state<HTMLElement>()
/** Whether the first and the last of the words were in sight. */
let sawStart = $state(false)
let sawEnd = $state(false)
const seen = $derived(sawStart && sawEnd)
/** They weren't at first, so the line says why the button waits. */
let isPartly = $state(false)
/** They have more than the room here, so they scroll. */
let isLong = $state(false)
/** That is no way to read it, and where the preview is large there is more room. */
const goesLarge = $derived(isLong && onLarge !== undefined && what?.yes !== undefined)

const placeNow = () => {
  const { x, bottom } = root?.getBoundingClientRect() ?? {}
  return `${x} ${bottom} ${goesLarge}`
}
/** A tool can say at any moment what it would do, also under a finger that is about to press. */
const steady = new Steady(placeNow, () => false)

/** By the boxes that it is in, up to the window, since each of them can scroll. */
function isInSight(mark: HTMLElement) {
  const at = mark.getBoundingClientRect()
  if (at.height === 0) return false
  let [top, bottom] = [0, innerHeight]
  for (let box = mark.parentElement; box; box = box.parentElement) {
    if (getComputedStyle(box).overflowY === 'visible') continue
    const { top: from, bottom: to } = box.getBoundingClientRect()
    ;[top, bottom] = [Math.max(top, from), Math.min(bottom, to)]
  }
  return at.top >= top - 1 && at.bottom <= bottom + 1
}

/** How far everything around it is scrolled. It changes when the person scrolls. */
function scrolled() {
  let sum = scrollY
  for (let box = root?.parentElement; box; box = box.parentElement) sum += box.scrollTop
  return sum
}

const isTooLong = () => words !== undefined && words.scrollHeight > words.clientHeight + 1

$effect(() => {
  if (!what) return
  ;[sawStart, sawEnd, isPartly, isLong] = [false, false, false, false]
  if (words) words.scrollTop = 0
  if (isAsked()) {
    root?.scrollIntoView({ block: 'nearest' })
    // Where even the line has no room, nobody reads it here, and the button is what they need.
    if (onLarge && what.yes && isTooLong()) buttons?.scrollIntoView({ block: 'nearest' })
  }
  steady.touch()
  let [was, wasAt] = [false, 0]
  // What is around the panel can move it at any time, and then the buttons wait again.
  let next = requestAnimationFrame(function look() {
    sawStart ||= start !== undefined && isInSight(start)
    sawEnd ||= end !== undefined && isInSight(end)
    if (!sawStart || !sawEnd) isPartly = true
    if (isTooLong()) isLong = true
    // What appears around the preview takes its room. The buttons stay in sight then, and only the
    // person scrolls them away.
    if (buttons) {
      if (was && !isInSight(buttons) && scrolled() === wasAt)
        buttons.scrollIntoView({ block: 'nearest' })
      ;[was, wasAt] = [isInSight(buttons), scrolled()]
    }
    steady.look()
    next = requestAnimationFrame(look)
  })
  return () => cancelAnimationFrame(next)
})

const exact = $derived(what?.exactly === undefined ? undefined : inFull(what.exactly))
/** Such as a question of a few words, which has a line with what introduces it. */
const isShort = $derived(
  what?.text?.endsWith(':') && exact !== undefined && exact.length <= 80 && !exact.includes('\n'),
)

function press(event: Event, yes: boolean) {
  if (!what || (yes && (!seen || goesLarge)) || !steady.allows(event)) return
  // In the press itself: a browser opens no window later.
  if (yes) what.press?.()
  answer(yes)
  // A click has no place to go back to, and the next one goes where the pointer is.
  if (event instanceof MouseEvent && event.detail === 0) onLeave()
}

function large(event: Event) {
  if (goesLarge && steady.allows(event)) onLarge?.()
}
</script>

<div bind:this={root} class={['over', !what && 'empty']}>
  <div class="would">
    <!-- Always there, so that a screen reader says it when it appears. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls then, so the keyboard has to reach it) -->
    <div class="words" role="status" bind:this={words} tabindex={isLong ? 0 : undefined}>
      {#if what}
        <div class="mark" bind:this={start}></div>
        <p>
          <span class="why">A preview does nothing by itself.</span>
          It would <strong>{what.would}</strong>.
        </p>
        {#if isShort}
          <p class="small">{what.text} <q>{exact}</q></p>
        {:else}
          {#if what.text}<p class="small">{what.text}</p>{/if}
          {#if exact !== undefined}<pre>{exact}</pre>{/if}
        {/if}
        {#if what.more}
          <p class="small">{what.more.label}</p>
          {#if what.more.text !== undefined}<pre>{inFull(what.more.text)}</pre>{/if}
          {#if what.more.values}<Values values={what.more.values} />{/if}
        {/if}
        <div class="mark" bind:this={end}></div>
      {/if}
    </div>
    {#if what}
      <div class="buttons" bind:this={buttons}>
        <!-- It keeps its place, so that nothing moves under a finger. -->
        {#if isPartly && what.yes && !goesLarge}
          <p class="small quiet" role="status">
            {seen ? 'That is all of it.' : 'Read to the end first.'}
          </p>
        {/if}
        <button aria-disabled={!steady.ready} onclick={(event) => press(event, false)}>
          {what.no ?? 'Leave it'}
        </button>
        {#if goesLarge}
          <button class="yes" aria-disabled={!steady.ready} onclick={large}>Open large</button>
        {:else if what.yes}
          <button
            class="yes"
            aria-disabled={!steady.ready || !seen}
            onclick={(event) => press(event, true)}
          >
            {what.yes}
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .over {
    position: absolute;
    right: 6px;
    bottom: 6px;
    left: 6px;
    display: flex;
    flex-direction: column;
    container-type: inline-size;
    /* Never over the bar, which says that this is a preview. */
    max-height: calc(100% - 54px);
  }

  /* Still there for a screen reader, and nothing that anybody could press. */
  .empty {
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
    pointer-events: none;
  }

  /* The words scroll in their own box, as high as this one at most. And whatever would leave that box
     all the same ends at the edge of this one. */
  .would {
    display: flex;
    align-items: center;
    gap: 10px 14px;
    min-height: 0;
    padding: 10px 12px;
    overflow: hidden;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    box-shadow: 0 4px 16px rgb(0 0 0 / 20%);
    animation: comes 0.2s ease-out;
  }

  .words {
    display: grid;
    flex: 1 1 auto;
    align-self: stretch;
    align-content: safe center;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  /* Before the first and after the last of them, without a gap of its own. */
  .mark {
    height: 1px;
  }

  .mark:first-child {
    margin-bottom: -7px;
  }

  .mark:last-child {
    margin-top: -7px;
  }

  .buttons {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    /* Not right at the edge of what scrolls. */
    scroll-margin: 6px;
  }

  /* As wide as the buttons, whatever it says. */
  .buttons p {
    width: 0;
    min-width: 100%;
    text-align: right;
  }

  /* The buttons stay in sight, and the words above them scroll. */
  @container (width < 540px) {
    .would {
      flex-direction: column;
      align-items: stretch;
      gap: 4px;
      padding-block: 5px;
    }

    /* The bar says that it is a preview, and what it would do has to be in sight. */
    .why {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }

    .words {
      flex: 0 1 auto;
      min-height: 2lh;
    }
  }

  /* A letter can have so many marks that they reach over the lines around it. */
  .words p {
    overflow: clip;
  }

  /* A box too, so that no quote in it can seem to be the end of it. */
  q {
    display: inline-block;
    max-width: 100%;
    padding: 0 5px;
    overflow: clip;
    border-radius: 4px;
    background: var(--flab-code);
    quotes: '“' '”';
    unicode-bidi: isolate;
  }

  pre {
    margin: 0;
    overflow: clip;
    unicode-bidi: isolate;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }

  @keyframes comes {
    from {
      opacity: 0;
      translate: 0 6px;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .would {
      animation: none;
    }
  }
</style>
