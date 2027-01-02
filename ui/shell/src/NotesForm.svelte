<script lang="ts" module>
/** What somebody typed into the notes and didn't save, with the text that they started from. */
interface Typed {
  base: { revision: number; text: string }
  text: string
}

const placeOf = (id: string) => `notes ${id}`

/** It stays when the form is closed, and after a reload. */
function kept(id: string): Typed | undefined {
  try {
    const { base, text } = JSON.parse(localStorage.getItem(placeOf(id)) ?? '{}')
    if (typeof text === 'string' && typeof base?.text === 'string') return { base, text }
  } catch {
    // Something else wrote there.
  }
}
</script>

<script lang="ts">
import type { Asker, ConversationSummary, Notes, Ref, Work } from '@forkline/flab-tool'
import { diff, patchOf } from '@forkline/flab-tool/diff'
import { readWhen } from '@forkline/flab-tool/when'
import { untrack } from 'svelte'
import type { FlabApi, Noted } from './api.ts'
import { modal } from './hands.ts'
import { writeNote } from './notes.svelte.ts'
import { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  work: Work
  /** What the person sees first. */
  show: 'text' | 'writers' | 'versions'
  onShow(conversation: Ref): void
  onClose(changed: boolean): void
}

const { api, work: first, show, onShow, onClose }: Props = $props()

/** The most that the notes can be, in bytes. */
const most = 32 * 1024
type Version = NonNullable<Notes['versions']>[number]

const ref = untrack(() => first.ref)
let dialog = $state<HTMLDialogElement>()
let work = $state.raw(untrack(() => first))
let notes = $state.raw<Notes>()
let talks = $state.raw<ConversationSummary[]>([])
let base = $state.raw({ revision: 0, text: '' })
let text = $state('')
/** What the person chose not to save, in case that was a slip. */
let away = $state<string>()
let older = $state.raw<Version[]>([])
let moreOlder = $state<boolean>()
let busy = $state(false)
let problem = $state<string>()
let said = $state('')
let changed = false
let isLoaded = false

/** Takes what is there now, and leaves what the person typed. */
function take(now: Notes) {
  notes = now
  if (!isLoaded) {
    isLoaded = true
    const typed = kept(ref.id)
    base = typed?.base ?? now
    text = typed?.text ?? now.text
  }
  // A field that nobody changed shows the notes as they are.
  if (text === base.text || text === now.text || base.text === now.text) {
    if (text === base.text) text = now.text
    base = { revision: now.revision, text: now.text }
  }
}

let reader: ReturnType<FlabApi['reader']> | undefined
let lookedAt = 0
let newest = Promise.resolve()
/** Done once what is there is taken, also when a later look overtook this one. */
function look() {
  newest = readAll()
  return newest
}
async function readAll(): Promise<void> {
  reader?.close()
  const mine = api.reader('flab', () => void look())
  reader = mine
  const turn = ++lookedAt
  try {
    const [item, now, conversations] = await Promise.all([
      mine.read(ref) as Promise<Work>,
      mine.notes(ref),
      mine.list('flab/conversation', ref) as Promise<ConversationSummary[]>,
    ])
    if (turn !== lookedAt) return newest
    work = item
    talks = conversations
    untrack(() => take(now))
  } catch (error) {
    if (turn !== lookedAt) return newest
    problem = String(error)
  }
}
$effect(() => {
  untrack(() => void look())
  return () => reader?.close()
})

const isDirty = $derived(notes !== undefined && text !== base.text)
/** Somebody else was faster. The person sees both, and nothing of theirs is gone. */
const isBoth = $derived(isDirty && notes !== undefined && notes.revision !== base.revision)
$effect(() => {
  if (!notes) return
  const typed = { base: { revision: base.revision, text: base.text }, text }
  try {
    if (text === base.text) localStorage.removeItem(placeOf(ref.id))
    else localStorage.setItem(placeOf(ref.id), JSON.stringify(typed))
  } catch {
    problem = 'This browser can’t keep what you type. Save it before you close this.'
  }
})

const isBelow = $derived(Boolean(work.part_of))
const bytes = $derived(new Blob([text]).size)
const versions = $derived([...(notes?.versions ?? []), ...older])
const more = $derived(moreOlder ?? notes?.more ?? false)

