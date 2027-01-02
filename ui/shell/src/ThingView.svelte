<script lang="ts">
import { checkedHere, isPullRequest, type Ref, type SharedRecord, type Ticket } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { AddedAction, Asked, FlabApi } from './api.ts'
import { modal } from './hands.ts'
import { type Adds, actionsOn, howOf, rowOf, textOf, titleOfKind, when, whoOf } from './shared.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  thing: Ref
  adds: Adds
  onAct(action: AddedAction, ref: Ref): void
  /** Shows every version of it. */
  onHistory(ref: Ref): void
  /** “Look at this repository with me”, for a product. */
  onLook(product: string): void
  /** “Check it here”, for a pull request. */
  onCheck(ticket: Ticket): void
  onClose(): void
}

/** What Flab shows for any thing if no tool has a page for it: its name, its id and a plain table. */
const { api, thing, adds, onAct, onHistory, onLook, onCheck, onClose }: Props = $props()

let dialog = $state<HTMLDialogElement>()
const read = untrack(() => watched(api, (reader) => reader.read(thing)))
const asked = untrack(() =>
  watched(api, (reader) => reader.list('flab/action', thing) as Promise<Asked[]>),
)
$effect(() => () => {
  read.close()
  asked.close()
})

const isShared = $derived(!thing.kind.startsWith('flab/'))
const record = $derived(isShared ? (read.value as SharedRecord | undefined) : undefined)
const name = $derived(record ? rowOf(record, adds).name : thing.id)
const kind = $derived(titleOfKind(thing.kind, adds))
const fields = $derived(Object.entries(record?.data ?? (read.value as object | undefined) ?? {}))
const actions = $derived(actionsOn(thing.kind, adds))
const pull = $derived.by(() => {
  if (thing.kind !== 'flab/ticket' || !read.value) return
  const ticket = read.value as Ticket
  return isPullRequest({ ...ticket }) ? ticket : undefined
})
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="thing-title"
  closedby="any"
  onclose={onClose}
>
  <p class="quiet">{kind}</p>
  <h2 id="thing-title" class="panel-title">{visibly(name)}</h2>
  <dl>
    <dt>Id</dt>
    <dd><code>{visibly(thing.id)}</code></dd>
    {#if kind !== thing.kind}
      <dt>Kind</dt>
      <dd><code>{thing.kind}</code></dd>
    {/if}
  </dl>
  {#if read.problem !== undefined}
    <p class="note" role="status">{String(read.problem)}</p>
  {/if}
  {#if record?.problems.length}
    <p class="note" role="status">Something is wrong with it: {record.problems.join(', ')}.</p>
  {/if}
  {#if fields.length > 0}
    <table>
      <tbody>
        {#each fields as [field, value] (field)}
          <tr>
            <th scope="row">{visibly(field)}</th>
            <td>{visibly(textOf(value))}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#if pull?.checked_here}
    <p>{checkedHere[pull.checked_here]}.</p>
  {/if}
  {#if record?.created}
    <p class="quiet">
      Made on {when(record.created)} by {whoOf(record.created_by)}.
      {#if record.changed}
        Revision {record.revision}, changed on {when(record.changed)} by {whoOf(record.changed_by)}.
      {/if}
    </p>
  {/if}
  {#if asked.value?.length}
    <h3>What was asked for</h3>
    <ul>
      {#each asked.value.slice(0, 20) as one (one.id)}
        <li>
          <strong>{visibly(one.title)}</strong>
          <span class="quiet">{when(one.at)}, by {whoOf(one.by)}</span>
          <span>{howOf(one)}</span>
        </li>
      {/each}
    </ul>
  {/if}
  <div>
    {#if thing.kind === 'flab/product'}
      <button
        onclick={() => {
          dialog?.close()
          onLook(thing.id)
        }}
      >
        Look at this repository with me
      </button>
    {/if}
    {#if pull}
      <button
        onclick={() => {
          dialog?.close()
          onCheck(pull)
        }}
      >
        Check it here
      </button>
    {/if}
    {#each actions as action (action.name)}
      <button
        onclick={() => {
          dialog?.close()
          onAct(action, thing)
        }}
      >
        {visibly(action.title)}
      </button>
    {/each}
    {#if isShared}
      <button
        onclick={() => {
          dialog?.close()
          onHistory(thing)
        }}
      >
        History
      </button>
    {/if}
    <button onclick={() => dialog?.close()}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(620px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  h2,
  h3,
  dd,
  td,
  th {
    overflow-wrap: anywhere;
  }

  h3 {
    margin: 16px 0 0;
    font-size: 1em;
    font-weight: 600;
  }

  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin: 8px 0 0;
  }

  dt {
    color: var(--flab-text-quiet);
  }

  dd {
    min-width: 0;
    margin: 0;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  table {
    width: 100%;
    margin: 14px 0;
    border-collapse: collapse;
    table-layout: fixed;
  }

  th,
  td {
    padding: 8px 10px 8px 0;
    border-top: 1px solid var(--flab-line);
    text-align: left;
    vertical-align: top;
    white-space: pre-wrap;
  }

  th {
    width: 32%;
    color: var(--flab-text-quiet);
    font-weight: 400;
  }

  .note {
    margin-top: 12px;
    padding: 10px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 10px;
    padding-top: 8px;
    overflow-wrap: anywhere;
  }

  div {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 18px;
  }
</style>
