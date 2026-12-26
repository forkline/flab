<script lang="ts">
/**
 * Your own end of the day, in the panel “End of the day”. Flab draws it itself, and not the tool in
 * the panel: what is shown here is what the button sends, and only a press on Flab's page starts it.
 */
import type { Product, Ref } from '@forkline/flab-tool'
import { readWhen, startOfDay } from '@forkline/flab-tool/when'
import { onDestroy, untrack } from 'svelte'
import type { EndOfDay, FlabApi, OwnTime } from './api.ts'
import DayEndForm from './DayEndForm.svelte'
import DayEndState from './DayEndState.svelte'
import { eodChanges } from './eod.svelte.ts'
import { lastModeOf } from './talk/words.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  products: Product[]
  /** Whether the person set their own, which takes the place of the draft. Missing until read. */
  onOwn(own: boolean | undefined): void
  onShow(conversation: Ref): void
  /** A form of Flab's is open, so that no other one comes over it. */
  onForm(open: boolean): void
}

const { api, products, onOwn, onShow, onForm }: Props = $props()
const day = untrack(() => api.endOfDay)

let shown = $state.raw<EndOfDay>()
let problem = $state<string>()
let busy = $state(false)
let isOpen = $state(false)
let now = $state(Date.now())
let turn = 0

async function look() {
  if (!day) return
  const mine = ++turn
  try {
    const found = await day.read()
    if (mine !== turn) return
    shown = found
    now = Date.now()
    onOwn(found.own !== undefined || found.problem !== undefined)
  } catch {
    // The page says itself that Flab doesn't answer.
    if (mine === turn && !shown) onOwn(false)
  }
}

if (day) {
  $effect(() => {
    eodChanges.count
    void untrack(look)
  })
  // Somebody who waits for it to end sees that soon.
  const goes = $derived(shown?.today?.state === 'working' || shown?.today?.state === 'asking')
  $effect(() => {
    const every = goes ? 2_000 : 15_000
    const timer = setInterval(() => document.visibilityState === 'visible' && void look(), every)
    return () => clearInterval(timer)
  })
} else untrack(() => onOwn(false))

function open(to: boolean) {
  isOpen = to
  onForm(to)
  if (!to) void look()
}
onDestroy(() => isOpen && onForm(false))

const own = $derived(shown?.own)
const last = $derived(shown?.last)
const at = $derived(readWhen(last?.at)?.start)
const isToday = $derived(at !== undefined && at >= startOfDay(now))
const today = $derived(shown?.today)
const begun = $derived(today?.conversation)
const startedAt = $derived(readWhen(today?.at)?.start)
/** The engine asks less than it did when the person saved. */
const asksLess = $derived(
  (shown?.last_mode?.asks === 'never' && !own?.never_asked) ||
    (shown?.last_mode?.asks === 'files' && own?.asked_before_changes === true),
)
const started = $derived.by(() => {
  if (startedAt === undefined) return ''
  const by = last?.by?.who === 'flab' ? 'Started by itself' : 'Started'
  return `${by} ${startedAt >= startOfDay(now) ? 'today' : 'yesterday'} at ${clock(startedAt)}.`
})
const clock = (time: number) =>
  new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(time)
/** In the time zone that its time is in, so that it says the same hour as the line of the time. */
const dayAnd = (time: number, timeZone?: string) =>
  new Intl.DateTimeFormat('en-GB', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    hour: '2-digit',
    minute: '2-digit',
    ...(timeZone && { timeZone }),
  }).format(time)
const places = { copy: 'a private copy', folder: 'your folder', empty: 'an empty folder' }
/** Written down, and nobody saw what came of it. A start takes a moment. */
const isLost = $derived(
  last !== undefined && !last.conversation && !last.why && at !== undefined && now - at > 120_000,
)
/**
 * What didn’t start by itself stays said until something else is started. Why a press failed is
 * only of today.
 */
const didnt = $derived(
  last && at !== undefined && (last.by?.who === 'flab' || isToday) && (last.why || isLost)
    ? { why: last.why, at }
    : undefined,
)