// A press counts only for what was there to be read.
const refuses = (event: Event) => event instanceof KeyboardEvent && event.repeat
const place = () => {
  const { left, top } = dialog?.getBoundingClientRect() ?? new DOMRect()
  return `${Math.round(left)} ${Math.round(top)}`
}
// What a button means or where it is changes with these, and not with every time the notes are read.
const revision = $derived(notes?.revision)
const isAllowed = $derived(Boolean(notes?.allowed))
const goalState = $derived(work.state)
const writers = new Steady(place, refuses)
const replaces = new Steady(place, refuses)
const goesBack = new Steady(place, refuses)
$effect(() => {
  void [revision, isAllowed, goalState]
  untrack(() => writers.touch())
})
$effect(() => {
  void [isBoth, revision]
  untrack(() => replaces.touch())
})
$effect(() => {
  void [revision, older.length]
  untrack(() => goesBack.touch())
})

// The dialog is in the middle, so it moves when its content or the window grows or shrinks, such as
// when the differences are drawn. The wait starts again then, and not at the next press.
function lookAtPlace() {
  for (const steady of [writers, replaces, goesBack]) steady.look()
}
function moves(element: HTMLElement) {
  const sizes = new ResizeObserver(lookAtPlace)
  sizes.observe(element)
  return () => sizes.disconnect()
}

/** Does one of these, and says why if it didn't happen. */
async function press(what: () => Promise<Noted>, done: string) {
  if (busy) return false
  busy = true
  problem = undefined
  said = ''
  const answer = await what()
  if (answer.result === 'done') {
    changed = true
    await look()
    // Once the form shows it. Before that, "Saved." would be next to what was there before, and a
    // press right after it wouldn't count, because its button gets a new meaning when that arrives.
    said = done
  } else if (answer.result === 'outdated') await look()
  else
    problem =
      answer.result === 'refused'
        ? visibly(answer.reason)
        : 'Flab didn’t answer, so it may have happened or not. What you typed is still here.'
  busy = false
  return answer.result === 'done'
}

async function save(revision: number) {
  const mine = text
  if (bytes > most) {
    problem = `The notes can be at most ${count(most)} bytes. These are ${count(bytes)}.`
    return
  }
  const done = await press(() => api.changeNotes(ref.id, mine, revision), 'Saved.')
  if (!done || !notes) return
  away = undefined
  base = { revision: notes.revision, text: notes.text }
  if (text === mine) text = notes.text
}

let field = $state<HTMLTextAreaElement>()
/** Opens the form for a note of the product, with what is selected, or else all. */
async function keep() {
  const { selectionStart: from = 0, selectionEnd: to = 0 } = field ?? {}
  const some = from < to ? text.slice(from, to) : text
  const address = work.source?.url
  const saved = await writeNote({
    product: work.product ?? undefined,
    title: work.title.slice(0, 120),
    text: some,
    from: address?.startsWith('https://') ? address : undefined,
  })
  if (saved !== null) said = `Kept as the note ${visibly(saved)}.`
}

function submit(event: Event) {
  event.preventDefault()
  if (!notes || !isDirty) return
  if (isBoth) return
  void save(base.revision)
}

function takeTheirs() {
  if (!notes) return
  away = text
  text = notes.text
  base = { revision: notes.revision, text: notes.text }
}

function dontSave() {
  away = text
  text = notes?.text ?? base.text
  base = { revision: notes?.revision ?? base.revision, text }
}

function getBack() {
  if (away === undefined) return
  text = away
  away = undefined
}

const allow = (event: Event) => {
  // Giving waits until the button was there to be read. Taking back never waits: who may write could
  // keep it waiting by writing.
  if (!notes || (!notes.allowed && !writers.allows(event))) return
  const yes = !notes.allowed
  void press(
    () => api.allowNotes(ref.id, yes),
    yes ? 'Conversations on this goal may write now.' : 'Taken back. Nothing more is written.',
  )
}

function goBack(event: Event, version: Version) {
  if (!notes || !goesBack.allows(event)) return
  const { revision } = notes
  void press(
    () => api.changeNotes(ref.id, version.text, revision),
    `The notes are as in revision ${version.revision} again. That is a new version, so you can go back from it too.`,
  )
}

async function showOlder() {
  const last = versions.at(-1)?.revision
  if (last === undefined || !reader) return
  const next = await reader.notes(ref, last)
  older = [...older, ...(next.versions ?? [])]
  moreOlder = next.more ?? false
}

const titleOf = (by: Asker | undefined) =>
  by && 'conversation' in by ? talks.find((one) => one.ref.id === by.conversation)?.title : undefined
const whoOf = (by: Asker | undefined) => {
  if (by?.who === 'person') return 'you'
  if (by?.who !== 'agent' || !('conversation' in by)) return 'someone Flab doesn’t know'
  const title = titleOf(by)
  return title ? `an agent in “${visibly(title)}”` : 'an agent in a conversation'
}
const conversationOf = (by: Asker | undefined): Ref | undefined =>
  by?.who === 'agent' && 'conversation' in by && by.conversation
    ? { connection: 'local', kind: 'flab/conversation', id: by.conversation }
    : undefined
