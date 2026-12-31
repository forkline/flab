<!-- The notes of the product that go to the workers of a run, to see and change before it starts. -->
<script lang="ts">
import type { ProductNoteSummary } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import type { FlabApi, NotesBefore } from './api.ts'
import type { NotesChosen } from './notes-going.svelte.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  /** The one that the work is of. */
  product: string
  shown: NotesBefore
  chosen: NotesChosen
  /** It is about the branch that the whole form is about, and not about what is in the checkout. */
  isAboutBranch?: boolean
  disabled?: boolean
  onChange(chosen: NotesChosen): void
  /** It was opened or closed, which moves what is below it. */
  onToggle?(isOpen: boolean): void
}

const {
  api,
  product,
  shown,
  chosen,
  isAboutBranch = false,
  disabled,
  onChange,
  onToggle,
}: Props = $props()

/** As many as a person can add. */
const most = 10

/** All notes of all products, to add one. */
let all = $state.raw<ProductNoteSummary[]>([])
const reader = untrack(() => api.reader('flab', () => {}))
void reader.list('flab/note', null).then(
  (notes) => (all = notes as ProductNoteSummary[]),
  // Then none can be added. What is wrong, the start says.
  () => {},
)
onDestroy(() => reader.close())

const added = $derived(chosen.added ?? [])
/** How one that goes along already is named here. */
const short = (id: string) => (id.startsWith(`${product}/`) ? id.slice(product.length + 1) : id)
const others = $derived(
  all.filter(
    ({ ref, mistakes }) =>
      mistakes === 0 &&
      !added.includes(ref.id) &&
      !shown.notes.some((note) => note.name === short(ref.id)),
  ),
)
let next = $state('')
const titleOf = (id: string) => all.find(({ ref }) => ref.id === id)?.title ?? id

function add() {
  if (!next || added.length >= most) return
  onChange({ ...chosen, added: [...added, next] })
  next = ''
}

const notes = $derived(shown.notes)
const listed = $derived(shown.listed)
/** On a stranger's branch nothing goes along unless it is ticked. */
const isStranger = $derived(shown.is_stranger)
const changed = $derived(isStranger ? chosen.ticked : chosen.without)
const going = $derived(notes.filter((note) => isStranger === changed.includes(note.name)))
const titles = $derived([...going.map((note) => note.title), ...added.map(titleOf)])
const summary = $derived(
  titles.length === 0
    ? 'Notes that go along: none'
    : `Notes that go along: ${titles.map(visibly).join(', ')}`,
)

function tick(name: string, goes: boolean) {
  const others = changed.filter((one) => one !== name)
  const names = goes === isStranger ? [...others, name] : others
  onChange(isStranger ? { ...chosen, ticked: names } : { ...chosen, without: names })
}
</script>

{#if !shown.nobody_reads && (notes.length > 0 || listed > 0 || added.length > 0 || others.length > 0)}
  <details ontoggle={(event) => onToggle?.(event.currentTarget.open)}>
    <summary>{summary}</summary>
    <p class="small quiet">
      {#if isStranger && !isAboutBranch}
        What this starts from has something of a stranger’s branch that was checked here and isn’t in
        the default branch. So nothing goes along by itself. Tick what the workers should read.
      {:else if isStranger}
        Nothing goes along by itself on a stranger’s branch. Tick what the workers should read.
      {:else if notes.length === 0 && listed === 0}
        You can add notes of any product.
      {:else}
        These are put on the work item or about files that the work names, and the workers get them
        whole.
        {#if listed > 0}
          Of {listed === 1 ? 'one more' : `${listed} more`} they get the name, and can read
          {listed === 1 ? 'it' : 'them'}. One that you take off is among those.
        {:else}
          One that you take off, they get by name, and can read.
        {/if}
      {/if}
    </p>
    <ul>
      {#each notes as note (note.name)}
        <li>
          <label>
            <input
              type="checkbox"
              checked={isStranger === changed.includes(note.name)}
              onchange={(event) => tick(note.name, event.currentTarget.checked)}
              {disabled}
            />
            <span>{visibly(note.title)}</span>
          </label>
        </li>
      {/each}
      {#each added as id (id)}
        <li>
          <label>
            <input
              type="checkbox"
              checked
              onchange={() => onChange({ ...chosen, added: added.filter((one) => one !== id) })}
              {disabled}
            />
            <span>{visibly(titleOf(id))} <span class="quiet">(added)</span></span>
          </label>
        </li>
      {/each}
    </ul>
    {#if others.length > 0}
      <div class="add">
        <select aria-label="Note to add" bind:value={next} {disabled}>
          <option value="">Add a note…</option>
          {#each others as note (note.ref.id)}
            <option value={note.ref.id}>{visibly(note.title)} ({visibly(note.product)})</option>
          {/each}
        </select>
        <button type="button" onclick={add} {disabled}>Add</button>
      </div>
    {/if}
  </details>
{/if}

<style>
  summary {
    min-height: 44px;
    overflow: hidden;
    line-height: 44px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  p {
    margin: 0 0 6px;
  }

  ul {
    max-height: 220px;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  label {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    margin: 0;
    font-weight: normal;
    overflow-wrap: anywhere;
  }

  .add {
    display: flex;
    gap: 10px;
    margin-top: 6px;
  }

  select {
    flex: 1;
    min-width: 0;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  input {
    flex: none;
    width: 20px;
    height: 20px;
    min-height: 0;
    accent-color: var(--flab-accent-fill);
  }
</style>
