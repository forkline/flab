<script lang="ts">
/**
 * Flab's own form for what the button of the end of the day starts. It shows the exact message, and
 * saving starts nothing. A tool can't open, read or write it.
 */
import type { Product } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { EndOfDay, FlabApi, OwnPlace, Weekday } from './api.ts'
import Starts from './talk/Starts.svelte'
import type { EngineAbout, Where } from './talk/source.ts'
import { lastModeOf } from './talk/words.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  own: EndOfDay['own']
  products: Product[]
  onClose(): void
}

const { api, own: first, products, onClose }: Props = $props()
const { day, talks } = untrack(() => ({ day: api.endOfDay, talks: api.talks }))
const was = untrack(() => first)
/** As for a new conversation, the only product is taken. */
const usual = was ? (was.product ?? '') : untrack(() => (products.length === 1 ? (products[0]?.name ?? '') : ''))

let dialog = $state<HTMLDialogElement>()
let message = $state(was?.message ?? '')
let engine = $state(was?.engine ?? '')
let product = $state(usual)
let place = $state<OwnPlace>(was?.place ?? (usual ? 'copy' : 'empty'))
let repository = $state(was?.repository ?? '')
/** Empty for no time. */
let at = $state(was?.time?.at ?? '')
const timed = was?.time !== undefined
const sets: { title: string; days: Weekday[] }[] = [
  { title: 'Monday to Friday', days: ['mon', 'tue', 'wed', 'thu', 'fri'] },
  { title: 'Every day', days: ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'] },
]
// Days that the file says and this form has no name for stay as they are.
const had = was?.time?.days
const same = (days: Weekday[]) => days.join() === had?.join()
if (had && !sets.some(({ days }) => same(days))) {
  sets.push({ title: had.map((day) => day.replace(/^./, (one) => one.toUpperCase())).join(', '), days: had })
}
let days = $state(Math.max(0, sets.findIndex((one) => same(one.days))))
const timezone = Intl.DateTimeFormat().resolvedOptions().timeZone
let engines = $state.raw<string[]>(was ? [was.engine] : [])
let about = $state.raw<Record<string, EngineAbout>>({})
let where = $state.raw<Where>()
let known = $state.raw<string[] | null>(null)
let problem = $state<string>()
let lookProblem = $state<string>()
let busy = $state(false)

const loaded = talks.engines().then(
  (all) => {
    engines = [...new Set([...all.engines, ...(was ? [was.engine] : [])])]
    about = all.about ?? {}
    engine ||= all.default
  },
  (error) => {
    problem = String(error)
  },
)

/** The last look at a folder, which a quick press waits for. */
let looked: Promise<unknown> = Promise.resolve()
/** The folder of the product, which looking at changes nothing in. */
$effect(() => {
  const at = { product, repository }
  where = undefined
  lookProblem = undefined
  if (!at.product) return
  let isOver = false
  looked = talks.where(at.product, at.repository || undefined).then(
    (found) => {
      if (!isOver) where = found
    },
    (error) => {
      if (!isOver) lookProblem = String(error)
    },
  )
  return () => {
    isOver = true
  }
})

$effect(() => {
  const at = { engine, product, place: product ? place : ('empty' as const) }
  known = null
  if (!at.engine) return
  let isOver = false
  void day?.commands(at.engine, at.product, at.place).then(
    (found) => {
      if (!isOver) known = found
    },
    () => {},
  )
  return () => {
    isOver = true
  }
})

const chosen = $derived<OwnPlace>(product ? place : 'empty')
const unlisted = $derived.by(() => {
  const name = /^\/([^\s/]+)(\s|$)/.exec(message)?.[1]
  return name !== undefined && known !== null && !known.includes(name) ? name : undefined
})
const starts = $derived(
  about[engine]?.kind === 'claude' && chosen !== 'empty' ? (where?.claude_starts ?? []) : [],
)
/** How much it asked the last time, as where a conversation is begun by hand. */
const lastMode = $derived(about[engine]?.last_mode)
const included = $derived(chosen === 'copy' ? (where?.included ?? []) : [])

async function save(event: Event) {
  event.preventDefault()
  if (busy || !day) return
  problem = undefined
  busy = true
  // Somebody who is quick can be here before the engines and the folder are.
  await loaded
  await looked
  busy = false
  if (!message.trim()) problem = 'Write the message first.'
  else if (chosen !== 'empty' && !where)
    problem = lookProblem ?? 'Flab couldn’t look at the folder.'
  else if (chosen === 'copy' && where?.no_copy) problem = 'A private copy isn’t possible here.'
  if (problem) return
  busy = true
  try {
    await day.set({
      message,
      engine,
      place: chosen,
      ...(product && { product }),
      ...(chosen !== 'empty' && where && { repository: where.repository }),
      included: included.map(({ path }) => path),
      starts,
      never_asked: lastMode?.asks === 'never',
      asked_before_changes: lastMode?.asks === 'changes',
      ...(at && { time: { at, days: sets[days]?.days ?? [], timezone } }),
    })
    dialog?.close()
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
    busy = false
  }
}

async function remove() {
  if (busy || !day) return
  busy = true
  try {
    await day.remove()
    dialog?.close()
  } catch (error) {
    problem = error instanceof Error ? error.message : String(error)
    busy = false
  }
}

const places: { type: OwnPlace; title: string }[] = [
  { type: 'copy', title: 'A private copy' },
  { type: 'folder', title: 'My folder' },
  { type: 'empty', title: 'An empty folder' },
]
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => element.showModal()}
  aria-labelledby="day-end-title"
  onclose={onClose}