function every({ days, at, timezone }: OwnTime) {
  const all = days.join()
  const on =
    all === 'mon,tue,wed,thu,fri'
      ? 'Monday to Friday'
      : days.length === 7
        ? 'every day'
        : `on ${days.map((day) => day.replace(/^./, (one) => one.toUpperCase())).join(', ')}`
  return `${on} at ${at} (${timezone})`
}

async function start() {
  if (busy || !day || !shown?.own) return
  busy = true
  problem = undefined
  try {
    await day.start(shown.press, shown.own.set_at)
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
  }
  eodChanges.count += 1
  await look()
  busy = false
}

</script>

<svelte:window onfocus={() => void look()} />

{#if shown}
  <div class={['own', !own && !shown.problem && 'unset']}>
    {#if shown.problem}
      <p class="attention" role="status">{visibly(shown.problem)}</p>
      <button type="button" class="small" onclick={() => open(true)}>Set it again</button>
    {:else if own}
      <p class="message">{visibly(own.message)}</p>
      <p class="small quiet about">
        To {visibly(own.engine)}{own.product ? `, about ${visibly(own.product)}` : ''}, in
        {places[own.place]}.
        {shown.last_mode && !asksLess ? `Last time: ${lastModeOf(shown.last_mode)}.` : ''}
      </p>
      {#if shown.last_mode && asksLess}
        <p class="attention small">Last time: {lastModeOf(shown.last_mode)}.</p>
      {/if}
      {#if !today}
        <p class="small">Run it when you finish for the day, before you close your laptop.</p>
      {/if}
      {#if shown.unlisted}
        <p class="attention small">
          {visibly(own.engine)} didn’t list <code>/{visibly(shown.unlisted)}</code> the last time,
          so it may not be there.
        </p>
      {/if}
      {#if shown.starts_changed}
        <p class="attention small">
          What the repository starts by itself has changed since you set this. “Change” shows it.
        </p>
      {/if}
      {#if own.time}
        <p class="small quiet">
          Also by itself {visibly(every(own.time))}.{shown.next
            ? ` Next: ${dayAnd(Date.parse(shown.next), own.time.timezone)}.`
            : ''}
        </p>
      {/if}
      {#if shown.passed && own.time}
        <p class="small">
          {visibly(own.time.at)} had passed when you saved, so it doesn’t start by itself today.
        </p>
      {/if}
      <p class={['small', didnt && 'attention']} role="status">
        {#if problem}
          {visibly(problem)}
        {:else if busy}
          Starting…
        {:else if today && startedAt !== undefined}
          {started}
        {:else if didnt}
          {#if didnt.why}
            Didn’t start, {dayAnd(didnt.at, own.time?.timezone)}: {visibly(didnt.why)}.
          {:else}
            Flab began to start it, {dayAnd(didnt.at, own.time?.timezone)}, and didn’t see whether it did.
          {/if}
        {/if}
      </p>
      {#if today}
        <DayEndState finish={today} {onShow} />
      {/if}
      <div class="buttons">
        {#if begun}
          <button type="button" class="main" onclick={() => onShow(begun)}>Open it</button>
          <button type="button" aria-disabled={busy} onclick={start}>Start another</button>
        {:else}
          <button type="button" class="main" aria-disabled={busy} onclick={start}>
            <!-- Above the panels there is a button for it then, and one is enough. -->
            {didnt && !shown.refused ? 'Start it now' : 'End of the day'}
          </button>
        {/if}
        <button type="button" onclick={() => open(true)}>Change</button>
      </div>
    {:else}
      <button type="button" class="small" onclick={() => open(true)}>Use my own</button>
    {/if}
  </div>
{/if}

{#if isOpen && shown}
  <DayEndForm {api} own={shown.own} {products} onClose={() => open(false)} />
{/if}

<style>
  .own {
    display: grid;
    justify-items: start;
    gap: 6px;
    min-width: 0;
    padding: var(--flab-space-panel);
  }

  .unset {
    padding-top: 0;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  p:empty {
    display: none;
  }

  .message {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 4px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .attention {
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
