<script lang="ts">
/**
 * What a preview would do, in a line of Flab's over the lower part of its panel. Nothing happened yet,
 * and nothing of it is a dialog: the person goes on looking at the preview. See decision 0015.
 */
import type { Would } from './host.ts'
import { Steady } from './talk/steady.svelte.ts'

interface Props {
  what: Would | undefined
  /** Whether the person pressed something for it, so that it may scroll into sight. */
  isAsked(): boolean
  answer(yes: boolean): void
  /** Somebody used the keyboard, and the button that it was on is gone. */
  onLeave(): void
}

const { what, isAsked, answer, onLeave }: Props = $props()

let root = $state<HTMLElement>()
const placeNow = () => {
  const { x, bottom } = root?.getBoundingClientRect() ?? {}
  return `${x} ${bottom}`
}
/** A tool can say at any moment what it would do, also under a finger that is about to press. */
const steady = new Steady(placeNow, () => false)
$effect(() => {
  if (!what) return
  if (isAsked()) root?.scrollIntoView({ block: 'nearest' })
  steady.touch()
  // What is around the panel can move it at any time, and then the buttons wait again.
  let next = requestAnimationFrame(function look() {
    steady.look()
    next = requestAnimationFrame(look)
  })
  return () => cancelAnimationFrame(next)
})

/** Such as a question of a few words, which has a line with what introduces it. */
const isShort = $derived(
  what?.text?.endsWith(':') &&
    what.exactly !== undefined &&
    what.exactly.length <= 80 &&
    !what.exactly.includes('\n'),
)

function press(event: Event, yes: boolean) {
  if (!what || !steady.allows(event)) return
  // In the press itself: a browser opens no window later.
  if (yes) what.press?.()
  answer(yes)
  // A click has no place to go back to, and the next one goes where the pointer is.
  if (event instanceof MouseEvent && event.detail === 0) onLeave()
}
</script>

<div bind:this={root} class={['over', !what && 'empty']}>
  <div class="would">
    <!-- Always there, so that a screen reader says it when it appears. -->
    <div class="words" role="status">
      {#if what}
        <p>
          <span class="why">A preview does nothing by itself.</span>
          It would <strong>{what.would}</strong>.
        </p>
        {#if isShort}
          <p class="small">{what.text} <q>{what.exactly}</q></p>
        {:else}
          {#if what.text}<p class="small">{what.text}</p>{/if}
          {#if what.exactly !== undefined}<pre>{what.exactly}</pre>{/if}
        {/if}
        {#if what.more}
          <p class="small">{what.more.label}</p>
          <pre>{what.more.text}</pre>
        {/if}
      {/if}
    </div>
    {#if what}
      <div class="buttons">
        <button aria-disabled={!steady.ready} onclick={(event) => press(event, false)}>
          {what.no ?? 'Leave it'}
        </button>
        {#if what.yes}
          <button class="yes" aria-disabled={!steady.ready} onclick={(event) => press(event, true)}>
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
    right: 10px;
    bottom: 10px;
    left: 10px;
    display: flex;
    flex-direction: column;
    container-type: inline-size;
    /* Never over the bar, which says that this is a preview. */
    max-height: calc(100% - 58px);
  }

  /* Still there for a screen reader, and nothing that anybody could press. */
  .empty {
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
    pointer-events: none;
  }

  .would {
    display: flex;
    align-items: center;
    gap: 10px 14px;
    min-height: 0;
    padding: 10px 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
    box-shadow: 0 4px 16px rgb(0 0 0 / 20%);
    animation: comes 0.2s ease-out;
  }

  .words {
    display: grid;
    flex: 1 1 auto;
    gap: 6px;
    min-width: 0;
    max-height: 100%;
    overflow: auto;
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 8px;
  }

  /* The buttons stay in sight, and the words above them scroll. */
  @container (width < 540px) {
    .would {
      flex-direction: column;
      align-items: stretch;
      padding-block: 8px;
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

  q {
    quotes: '“' '”';
  }

  pre {
    margin: 0;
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
