<script lang="ts">
/**
 * The notes of products that are put on a work item: its agents get them in full. Only a person
 * changes them. See `docs/decisions/0106-notes-of-a-product.md`.
 */
import type { ProductNoteSummary, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import { modal } from './hands.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  work: Work
  onClose(changed: boolean): void
}

const { api, work: first, onClose }: Props = $props()

/** As many as can be put on one item. */
const most = 10

let dialog = $state<HTMLDialogElement>()
let work = $state.raw(untrack(() => first))
let chosen = $state('')
let busy = $state(false)
let problem = $state<string>()
let said = $state('')
/**
 * Removed since the form was opened, with where each was. It stays in its row, so that a slip can be
 * undone and nothing moves under the next press.
 */
let removed = $state.raw<{ id: string; at: number }[]>([])
let changed = false
/** All notes of all products. Missing until Flab has said it. */
let all = $state.raw<ProductNoteSummary[]>()

const reader = untrack(() => api.reader('flab', () => {}))
void reader.list('flab/note', null).then(
  (notes) => (all = notes as ProductNoteSummary[]),
  (error) => (problem = visibly(String(error))),
)

const rows = $derived.by(() => {
  const rows = (work.product_notes ?? []).map((id) => ({ id, isRemoved: false }))
  for (const { id, at } of removed.toSorted((a, b) => a.at - b.at)) {
    if (!rows.some((row) => row.id === id)) rows.splice(at, 0, { id, isRemoved: true })
  }
  return rows
})

const titleOf = (id: string) => all?.find((note) => note.ref.id === id)?.title
const others = $derived((all ?? []).filter((note) => !work.product_notes?.includes(note.ref.id)))

/** Writes all of them as they are from now on. False if nothing was written. */
async function save(next: (notes: string[]) => string[]) {
  problem = undefined
  const answer = await api.setProductNotes(
    work.ref.id,
    work.revision,
    next(work.product_notes ?? []),
  )
  if (answer.result === 'done') {
    work = answer.work
    changed = true
    return true
  }
  if (answer.result === 'outdated') {
    work = (await reader.read(work.ref)) as Work
    problem = 'Somebody changed them at the same time. Here they are now. Press it again.'
  } else if (answer.result === 'refused') problem = visibly(answer.reason)
  else problem = 'Flab didn’t answer. Close this and look before you try again.'
  return false
}

async function add(event: Event) {
  event.preventDefault()
  if (busy) return
  said = ''
  if (!chosen) {
    problem = 'Choose a note first.'
    return
  }
  if ((work.product_notes?.length ?? 0) >= most) {
    problem = `At most ${most} notes can be put on a work item. Remove one first.`
    return
  }
  busy = true
  const id = chosen
  if (await save((notes) => [...notes, id])) {
    chosen = ''
    said = 'Its agents get it in full from now on.'
  }
  busy = false
}

async function remove(id: string) {
  if (busy) return
  busy = true
  said = ''
  const at = rows.findIndex((row) => row.id === id)
  // Before it is written, or its row would be gone for a moment, and the keyboard with it.
  const before = removed.filter((one) => one.id !== id)
  removed = [...before, { id, at }]
  if (await save((notes) => notes.filter((one) => one !== id))) {
    said = `${visibly(titleOf(id) ?? id)} is removed.`
  } else removed = before
  busy = false
}

async function putBack(id: string) {
  if (busy) return
  busy = true
  said = ''
  const at = rows.findIndex((row) => row.id === id)
  if (await save((notes) => notes.toSpliced(at, 0, id))) {
    removed = removed.filter((one) => one.id !== id)
    said = `${visibly(titleOf(id) ?? id)} is back.`
  }
  busy = false
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="attached-title"
  onclose={() => {
    reader.close()
    onClose(changed)
  }}
>
  <form onsubmit={add} novalidate>
    <div class="body">
      <h2 id="attached-title" class="panel-title">Notes of products on “{visibly(work.title)}”</h2>
      <p class="small quiet">
        Agents that work on it get these in full, also when it names no file that they are about.
      </p>
      <label for="attached-note">Note</label>
      <div class="add">
        <!-- svelte-ignore a11y_autofocus: it is what this is for -->
        <select id="attached-note" autofocus bind:value={chosen}>
          <option value="">{all ? 'Choose one' : 'Loading…'}</option>
          {#each others as note (note.ref.id)}
            <option value={note.ref.id}>{visibly(note.title)} ({visibly(note.product)})</option>
          {/each}
        </select>
        <button type="submit" class="main" aria-disabled={busy}>Put it on</button>
      </div>
      {#if all && all.length === 0}
        <p class="small quiet">There are no notes of products yet.</p>
      {/if}
      <!-- Below the field, so that adding one doesn't move it. -->
      {#if rows.length > 0}
        <ul aria-label="Notes on it">
          {#each rows as { id, isRemoved } (id)}
            <li class={[isRemoved && 'removed']}>
              <span>
                <strong>{visibly(titleOf(id) ?? id)}</strong>
                <span class="small quiet">
                  {visibly(id)}{all && !titleOf(id) ? ' · gone' : ''}
                </span>
              </span>
              <!-- One button, so that the keyboard stays on it. -->
              <button
                type="button"
                aria-label="{isRemoved ? 'Put back' : 'Remove'} {visibly(titleOf(id) ?? id)}"
                onclick={() => (isRemoved ? putBack(id) : remove(id))}
              >
                {isRemoved ? 'Put it back' : 'Remove'}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
    <div class="foot">
      {#if problem}
        <p class="problem" role="alert">{problem}</p>
      {/if}
      <p class="small" role="status">{said}</p>
      <div class="buttons">
        <button type="button" onclick={() => dialog?.close()}>Close</button>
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

  ul {
    margin: 16px 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 0;
    border-top: 1px solid var(--flab-line);
  }

  li > span {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li .small {
    display: block;
  }

  /* As wide with either word. */
  li button {
    flex: none;
    min-width: 9em;
  }

  .add {
    display: flex;
    align-items: stretch;
    gap: 10px;
  }

  .add button {
    flex: none;
  }

  .removed > span {
    text-decoration: line-through;
  }

  h2,
  p {
    overflow-wrap: anywhere;
  }

  label {
    margin: 16px 0 6px;
    font-weight: 600;
  }

  select {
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

  .problem {
    margin-bottom: 8px;
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 8px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
