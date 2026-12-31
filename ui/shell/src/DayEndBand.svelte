<script lang="ts">
/**
 * One line of Flab's own on Today, above the panels, whichever of them are open: a start of today that
 * came to nothing, or else that the last day ended without eod. Flab draws it, because no tool may
 * read what eod is.
 */
import { readWhen, startOfDay } from '@forkline/flab-tool/when'
import { onDestroy, untrack } from 'svelte'
import type { EndOfDay, FlabApi } from './api.ts'
import { eodChanges } from './eod.svelte.ts'
import { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  /** Whether there is a line is known, or can't be. */
  onRead?: () => void
}

const { api, onRead }: Props = $props()
const day = untrack(() => api.endOfDay)

let shown = $state.raw<EndOfDay>()
let now = $state(Date.now())
let busy = $state(false)

async function look() {
  try {
    shown = await day?.read()
    now = Date.now()
  } catch {
    // The page says itself that Flab doesn't answer.
  }
  onRead?.()
}

$effect(() => {
  eodChanges.count
  void untrack(look)
})
const timer = setInterval(() => document.visibilityState === 'visible' && void look(), 15_000)
onDestroy(() => clearInterval(timer))

function nameOf(missed: string) {
  const then = readWhen(missed)?.start
  if (then === undefined) return missed
  const today = startOfDay(now)
  // A day can be 23 or 25 hours long.
  if (then < today && today - then < 36 * 3_600_000) return 'Yesterday'
  const words = { weekday: 'long', day: 'numeric', month: 'short' } as const
  return new Intl.DateTimeFormat('en-GB', words).format(then)
}

/** Never both. */
const wanted = $derived.by(() => {
  const refused = shown?.refused
  if (refused && shown?.own) {
    const why = (refused.why ?? 'Flab didn’t see whether it did').replace(/\.$/, '')
    return { words: `eod didn’t start: ${visibly(why)}.`, refused: true as const }
  }
  const missed = shown?.missed
  return missed ? { words: `${nameOf(missed)} ended without eod.`, missed } : undefined
})

let box = $state<HTMLElement>()
let line = $state.raw<typeof wanted>()

const arrived = performance.now()
/**
 * It comes after the page, and takes room. So it doesn't come or go while a pointer is over what it
 * would move. Right after the page, nobody is about to press anything yet.
 */
const moves = () =>
  performance.now() - arrived > 1_000 &&
  matchMedia('(hover: hover)').matches &&
  box?.parentElement?.querySelector('.slots:hover') !== null

$effect(() => {
  const next = wanted
  let retry: ReturnType<typeof setTimeout> | undefined
  const draw = () => {
    if ((line === undefined) !== (next === undefined) && untrack(moves)) {
      retry = setTimeout(draw, 250)
    } else line = next
  }
  untrack(draw)
  return () => clearTimeout(retry)
})

/**
 * Its buttons can appear under a finger that was about to press something else. Where they are is
 * where they are in the page, so that scrolling to them, as `Tab` does, doesn't move them.
 */
const steady = new Steady(
  () => String((box?.offsetTop ?? 0) + (box?.offsetHeight ?? 0)),
  () => false,
)

/** What comes or grows above it moves it, such as a sentence below the title, which may arrive late. */
function followPlace(element: HTMLElement) {
  // What it is in has no box of its own, so the title and what is below it are beside that.
  const around = element.parentElement as HTMLElement
  const page = around.parentElement as HTMLElement
  const sizes = new ResizeObserver(() => steady.look())
  const watch = () => {
    for (const one of [...page.children, ...around.children]) sizes.observe(one)
    steady.look()
  }
  const parts = new MutationObserver(watch)
  for (const one of [page, around]) parts.observe(one, { childList: true })
  watch()
  return () => {
    parts.disconnect()
    sizes.disconnect()
  }
}
const what = $derived(line?.words)
$effect(() => {
  if (what) untrack(() => steady.touch())
})

async function act(event: Event, run: () => Promise<unknown>) {
  if (busy || !steady.allows(event)) return
  busy = true
  try {
    await run()
  } catch {
    // Why is in the line, after the next look.
  }
  eodChanges.count += 1
  busy = false
}
</script>

<!-- Where the buttons are changes with the window, so they wait again. -->
<svelte:window onfocus={() => void look()} onresize={() => line && steady.touch()} />

<section
  bind:this={box}
  {@attach followPlace}
  class={['band', line?.refused && 'refused']}
  aria-label="eod"
  hidden={!line}
>
  {#if day && line}
    <p role="status">{line.words}</p>
    <div class="buttons">
      {#if line.refused}
        <button
          type="button"
          class="small"
          aria-disabled={!steady.ready || busy}
          onclick={(event) =>
            act(event, async () => {
              if (shown?.refused && shown.own) await day.start(shown.press, shown.own.set_at)
            })}
        >
          Run it now
        </button>
      {/if}
      <button
        type="button"
        class="small"
        aria-disabled={!steady.ready || busy}
        onclick={(event) =>
          act(event, () => (line?.missed ? day.dismiss(line.missed) : day.dismissStart()))}
      >
        Dismiss
      </button>
    </div>
  {/if}
</section>

<style>
  .band {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 20px;
    padding: 8px var(--flab-space-panel);
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
  }

  .band[hidden] {
    display: none;
  }

  .refused {
    border-color: transparent;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  p {
    min-width: 0;
    max-width: var(--flab-reading-width);
    margin: 0;
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
