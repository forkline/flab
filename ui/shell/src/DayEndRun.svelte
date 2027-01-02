<script lang="ts">
/** "eod" in Commands: it runs today's one, or finds it, and follows it to its end. */
import type { Ref } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import type { EndOfDay, FlabApi } from './api.ts'
import DayEndState from './DayEndState.svelte'
import { eodChanges } from './eod.svelte.ts'
import { modal } from './hands.ts'
import { lastModeOf } from './talk/mode.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  onShow(conversation: Ref): void
  onClose(): void
}

const { api, onShow, onClose }: Props = $props()
const day = untrack(() => api.endOfDay)

let dialog = $state<HTMLDialogElement>()
let shown = $state.raw<EndOfDay>()
let problem = $state<string>()
/** The repository starts something else now, which the person sees before it is sent. */
let asksFirst = $state(false)
let timer: ReturnType<typeof setTimeout> | undefined
let isOver = false
onDestroy(() => {
  isOver = true
  clearTimeout(timer)
})

const said = (error: unknown) => (error instanceof Error ? error.message : String(error))

async function follow() {
  clearTimeout(timer)
  try {
    const found = await day?.read()
    if (isOver || !found) return
    shown = found
  } catch (error) {
    problem = said(error)
  }
  if (isOver) return
  const state = shown?.today?.state
  if (state !== 'done' && state !== 'failed') timer = setTimeout(follow, 2_000)
}

async function start() {
  if (!day || !shown?.own) return
  asksFirst = false
  problem = undefined
  try {
    await day.start(shown.press, shown.own.set_at)
  } catch (error) {
    problem = said(error)
  }
  eodChanges.count += 1
  await follow()
}

void (async () => {
  try {
    shown = await day?.read()
  } catch (error) {
    problem = said(error)
  }
  if (isOver || !shown?.own) return
  if (shown.today) await follow()
  else if (shown.starts_changed) asksFirst = true
  else await start()
})()

const own = $derived(shown?.own)
const today = $derived(shown?.today)

function show(conversation: Ref) {
  dialog?.close()
  onShow(conversation)
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="day-end-run-title"
  onclose={onClose}
>
  <h2 id="day-end-run-title" class="panel-title">End of the day</h2>
  {#if own}
    <p class="message">{visibly(own.message)}</p>
    <p class="small quiet">
      To {visibly(own.engine)}{own.product ? `, about ${visibly(own.product)}` : ''}.
      {shown?.last_mode ? `Last time: ${lastModeOf(shown.last_mode)}.` : ''}
    </p>
  {/if}
  {#if asksFirst}
    <p class="attention">
      What the repository starts by itself has changed since you set this. “Change” in the panel on
      Today shows it.
    </p>
  {/if}
  {#if problem}
    <p class="attention" role="alert">{visibly(problem)}</p>
  {:else if today}
    <DayEndState finish={today} onShow={show} />
  {:else if !asksFirst}
    <p role="status">Starting…</p>
  {/if}
  <div class="buttons">
    <button type="button" onclick={() => dialog?.close()}>Close</button>
    {#if today}
      <button type="button" class="main" onclick={() => show(today.conversation)}>Open it</button>
    {:else if asksFirst || problem}
      <button type="button" class="main" onclick={start}>Start</button>
    {/if}
  </div>
</dialog>

<style>
  dialog {
    width: min(480px, 100vw - 24px);
    padding: 20px;
  }

  dialog[open] {
    display: grid;
    gap: 10px;
  }

  h2,
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .message {
    display: -webkit-box;
    overflow: hidden;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .attention {
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 6px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }
</style>
