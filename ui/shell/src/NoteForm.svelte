<script lang="ts">
/**
 * Writing a note of a product: the form, then the plan with the difference, then one commit. See
 * `docs/decisions/0106-notes-of-a-product.md#who-writes-one`.
 */
import type { Product, ProductNote } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import { type FlabApi, Refusal, type WrittenNote } from './api.ts'
import Conflict from './Conflict.svelte'
import EditPlan from './EditPlan.svelte'
import { Editor } from './editor.svelte.ts'
import type { NoteWish } from './notes.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  of: NoteWish
  products: readonly Product[]
  onClose(saved: string | null): void
}

const { api, of: wish, products, onClose }: Props = $props()
const of = untrack(() => wish)
const isNew = !of.name

interface Typed {
  product: string
  name: string
  /** The person wrote the name, so it doesn't follow the title. */
  named: boolean
  title: string
  about: string
  from: string
  question: string
  options: string
  answer: string
  text: string
  base: string | null
  /** The text that it began with, if it came with one. */
  proposal?: string | undefined
}

/** What it came with. */
const given = [of.text, of.question, of.answer, of.from]
const proposal = given.some((one) => one !== undefined) ? JSON.stringify(given) : undefined
// One that came with a text is kept apart, so that it doesn't write over what was typed before.
const which = proposal === undefined ? 'new' : 'proposed'
const place = `note form ${isNew ? which : `${of.product}/${of.name}`}`

const slug = (title: string) =>
  title
    .toLowerCase()
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .replace(/[^a-z0-9_]+/g, '-')
    .slice(0, 64)
    .replace(/^[-_]+|-+$/g, '')

function empty(): Typed {
  const title = of.title ?? ''
  const only = untrack(() => (products.length === 1 ? (products[0]?.name ?? '') : ''))
  return {
    product: of.product || only,
    name: of.name ?? slug(title),
    named: false,
    title,
    about: '',
    from: of.from ?? '',
    question: of.question ?? '',
    options: of.options ?? '',
    answer: of.answer ?? '',
    text: of.text ?? '',
    base: null,
    proposal,
  }
}

/** What was typed and not committed, for a new one that began with the same text. */
function kept(): Typed | undefined {
  try {
    const typed = JSON.parse(localStorage.getItem(place) ?? 'null') as Typed | null
    if (typed && typeof typed.text === 'string' && typed.proposal === proposal) {
      return { ...empty(), ...typed }
    }
  } catch {
    // Something else wrote there.
  }
}

/** An entry of `about` can begin with the address of a repository and a `:`. */
function renamed(entry: string) {
  const { from, to } = of.moved ?? {}
  if (!from || !to) return entry
  if (entry === from) return to
  return entry.endsWith(`:${from}`) ? `${entry.slice(0, -from.length)}${to}` : entry
}

// What was typed before doesn't have the new name of a file.
const restored = of.moved ? undefined : kept()
let typed = $state<Typed>(restored ?? empty())
let isLoaded = $state(isNew || !!restored)
const decides = (one: Typed | undefined) => !!(one?.question || one?.options || one?.answer)
/** What a plain note doesn't need is folded away, unless something is in it. */
let isDecision = $state(decides(restored ?? (isNew ? empty() : undefined)))
let hasFrom = $state(!!(restored?.from ?? (isNew ? of.from : '')))
let problem = $state<string>()
let busy = $state(false)
let dialog = $state<HTMLDialogElement>()
let changed = $state.raw<{ diff: string; base: string | null }>()

const reader = untrack(() => api.reader('flab', () => {}))
onDestroy(() => reader.close())
async function load() {
  problem = undefined
  try {
    const ref = { connection: 'local', kind: 'flab/note', id: `${of.product}/${of.name}` }
    const note = (await reader.read(ref)) as ProductNote
    typed = {
      ...empty(),
      title: note.title === of.name ? '' : note.title,
      about: (note.about ?? []).map(renamed).join('\n'),
      from: (note.from ?? []).join('\n'),
      question: note.question ?? '',
      options: (note.options ?? []).join('\n'),
      answer: note.answer ?? '',
      text: note.text,
      base: note.base ?? null,
    }
    isDecision = decides(typed)
    hasFrom = !!typed.from
    isLoaded = true
  } catch (error) {
    problem = visibly(String(error))
  }
}
untrack(() => {
  if (!isLoaded) void load()
})

$effect(() => {
  if (!isLoaded) return
  const all = JSON.stringify(typed)
  try {
    localStorage.setItem(place, all)
  } catch {
    // Then it is only kept while the form is open.
  }
})
const forget = () => localStorage.removeItem(place)

const editor = new Editor<WrittenNote>(async (note, wanted, agree) => {
  if (!api.saveNote) throw new Refusal(400, 'This page has no Flab repository to save in.')
  const [product = '', name = ''] = note.split('/')
  return api.saveNote(product, name, wanted, agree)
})

const lines = (text: string) => text.split('\n').filter((line) => line.trim())

async function save(event?: SubmitEvent) {
  event?.preventDefault()
  if (busy) return
  const id = `${typed.product}/${typed.name}`
  if (!typed.product || !typed.name) {
    problem = 'Choose a product and a name first.'
    return
  }
  busy = true
  problem = undefined
  try {
    const how = await editor.do({
      tool: id,
      edit: {
        title: typed.title,
        about: lines(typed.about),
        from: lines(typed.from),
        question: typed.question,
        options: lines(typed.options),
        answer: typed.answer,
        text: typed.text,
        base: typed.base,
      },
      title: `Commit the note “${visibly(id)}”?`,
      yes: 'Commit it',
    })
    if (how === 'done' || how === 'same') {
      forget()
      dialog?.close()
      onClose(id)
    } else if (how !== 'no') changed = how
  } catch (error) {
    problem = visibly(error instanceof Error ? error.message : String(error))
  } finally {
    busy = false
  }
}