const when = (at: string) => readWhen(at)?.words ?? at
const count = (value: number) => value.toLocaleString('en')

function open(conversation: Ref) {
  dialog?.close()
  onShow(conversation)
}

/** A difference as lines. It stays where the keyboard and the page are. */
const difference =
  (before: string, after: string, label: string) => (element: HTMLElement) => {
    const block = diff(element, { label, files: false, whole: true })
    block.show(patchOf(before, after, 'notes') || undefined)
    return () => block.remove()
  }

/** Where the keyboard begins, once there is something to see. */
function here(element: HTMLElement) {
  element.focus()
  element.scrollIntoView({ block: 'nearest' })
}
</script>

<svelte:window onresize={lookAtPlace} />

<dialog
  bind:this={dialog}
  {@attach modal}
  {@attach moves}
  aria-labelledby="notes-title"
  onclose={() => onClose(changed)}
>
  <header>
    <h2 id="notes-title" class="panel-title">Notes on “{visibly(work.title)}”</h2>
    <button type="button" onclick={() => dialog?.close()}>Close</button>
  </header>
  {#if !notes}
    {#if problem}
      <p class="attention" role="alert">The notes can’t be read. {visibly(problem)}</p>
    {:else}
      <p role="status">Loading…</p>
    {/if}
  {:else}
    {#if notes.changed}
      {const from = $derived(conversationOf(notes.changed_by))}
      <p class="small quiet">
        Last changed by {whoOf(notes.changed_by)}, {when(notes.changed)}.
        {#if from}
          <button type="button" class="link" onclick={() => open(from)}>Open the conversation</button>
        {/if}
      </p>
    {/if}
    {#if notes.problems.length > 0}
      <p class="attention">
        {visibly(notes.problems.join('. '))}. It counted as a change, and conversations can’t write
        until you allow it again.
      </p>
    {/if}

    {#if isBelow}
      <p class="small quiet">
        These are from before it went below another one. Nobody can change them now.
      </p>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex: it scrolls -->
      <section tabindex="0" aria-label="Notes"><pre>{visibly(notes.text)}</pre></section>
      {#if text.trim()}<button type="button" onclick={keep}>Keep in the product</button>{/if}
    {:else}
      <form onsubmit={submit} novalidate>
        <label for="notes-text">Notes</label>
        <textarea
          id="notes-text"
          rows="10"
          bind:this={field}
          bind:value={text}
          {@attach (element) => {
            if (show === 'text') here(element)
          }}
          aria-describedby="notes-size"
        ></textarea>
        <p id="notes-size" class="small quiet">
          Plain text, for you and for the agents that work on this goal.
          {#if bytes > most * 0.9}{count(bytes)} of {count(most)} bytes.{/if}
        </p>
        {#if isBoth}
          <section class="both" aria-label="Both texts">
            <p class="attention" role="alert">
              {notes.changed_by?.who === 'person'
                ? 'The notes were changed somewhere else'
                : `${whoOf(notes.changed_by).replace(/^./, (one) => one.toUpperCase())} changed the notes`}
              while you were writing, so nothing of yours is saved yet. Yours is in the field above.
              This is what would change if yours took the place of theirs.
            </p>
            {#key `${notes.text}\n${text}`}
              <div class="difference" {@attach difference(notes.text, text, 'From theirs to yours')}></div>
            {/key}
            <details>
              <summary>Their text as it is now</summary>
              <!-- svelte-ignore a11y_no_noninteractive_tabindex: it scrolls -->
              <section tabindex="0" aria-label="Their text"><pre>{visibly(notes.text)}</pre></section>
            </details>
          </section>
        {/if}
        <div class="buttons">
          {#if isBoth}
            <button type="button" onclick={takeTheirs}>Take theirs</button>
            <button
              type="button"
              class="main"
              aria-disabled={busy || !replaces.ready}
              onclick={(event) => replaces.allows(event) && notes && save(notes.revision)}
            >
              Put mine in its place
            </button>
          {:else}
            {#if isDirty}
              <button type="button" onclick={dontSave}>Don’t save</button>
            {/if}
            <button type="submit" class="main" aria-disabled={busy || !isDirty}>Save</button>
          {/if}
        </div>
        {#if away !== undefined}
          <p class="small">
            You didn’t save what you wrote.
            <button type="button" onclick={getBack}>Get it back</button>
          </p>
        {/if}
      </form>
      {#if text.trim()}
        <div class="buttons">
          <button type="button" onclick={keep}>Keep in the product</button>
        </div>
        <p class="small quiet">A note of the product, of what you selected above, or else of all.</p>
      {/if}
    {/if}
    {#if problem}
      <p class="attention" role="alert">{problem}</p>
    {/if}
    <p class="small" role="status">{said}</p>

    {#if !isBelow || notes.allowed}
      <section aria-labelledby="notes-writers">
        <h3
          id="notes-writers"
          tabindex="-1"
          {@attach (element) => {
            if (show === 'writers') here(element)
          }}
        >
          Who can write
        </h3>
        <p>
          {notes.allowed
            ? 'Conversations on this goal may write these notes and add work items below it.'
            : 'Only you write these notes. No conversation can.'}
          {#if work.state !== 'open'}
            The goal is closed. Open it again to allow writing.
          {/if}
        </p>
        <p class="small" id="notes-means">
          With your yes, every conversation on this goal, also later ones, can replace the notes and
          add work items below it: at most 30 changes and 20 items in an hour. What is in the notes
          goes to the provider of every engine that reads them, and Flab filters no secrets out.
          Taking it back ends the writing, and so does closing the goal. What they wrote and added
          stays.
        </p>
        {#if notes.allowed || work.state === 'open'}
          <button
            type="button"
            class={['wide', !notes.allowed && 'main']}
            aria-describedby="notes-means"
            aria-disabled={busy || (!notes.allowed && !writers.ready)}
            onclick={allow}
          >
            {notes.allowed ? 'Take it back' : 'Allow conversations on this goal to write'}
          </button>
        {/if}
      </section>
    {/if}

    {#if versions.length > 0}
      <details class="versions" open={show === 'versions'}>
        <summary
          {@attach (element) => {
            if (show === 'versions') here(element)
          }}
        >
          Versions
        </summary>
        <ol>
          {#each versions as version, at (version.revision)}
            {const before = $derived(versions[at + 1])}
            {const from = $derived(conversationOf(version.by))}
            <li>
              <p>
                <strong>Revision {version.revision}</strong>
                by {whoOf(version.by)}, {when(version.at)}
              </p>
              <div class="row">
                {#if from}
                  <button type="button" onclick={() => open(from)}>Open the conversation</button>
                {/if}
                {#if version.text !== notes.text && !isBelow}
                  <button
                    type="button"
                    aria-label="Back to revision {version.revision}"
                    aria-disabled={busy || !goesBack.ready}
                    onclick={(event) => goBack(event, version)}
                  >
                    Back to this
                  </button>
                {/if}
              </div>
              <details>
                <summary>{before || !more ? 'What it changed' : 'Its text'}</summary>
                {#if before || !more}
                  <div
                    class="difference"
                    {@attach difference(before?.text ?? '', version.text, `What revision ${version.revision} changed`)}
                  ></div>
                {:else}
                  <pre>{visibly(version.text)}</pre>
                {/if}
              </details>
            </li>
          {/each}
        </ol>
        {#if more}
          <button type="button" onclick={showOlder}>Show older ones</button>
        {/if}
      </details>
    {/if}
  {/if}
</dialog>

<style>
  dialog {
    width: min(760px, 100vw - 24px);
    padding: 20px;
  }

  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  form {
    display: grid;
    margin-top: 12px;
  }

  section,
  .versions {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--flab-line);
  }

  .both {
    display: grid;
    gap: 8px;
  }

  h2,
  p,
  summary {
    overflow-wrap: anywhere;
  }

  h3 {
    font-size: inherit;
  }

  section p {
    margin-top: 6px;
  }

  label {
    margin-bottom: 6px;
    font-weight: 600;
  }

  textarea {
    width: 100%;
    min-height: 120px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    resize: vertical;
  }

  pre {
    max-height: 30vh;
    margin: 6px 0 0;
    padding: 10px 12px;
    overflow: auto;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .difference {
    max-height: 30vh;
    overflow-y: auto;
  }

  summary {
    min-height: 44px;
    line-height: 44px;
    font-weight: 600;
  }

  ol {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    padding: 8px 0;
    border-top: 1px solid var(--flab-line);
  }

  .row,
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 8px;
  }

  .buttons {
    justify-content: flex-end;
  }

  .wide {
    margin-top: 10px;
  }

  .attention {
    margin-top: 10px;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .link {
    min-height: 44px;
    padding: 0;
    background: none;
    color: inherit;
    text-decoration: underline;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
