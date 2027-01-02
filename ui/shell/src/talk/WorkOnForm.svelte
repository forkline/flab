<script lang="ts">
/**
 * Puts a conversation that is there already on a work item. It is Flab's own form, because only a
 * person's press does that. See `docs/decisions/0104-a-goal-and-its-notes.md`.
 */
import type { Conversation, Work } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { modal } from '../hands.ts'
import { visibly } from '../visibly.ts'
import type { TalkServices } from './services.ts'

interface Props {
  api: FlabApi
  services: TalkServices
  talk: Conversation
  onClose(): void
}

const { api, services, talk, onClose }: Props = $props()
const { talks, forms } = untrack(() => services)

const me = Symbol('work-on')
forms.add(me)
onDestroy(() => forms.delete(me))

let dialog = $state<HTMLDialogElement>()
/** As they were when the form opened, so that no row moves under a finger. */
let items = $state.raw<Work[]>()
let words = $state('')
let chosen = $state.raw<Work>()
let busy = $state(false)
let problem = $state<string>()

$effect(() => {
  const reader = api.reader('flab', () => {})
  void (reader.list('flab/work', null) as Promise<Work[]>).then(
    (all) => {
      // The open ones first, and both in the order that Flab gave them.
      items = all.toSorted((a, b) => Number(a.state === 'closed') - Number(b.state === 'closed'))
    },
    (error) => {
      problem = visibly(String(error))
    },
  )
  return () => reader.close()
})

const now = $derived(items?.find(({ ref }) => ref.id === talk.work?.id))
/** The one that it works on isn't offered again. */
const found = $derived.by(() => {
  const wanted = words.trim().toLowerCase().split(/\s+/)
  return items?.filter(
    ({ ref, title }) =>
      ref.id !== talk.work?.id && wanted.every((word) => title.toLowerCase().includes(word)),
  )
})

async function put(event: Event) {
  event.preventDefault()
  if (busy || !chosen) return
  busy = true
  problem = undefined
  const result = await talks.change(talk.ref.id, { works_on: chosen.ref.id })
  busy = false
  if (result.result === 'done') dialog?.close()
  else problem = result.reason ? visibly(result.reason) : 'Flab didn’t answer. Try it again.'
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="work-on-title"
  onclose={onClose}
>
  <form novalidate onsubmit={put}>
    <div class="head">
      <h2 id="work-on-title" class="panel-title">Work item of “{visibly(talk.title)}”</h2>
      <label for="work-on-search">Search by title</label>
      <!-- svelte-ignore a11y_autofocus: it is what this is for -->
      <input
        id="work-on-search"
        type="search"
        autofocus
        autocomplete="off"
        bind:value={words}
        onkeydown={(event) => {
          // Enter in a search isn't the press that puts it there.
          if (event.key === 'Enter') event.preventDefault()
        }}
      >
    </div>
    <fieldset class="body">
      <legend>Work items</legend>
      {#if !items}
        {#if !problem}<p class="quiet">Loading…</p>{/if}
      {:else if found?.length === 0}
        <p class="quiet" role="status">
          {words.trim() ? 'No work item has these words.' : 'There is no other work item.'}
        </p>
      {/if}
      {#each found ?? [] as item (item.ref.id)}
        <label class="item">
          <input
            type="radio"
            name="work-on"
            checked={chosen?.ref.id === item.ref.id}
            onchange={() => {
              chosen = item
            }}
          >
          <span>
            {visibly(item.title)}
            {#if item.product || item.state === 'closed'}
              <span class="small quiet">
                {[item.state === 'closed' ? 'closed' : '', visibly(item.product ?? '')]
                  .filter(Boolean)
                  .join(' · ')}
              </span>
            {/if}
          </span>
        </label>
      {/each}
    </fieldset>
    <div class="foot">
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <p class="small" role="status">
        {#if chosen && talk.work}
          “{visibly(chosen.title)}” takes the place of
          {now ? `“${visibly(now.title)}”` : 'the present one'}.
        {:else if chosen}
          It will work on “{visibly(chosen.title)}”.
        {:else if talk.work}
          It works on {now ? `“${visibly(now.title)}”` : 'a work item'} now. The one that you choose
          takes its place.
        {:else}
          It works on no work item now.
        {/if}
      </p>
      <div class="buttons">
        <button type="button" onclick={() => dialog?.close()}>Close</button>
        <button type="submit" class="main" aria-disabled={busy || !chosen}>Work on it</button>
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

  /* Its height doesn't follow what is found, so the buttons stay where they are. */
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

  .head {
    display: grid;
    flex: none;
    gap: 6px;
    padding: 20px 20px 10px;
  }

  h2,
  p,
  .item > span {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .head label,
  legend {
    font-weight: 600;
  }

  input[type='search'] {
    width: 100%;
    min-height: 44px;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  .body {
    flex: 1;
    min-width: 0;
    min-height: 0;
    margin: 0;
    padding: 0 20px 8px;
    overflow-y: auto;
    border: 0;
  }

  legend {
    padding: 0;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
    padding: 4px 0;
    border-top: 1px solid var(--flab-line);
  }

  .item .small {
    display: block;
  }

  input[type='radio'] {
    flex: none;
    width: 20px;
    height: 20px;
    margin: 0;
    accent-color: var(--flab-accent-fill);
  }

  .foot {
    flex: none;
    padding: 10px 20px 20px;
    border-top: 1px solid var(--flab-line);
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