function cancel() {
  forget()
  onClose(null)
}
</script>

<dialog
  class="form"
  bind:this={dialog}
  aria-labelledby="note-heading"
  onclose={() => onClose(null)}
  {@attach (element) => element.showModal()}
>
  <form onsubmit={save} novalidate>
    <h2 id="note-heading" class="panel-title">
      {isNew ? 'New note' : `Note ${visibly(`${of.product}/${of.name}`)}`}
    </h2>
    <div class="body">
      {#if !isLoaded}
        <p class="quiet">{problem ?? 'Loading…'}</p>
      {:else}
        {#if isNew}
          <label for="note-product">Product</label>
          <select id="note-product" bind:value={typed.product}>
            <option value="">Choose one</option>
            {#each products as product (product.name)}
              <option value={product.name}>{visibly(product.name)}</option>
            {/each}
          </select>
        {/if}
        <label for="note-title">Title</label>
        <input
          id="note-title"
          {@attach (element) => queueMicrotask(() => element.focus())}
          autocomplete="off"
          maxlength="120"
          value={typed.title}
          oninput={(event) => {
            typed.title = event.currentTarget.value
            if (isNew && !typed.named) typed.name = slug(typed.title)
          }}
        />
        {#if isNew}
          <label for="note-name">Name of the file</label>
          <input
            id="note-name"
            autocomplete="off"
            maxlength="64"
            value={typed.name}
            oninput={(event) => {
              typed.name = event.currentTarget.value
              typed.named = true
            }}
          />
        {/if}
        <label for="note-text">Text</label>
        <textarea id="note-text" rows="8" bind:value={typed.text}></textarea>
        <label for="note-about">What it is about</label>
        <p id="note-about-hint" class="small quiet">
          Files, one on each line. Flab gives the note to agents whose work names them.
        </p>
        <textarea
          id="note-about"
          rows="2"
          placeholder="src/tax/**"
          spellcheck="false"
          aria-describedby="note-about-hint"
          bind:value={typed.about}
        ></textarea>
        <details bind:open={isDecision}>
          <summary>This is a decision</summary>
          <label for="note-question">Question</label>
          <textarea id="note-question" rows="2" bind:value={typed.question}></textarea>
          <label for="note-options">Options, one on each line</label>
          <textarea id="note-options" rows="3" bind:value={typed.options}></textarea>
          <label for="note-answer">Answer. Without one, it is still open</label>
          <textarea id="note-answer" rows="2" bind:value={typed.answer}></textarea>
        </details>
        <details bind:open={hasFrom}>
          <summary>Where it came from</summary>
          <label for="note-from">Addresses, one on each line</label>
          <textarea id="note-from" rows="2" spellcheck="false" bind:value={typed.from}></textarea>
        </details>
        <p class="small quiet last">Whoever can read your Flab repository can read this.</p>
      {/if}
    </div>
    <div class="foot">
      {#if problem && isLoaded}<p class="attention" role="alert">{problem}</p>{/if}
      <div class="buttons">
        <button type="button" class="remove" onclick={cancel}>Throw away</button>
        <button type="button" onclick={() => dialog?.close()}>Keep for later</button>
        <button type="submit" class="main" aria-disabled={busy || !isLoaded}>Show what changes</button>
      </div>
    </div>
  </form>
</dialog>

{#if editor.open}
  <EditPlan
    {...editor.open.wish}
    back="You can take it back with Git."
    plan={editor.open.plan}
    isNew={editor.open.isNew}
    onAgree={editor.agree}
    onClose={editor.close}
  />
{/if}
{#if changed}
  <dialog class="both" aria-label="The file has changed" closedby="any" onclose={() => (changed = undefined)} {@attach (element) => element.showModal()}>
    <Conflict
      changes={changed.diff}
      onReload={() => {
        changed = undefined
        forget()
        isLoaded = false
        void load()
      }}
      onOverwrite={() => {
        typed.base = changed?.base ?? null
        changed = undefined
        void save()
      }}
    />
    <button type="button" onclick={() => (changed = undefined)}>Decide later</button>
  </dialog>
{/if}

<style>
  .form {
    width: min(560px, 100vw - 24px);
    padding: 0;
    overflow: hidden;
  }

  /* Its height doesn't follow what is in it, so the buttons stay where they are. */
  .form[open] {
    display: flex;
    flex-direction: column;
    height: min(640px, 100dvh - 24px);
  }

  .both {
    width: min(720px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  .both button {
    margin-top: 12px;
  }

  form {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  h2 {
    flex: none;
    padding: 20px 20px 12px;
    border-bottom: 1px solid var(--flab-line);
    overflow-wrap: anywhere;
  }

  .body {
    display: grid;
    flex: 1;
    grid-auto-rows: max-content;
    align-content: start;
    min-height: 0;
    padding: 0 20px 12px;
    overflow-y: auto;
  }

  .foot {
    flex: none;
    padding: 10px 20px 20px;
    border-top: 1px solid var(--flab-line);
  }

  label {
    margin: 16px 0 6px;
    font-weight: 600;
  }

  label + .small {
    margin: -4px 0 6px;
  }

  details {
    margin-top: 12px;
  }

  details > label {
    display: block;
  }

  summary {
    min-height: 44px;
    align-content: center;
    font-weight: 600;
  }

  .last {
    margin-top: 12px;
  }

  textarea,
  select,
  input {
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
    resize: vertical;
  }

  .attention {
    margin: 0 0 8px;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    overflow-wrap: anywhere;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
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
</style>
