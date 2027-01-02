<script lang="ts">
/**
 * The next step of what a conversation changed, in the bar above it: commit, push, open the pull
 * request, look at it. It only opens the dialog, in which the person sees what goes where.
 */
import { untrack } from 'svelte'
import { on } from 'svelte/events'
import Icon from '../Icon.svelte'
import type { Kind, Outward } from './outward.svelte.ts'

interface Props {
  outward: Outward
  /** Changes when the files can have changed, or the person came back to this page. */
  sign: string
  onPress(): void
}

const { outward, sign, onPress }: Props = $props()

let button = $state<HTMLButtonElement>()
let isNarrow = $state(false)
$effect(() => {
  const bar = button?.parentElement
  if (!bar) return
  const sizes = new ResizeObserver(() => {
    isNarrow = bar.clientWidth < 620
  })
  sizes.observe(bar)
  return () => sizes.disconnect()
})

$effect(() => {
  void sign
  untrack(() => void outward.lookAgain())
})

// What GitHub said, for as long as somebody reads here. Flab asks less and less often, and then no more.
const isOut = $derived(outward.steps.some(({ kind, state }) => kind !== 'commit' && state === 'done'))
$effect(() => {
  void sign
  if (isOut) untrack(() => void outward.readChecks(false))
})
$effect(() => {
  const after = outward.checks?.again_after
  if (!after) return
  let off = () => {}
  const timer = setTimeout(() => {
    const read = () => {
      if (document.visibilityState !== 'visible') return
      off()
      void outward.readChecks(false)
    }
    off = on(document, 'visibilitychange', read)
    read()
  }, after * 1_000)
  return () => {
    clearTimeout(timer)
    off()
  }
})

const going: Record<Kind, string> = {
  commit: 'Committing…',
  push: 'Pushing…',
  pull_request: 'Opening…',
}
const steps: Record<Kind, string> = {
  commit: 'Commit',
  push: 'Push',
  pull_request: 'Open pull request',
}
const pictures: Record<Kind, string> = {
  commit: 'M3 12h5.5M15.5 12H21M12 8.5a3.5 3.5 0 100 7 3.5 3.5 0 000-7z',
  push: 'M12 20V7M6.5 12L12 6.5l5.5 5.5M5 3.5h14',
  pull_request:
    'M6 8.5v12M6 8.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5M18 15.5a2.5 2.5 0 100 5 2.5 2.5 0 000-5zM18 15.5V9a3 3 0 00-3-3h-3',
}

const { next, running, pull } = $derived(outward)
const says = $derived(
  running
    ? going[running]
    : next === 'view'
      ? pull
        ? `Pull request #${pull.number}`
        : 'View pull request'
      : next && steps[next],
)
const picture = $derived(pictures[running ?? (next === 'view' ? 'pull_request' : next) ?? 'commit'])

/** What the dot says, in words. */
const sees = $derived.by((): { look: 'bad' | 'good' | 'waits'; words: string } | undefined => {
  if (running) return
  if (outward.failed || outward.stop) return { look: 'bad', words: 'the last step didn’t go through' }
  if (next !== 'view' || !pull) return
  if (pull.state !== 'open') return { look: 'waits', words: pull.state }
  const checks = outward.checks?.checks ?? []
  const failed = checks.filter((check) => check.state === 'failed').length
  if (failed) return { look: 'bad', words: `${failed} ${failed === 1 ? 'check' : 'checks'} failed` }
  if (checks.some((check) => check.state === 'pending')) return { look: 'waits', words: 'checks run' }
  return checks.length ? { look: 'good', words: 'checks passed' } : undefined
})
const full = $derived(
  [says ?? 'Commit, push or open a pull request', sees?.words].filter(Boolean).join(', '),
)
</script>

{#if !outward.isNone}
  <button
    bind:this={button}
    class={['your-changes', says && !isNarrow && 'says']}
    data-outward
    aria-haspopup="dialog"
    aria-label={full}
    title={full}
    onclick={onPress}
  >
    <Icon path={picture} size={16} />
    {#if says && !isNarrow}<span class="words">{says}</span>{/if}
    {#if sees}<span class={['dot', sees.look]}></span>{/if}
  </button>
{/if}

<style>
  button {
    position: relative;
    display: inline-flex;
    flex: none;
    order: 2;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 36px;
    min-height: 32px;
    margin-left: auto;
    padding: 0 8px;
    background: none;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 500;
  }

  .says {
    border: 1px solid var(--flab-line);
    color: var(--flab-text);
  }

  .words {
    white-space: nowrap;
  }

  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 999px;
    background: var(--flab-text-quiet);
  }

  button:not(.says) .dot {
    position: absolute;
    top: calc(50% - 11px);
    left: calc(50% + 6px);
  }

  .bad {
    background: var(--flab-bad-text);
  }

  .good {
    background: var(--flab-good-text);
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      min-width: 44px;
      min-height: 44px;
    }
  }
</style>