>
  <form onsubmit={save} novalidate>
    <div class="body">
      <h2 id="day-end-title" class="panel-title">Your end of the day</h2>
      <p class="small quiet">
        Run it when you finish for the day: press the button, choose “eod” in Commands, or type
        <code>flab eod</code>. It starts a new conversation with exactly this message. Only you can see
        and change it. Saving starts nothing.
      </p>
      <label for="day-end-message">Message</label>
      <!-- svelte-ignore a11y_autofocus: it is what this is for -->
      <textarea
        id="day-end-message"
        rows="4"
        autofocus
        spellcheck="false"
        placeholder="/eod"
        bind:value={message}
      ></textarea>
      {#if unlisted}
        <p class="attention" role="status">
          {visibly(engine)} didn’t list <code>/{visibly(unlisted)}</code> the last time, so it may
          not be there.
        </p>
      {/if}
      <label for="day-end-engine">Engine</label>
      <select id="day-end-engine" bind:value={engine}>
        {#each engines as name (name)}
          <option value={name}>{visibly(name)}</option>
        {/each}
      </select>
      <p class={lastMode?.asks === 'never' ? 'attention' : 'small quiet'} role="status">
        {lastMode ? `Last time: ${lastModeOf(lastMode)}` : 'What it asks is shown once it starts'}.
      </p>
      <label for="day-end-product">About</label>
      <select
        id="day-end-product"
        value={product}
        onchange={(event) => {
          product = event.currentTarget.value
          repository = ''
          place = product ? 'copy' : 'empty'
        }}
      >
        <option value="">No product</option>
        {#each products as { name } (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
      {#if product}
        {#if (where?.repositories.length ?? 0) > 1}
          <label for="day-end-repository">Repository</label>
          <select
            id="day-end-repository"
            value={where?.repository}
            onchange={(event) => {
              repository = event.currentTarget.value
            }}
          >
            {#each where?.repositories ?? [] as name (name)}
              <option value={name}>{visibly(name)}</option>
            {/each}
          </select>
        {/if}
        <fieldset>
          <legend>Where it works</legend>
          {#each places as one (one.type)}
            <label class="tick">
              <input type="radio" name="day-end-place" value={one.type} bind:group={place}>
              {one.title}
            </label>
          {/each}
        </fieldset>
        {#if place === 'folder'}
          <p class="attention">The engine changes your own files. Flab can’t take anything back.</p>
        {/if}
        {#if place === 'copy' && !where?.no_copy}
          <p class="small quiet">
            It begins with the last commit at that time. What isn’t committed stays in your folder.
          </p>
        {/if}
        {#if place === 'copy' && where?.no_copy}
          <p class="attention">Not possible: {visibly(where.no_copy)}</p>
        {/if}
        {#if lookProblem}
          <p class="attention" role="status">{visibly(lookProblem)}</p>
        {/if}
      {:else}
        <p class="small quiet">Without a product, it works in an empty folder.</p>
      {/if}
      {#if included.length > 0}
        <p class="small">
          These ignored files go along, and can be secrets:
          {included.map(({ path }) => visibly(path)).join(', ')}.
        </p>
      {/if}
      <Starts {starts} who="Claude Code" />
      <details class="time" open={timed}>
        <summary>Also start it by itself at a time</summary>
        <p class="small quiet">It only works while the computer is awake and Flab runs.</p>
        <div class="line">
          <input type="time" aria-label="At" bind:value={at}>
          <select aria-label="On" bind:value={days}>
            {#each sets as one, index (one.title)}
              <option value={index}>{one.title}</option>
            {/each}
          </select>
          {#if at}
            <button type="button" onclick={() => (at = '')}>No time</button>
          {/if}
        </div>
        {#if at}
          <p class="small quiet">
            By the clock of {timezone}. It gets no more rights than by hand, and what it asks waits
            for you.
          </p>
        {/if}
      </details>
    </div>
    <div class="foot">
      {#if problem}
        <p class="attention" role="alert">{visibly(problem)}</p>
      {/if}
      <div class="buttons">
        {#if was}
          <button type="button" class="remove" onclick={remove}>Remove</button>
        {/if}
        <button type="button" onclick={() => dialog?.close()}>Cancel</button>
        <button type="submit" class="main" aria-disabled={busy}>Save</button>
      </div>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 24px);
    padding: 0;
    overflow: hidden;
  }

  /* Its height doesn't follow what is in it, so the buttons stay where they are. */
  dialog[open] {
    display: flex;
    flex-direction: column;
    height: min(640px, 100dvh - 24px);
  }

  form {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .body {
    display: grid;
    flex: 1;
    grid-auto-rows: max-content;
    align-content: start;
    min-height: 0;
    padding: 20px 20px 12px;
    overflow-y: auto;
  }

  .foot {
    flex: none;
    padding: 10px 20px 20px;
    border-top: 1px solid var(--flab-line);
  }

  h2,
  p {
    overflow-wrap: anywhere;
  }

  label,
  legend {
    margin: 16px 0 6px;
    padding: 0;
    font-weight: 600;
  }

  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .time {
    margin-top: 16px;
  }

  summary {
    min-height: 44px;
    align-content: center;
    font-weight: 600;
  }

  .tick {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    margin: 0;
    font-weight: normal;
  }

  textarea,
  select,
  input[type='time'] {
    width: 100%;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  textarea {
    font: var(--flab-type-size-code) var(--flab-type-code);
    resize: vertical;
  }

  input[type='radio'] {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  .line {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
  }

  .line input {
    flex: none;
    width: 9em;
  }

  .line select {
    flex: 1;
    min-width: 11em;
    width: auto;
  }

  .attention {
    margin: 8px 0 0;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 8px;
  }

  .remove {
    margin-right: auto;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }
</style>
