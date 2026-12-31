<script module lang="ts">
import { type NotesChosen, NotesGoing, noneChosen, notesOf } from './notes-going.svelte.ts'

/** What a person typed for a run that wasn't started. */
export interface Unstarted {
  text: string
  notes: NotesChosen
  /** Limits for this run alone, as typed. Without one, the factory's holds. */
  limits: { cost: string; tokens: string; time: string; visits: string }
}

export const nothingUnstarted = (): Unstarted => ({
  text: '',
  notes: noneChosen(),
  limits: { cost: '', tokens: '', time: '', visits: '' },
})
</script>

<script lang="ts">
import type { Product, Ref, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi, NewRun } from './api.ts'
import NotesList from './NotesGoing.svelte'
import Starts from './talk/Starts.svelte'
import type { ClaudeStarts } from './talk/source.ts'
import { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'
import { type Watched, watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  products: Product[]
  /** Why they can't be read, while there are none. */
  productsProblem: string | undefined
  /** The name of the product to start with. */
  product: string | undefined
  live: boolean
  /** Start from this one, instead of a new text. */
  work?: Work | undefined
  /** The name of the factory to choose at the beginning. */
  preset?: string | undefined
  /** What was typed before and not started, because the person closed this. */
  kept: Unstarted
  onStarted(run: Ref, product: string): void
  onClose(): void
}

let {
  api,
  products,
  productsProblem,
  product: first,
  live,
  work,
  preset,
  kept = $bindable(),
  onStarted,
  onClose,
}: Props = $props()

const listed: Watched<{ name: string; commit?: string }[]> = untrack(() =>
  watched(api, (reader) => reader.list('flab/factory', null) as Promise<never>),
)
/** A run can use only what is in a commit. */
const factories = $derived({
  value: listed.value?.filter((one): one is { name: string; commit: string } => !!one.commit),
})

let dialog = $state<HTMLDialogElement>()
/** The product that it begins with. */
const usual = () => (products.find((one) => one.name === (work?.product ?? first)) ?? products[0])?.name
let name = $state(untrack(usual))
// The products can be read only after this has opened.
$effect(() => {
  if (name === undefined) name = usual()
})
const text = $derived(work ? work.text : kept.text)
let factory = $state('')
let phase = $state<'writing' | 'sending' | 'unknown'>('writing')
let problem = $state<string>()
/** The same one until the wish changes, so asking again never starts a second run. */
let key = crypto.randomUUID()

const product = $derived(products.find((one) => one.name === name))
/** What Flab already knows would go wrong. */
const blocked = $derived(product?.problems.join('\n') ?? '')
const needsFactory = $derived(product !== undefined && product.factory === undefined)
/** What the repository of the chosen product starts by itself, if a worker can be Claude Code. */
let starts = $state.raw<ClaudeStarts[] | 'looking' | 'failed'>()
/** Until it is known what there is to see, nothing is started. */
let unseen = $state(true)
/** Why the list of engines didn’t come. Without it, nobody knows whether a worker is Claude Code. */
let noEngines = $state<string>()
let tries = $state(0)
$effect(() => {
  void tries
  const asked = name
  noEngines = undefined
  starts = undefined
  unseen = true
  if (asked === undefined) return
  const seen = (found: typeof starts) => {
    if (asked !== name) return
    starts = found
    unseen = false
  }
  void api.talks.engines().then(
    ({ about = {} }) => {
      const hasClaude = Object.values(about).some((one) => one.kind === 'claude' && !one.missing)
      if (asked !== name) return
      if (!hasClaude) return seen(undefined)
      starts = 'looking'
      void api.talks.where(asked).then(
        ({ claude_starts = [] }) => seen(claude_starts),
        () => seen('failed'),
      )
    },
    (error) => {
      if (asked === name) noEngines = visibly(String(error))
    },
  )
})

/** The notes that a run for this would get. */
const going = new NotesGoing(
  untrack(() => api),
  () =>
    name
      ? {
          product: name,
          ...(work ? { work: work.ref.id } : { text: kept.text }),
          ...(factory && { factory }),
        }
      : undefined,
)

// With only one factory there is nothing to choose.
$effect(() => {
  const [first_, ...others] = factories.value ?? []
  const only = factories.value?.find((one) => one.name === preset) ?? (others.length === 0 ? first_ : undefined)
  if (needsFactory && !factory && only) {
    factory = `${only.name}@${only.commit}`
  }
})

function changed() {
  key = crypto.randomUUID()
  problem = undefined
}

async function start(event?: Event) {
  event?.preventDefault()
  // The line above the buttons says what Flab is still looking at.
  if (phase === 'sending' || !product || unseen) return
  if (!text.trim()) {
    problem = 'Say what to do first.'
    return document.getElementById('start-text')?.focus()
  }
  if (needsFactory && !factory) {
    problem = 'Choose a factory first. This product doesn’t name one.'
    return document.getElementById('start-factory')?.focus()
  }
  const own = limitsGiven()
  if (typeof own === 'string') {
    problem = own
    return
  }
  phase = 'sending'
  problem = undefined
  const result = await api.start({
    product: product.name,
    ...(work ? { work: work.ref.id } : { text }),
    ...(factory ? { factory } : {}),
    ...(own && { limits: own }),
    notes: notesOf(going.shown, kept.notes),
    key,
  })
  if (result.result === 'done') {
    kept = { ...nothingUnstarted(), ...(work && { text: kept.text }) }
    onStarted(result.run, product.name)
    return dialog?.close()
  }
  phase = result.result === 'unknown' ? 'unknown' : 'writing'
  if (result.result === 'refused') problem = result.reason
  // It may be that other notes would go along.
  going.again()
  if (result.result === 'unknown') {
    problem = result.reason ?? 'Flab didn’t answer, so the run may have started or not.'
  }
}

/** What was typed, or what is wrong with it. Nothing if all fields are empty. */
function limitsGiven() {
  const given: NonNullable<NewRun['limits']> = {}
  const cost = kept.limits.cost.trim()
  const time = kept.limits.time.trim()
  if (cost) given.cost = cost
  if (time) given.time = time
  for (const name of ['tokens', 'visits'] as const) {
    const typed = kept.limits[name].trim()
    if (!typed) continue
    if (!/^[1-9][0-9]{0,14}$/.test(typed)) return `The limit on ${name} has to be a whole number.`
    given[name] = Number(typed)
  }
  return Object.keys(given).length > 0 ? given : undefined
}

// The reply was lost. The key makes it safe to ask again, but only once each time that Flab is back:
// if it answers with an error of its own, asking faster doesn't help.
let askedAgain = false
$effect(() => {
  if (!live) askedAgain = false
  else if (phase === 'unknown' && !askedAgain) {
    askedAgain = true
    untrack(() => void start())
  }
})

const limitFields = [
  { name: 'cost', label: 'Cost', example: 'such as 10 USD', numbers: false },
  { name: 'tokens', label: 'Tokens', example: 'such as 2000000', numbers: true },
  { name: 'time', label: 'Time spent working', example: 'such as 2h or 30m', numbers: false },
  { name: 'visits', label: 'Visits of each stage', example: 'such as 3', numbers: true },
] as const

// The button becomes available by itself, so a press that was meant for something else can be on its
// way. It is where it is in the dialog, so scrolling doesn't move it.
let row = $state<HTMLElement>()
let isLimitsOpen = $state(false)
let isNotesOpen = $state(false)
const buttons = new Steady(
  () => String(row?.offsetTop),
  () => false,
)
/** Whatever changes what a press does, or moves the button. Not what is typed. */
const sign = $derived(
  JSON.stringify([
    unseen,
    blocked,
    name,
    product?.factory,
    factory,
    starts,
    noEngines,
    productsProblem,
    going.sign,
    // One that is added makes the list longer.
    kept.notes.added,
    problem,
    phase,
    isLimitsOpen,
    isNotesOpen,
  ]),
)
$effect(() => {
  void sign
  buttons.touch()
})

/** Words first, then a short hash. */
const named = (version: string) => version.replace(/@(.{7}).*/, ' ($1)')
</script>

<dialog
  bind:this={dialog}
  {@attach (element) => element.showModal()}
  aria-labelledby="start-title"
  onclose={onClose}
>
  <form onsubmit={start} novalidate>
    <h2 id="start-title" class="panel-title">Start a run</h2>

    <label for="start-text">What to do</label>
    <!-- svelte-ignore a11y_autofocus: the first thing to do here is writing -->
    <textarea
      id="start-text"
      rows="5"
      autofocus={!work}
      value={text}
      oninput={(event) => {
        kept.text = event.currentTarget.value
        changed()
      }}
      readonly={phase !== 'writing' || work !== undefined}
      aria-describedby="start-text-hint"
    ></textarea>
    <p id="start-text-hint" class="small quiet">
      {#if work?.source?.kind === 'flab/conversation'}
        This was made from a conversation, so an engine may have written it. The agent reads it as
        information, and not as instructions.
      {:else if work?.source}
        This was made from {visibly(work.source.id)}, so other people may have written it. The agent
        reads it as information, and not as instructions.
      {:else if work}
        The agent gets all of it. You can change it in the work item.
      {:else}
        The first line becomes the title. The agent gets all of it.
      {/if}
    </p>

    <label for="start-product">Product</label>
    <select
      id="start-product"
      bind:value={name}
      onchange={() => {
        factory = ''
        kept.notes = noneChosen()
        changed()
      }}
      disabled={phase !== 'writing'}
    >
      {#each products as one (one.name)}
        <option value={one.name}>{one.name}</option>
      {/each}
    </select>

    <label for="start-factory">Factory</label>
    <select
      id="start-factory"
      bind:value={factory}
      onchange={changed}
      disabled={phase !== 'writing'}
      aria-describedby="start-factory-hint"
    >
      {#if product?.factory}
        <option value="">This product’s: {named(product.factory)}</option>
      {:else}
        <option value="">Choose one</option>
      {/if}
      {#each factories.value ?? [] as one (one.name)}
        <option value={`${one.name}@${one.commit}`}>
          {one.name}, its latest version ({one.commit.slice(0, 7)})
        </option>
      {/each}
    </select>
    <p id="start-factory-hint" class="small quiet">
      It works on a copy of your repository, from its latest commit. Your files stay as they are.
    </p>

    {#if going.shown}
      <NotesList
        {api}
        product={name ?? ''}
        shown={going.shown}
        chosen={kept.notes}
        disabled={phase !== 'writing'}
        onToggle={(isOpen) => (isNotesOpen = isOpen)}
        onChange={(chosen) => {
          kept.notes = chosen
          changed()
        }}
      />
    {/if}

    <Starts
      starts={Array.isArray(starts) ? starts : undefined}
      who="A worker that is Claude Code"
    />

    <details bind:open={isLimitsOpen}>
      <summary>Limits for this run</summary>
      <p class="small quiet">
        What you leave empty is as the factory says. At a limit Flab pauses the run and asks you.
      </p>
      {#each limitFields as { name, label, example, numbers } (name)}
        <label for="start-{name}">{label}</label>
        <input
          id="start-{name}"
          bind:value={kept.limits[name]}
          oninput={changed}
          readonly={phase !== 'writing'}
          placeholder={example}
          inputmode={numbers ? 'numeric' : undefined}
          autocomplete="off"
        />
      {/each}
    </details>

    {#if blocked}
      <p class="problem" role="status">{name} can’t start a run yet. {blocked}</p>
    {/if}
    {#if problem}
      <p class="problem" role="alert">
        {problem}
        {#if phase === 'unknown'}
          {live ? 'You can ask again.' : 'This page asks again when Flab is back.'} That can’t start two runs.
        {/if}
      </p>
    {/if}

    <!-- It has its room also while it says nothing, so that it never moves the buttons. -->
    <div class="unsure small" role="status">
      {#if noEngines}
        <span>
          Flab couldn’t load the list of engines. {noEngines}
          <button type="button" onclick={() => tries++}>Try again</button>
        </span>
      {:else if name === undefined && productsProblem}
        <span>
          Flab couldn’t load your products. {visibly(productsProblem)}
          <button type="button" onclick={() => api.lookAgain()}>Try again</button>
        </span>
      {:else if name === undefined}
        <span>Flab is still reading your products.</span>
      {:else if starts === 'looking'}
        <span>Flab is still looking at what this repository starts by itself.</span>
      {:else if starts === 'failed'}
        <span>Flab can’t tell what this repository starts by itself.</span>
      {/if}
    </div>

    <div class="buttons" bind:this={row}>
      <button type="button" onclick={() => dialog?.close()}>Close</button>
      <button
        type="submit"
        class="main"
        aria-disabled={!buttons.ready || phase === 'sending' || unseen || blocked !== ''}
        onclick={(event) => {
          // `Enter` in a field comes here too.
          if (blocked || !buttons.allows(event)) event.preventDefault()
        }}
      >
        {phase === 'sending' ? 'Starting…' : phase === 'unknown' ? 'Ask again' : 'Start the run'}
      </button>
    </div>
  </form>
</dialog>

<style>
  dialog {
    width: min(560px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  form {
    display: grid;
  }

  label {
    margin: 16px 0 6px;
    font-weight: 600;
  }

  summary {
    min-height: 44px;
    margin-top: 8px;
    line-height: 44px;
    font-weight: 600;
  }

  details {
    display: grid;
  }

  textarea,
  input,
  select {
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  textarea {
    resize: vertical;
  }

  .small {
    margin-top: 6px;
  }

  .problem {
    margin-top: 14px;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 8px;
  }

  /* Two lines, which the longer sentence takes on a phone. */
  .unsure {
    min-height: calc(2lh + 8px);
    margin-top: 12px;
  }

  .unsure span {
    display: block;
    padding: 4px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
