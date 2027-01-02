<script module lang="ts">
/** What somebody typed and didn't add, by the id of the work item. */
export interface LinkWords {
  url: string
  title: string
}
</script>

<script lang="ts">
import type { ConnectionAgents, Link, Ref, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from './api.ts'
import { modal } from './hands.ts'
import { visibly } from './visibly.ts'

interface Props {
  api: FlabApi
  work: Work
  words: LinkWords
  onClose(changed: boolean): void
}

const { api, work: first, words, onClose }: Props = $props()

let dialog = $state<HTMLDialogElement>()
let work = $state.raw(untrack(() => first))
let url = $state(untrack(() => words.url))
let title = $state(untrack(() => words.title))
let busy = $state(false)
let problem = $state<string>()
let said = $state('')
/**
 * Removed since the form was opened, with where each was. It stays in its row, so that a slip can be
 * undone and nothing moves under the next press.
 */
let removed = $state.raw<{ link: Link; at: number }[]>([])
let changed = false

$effect(() => {
  words.url = url
  words.title = title
})

const rows = $derived.by(() => {
  const rows = (work.links ?? []).map((link) => ({ link, isRemoved: false }))
  for (const { link, at } of removed.toSorted((a, b) => a.at - b.at)) {
    if (!rows.some((row) => row.link.url === link.url)) {
      rows.splice(at, 0, { link, isRemoved: true })
    }
  }
  return rows
})

async function read<T>(ask: (reader: ReturnType<FlabApi['reader']>) => Promise<T>) {
  const reader = api.reader('flab', () => {})
  try {
    return await ask(reader)
  } finally {
    reader.close()
  }
}

/** What a connection knows, to say which of it a link is. */
interface Known {
  key: string
  connection: string
  id: string
  words: string
}
/** Missing until the person asks for them, because asking goes to the services. */
let known = $state.raw<Known[]>()
let looking = $state(false)
/** Which of them the new link is, as `key`. Empty for none. */
let chosen = $state('')

/** Those at the top of each connection, such as its foremen. */
async function look() {
  looking = true
  problem = undefined
  try {
    known = await read(async (reader) => {
      const names = (await reader.list('flab/connection', null)) as ConnectionAgents[]
      const all = await Promise.allSettled(names.map(({ ref }) => reader.read(ref)))
      return all.flatMap((one) => {
        if (one.status !== 'fulfilled') return []
        const { ref, title, agents = [] } = one.value as ConnectionAgents
        return agents.flatMap((agent) => {
          const { ref: its, parent } = agent
          if (!its || parent) return []
          const { id } = its as Ref
          const words = `${visibly(agent.title || id)} (${visibly(title)})`
          return [{ key: `${ref.id} ${id}`, connection: ref.id, id, words }]
        })
      })
    })
  } catch (error) {
    problem = String(error)
  }
  looking = false
}

/** Writes all links as they are from now on. False if nothing was written. */
async function save(next: (links: Link[]) => Link[]) {
  problem = undefined
  const answer = await api.setLinks(work.ref.id, work.revision, next(work.links ?? []))
  if (answer.result === 'done') {
    work = answer.work
    changed = true
    return true
  }
  if (answer.result === 'outdated') {
    work = (await read((reader) => reader.read(work.ref))) as Work
    problem = 'Somebody changed the links at the same time. Here they are now. Press it again.'
  } else if (answer.result === 'refused') problem = visibly(answer.reason)
  else problem = 'Flab didn’t answer. Close this and look before you try again.'
  return false
}

async function add(event: Event) {
  event.preventDefault()
  if (busy) return
  said = ''
  const address = url.trim()
  if (!address || !title.trim()) {
    problem = 'Give an address and a title.'
    return
  }
  busy = true
  const found = known?.find(({ key }) => key === chosen)
  const link = {
    url: address,
    title: title.trim(),
    ...(found && { connection: found.connection, id: found.id }),
  }
  if (await save((links) => [...links, link])) {
    url = ''
    title = ''
    chosen = ''
    said = found ? 'Added. Its state is on the map.' : 'Added. Flab can’t see inside it.'
  }
  busy = false
}

async function remove(link: Link) {
  if (busy) return
  busy = true
  said = ''
  const at = rows.findIndex((row) => row.link.url === link.url)
  // Before it is written, or its row would be gone for a moment, and the keyboard with it.
  const others = removed.filter((one) => one.link.url !== link.url)
  removed = [...others, { link, at }]
  if (await save((links) => links.filter(({ url }) => url !== link.url))) {
    said = `“${visibly(link.title)}” is removed.`
  } else removed = others
  busy = false
}

async function putBack(link: Link) {
  if (busy) return
  busy = true
  said = ''
  const at = rows.findIndex((row) => row.link.url === link.url)
  if (await save((links) => links.toSpliced(at, 0, link))) {
    removed = removed.filter((one) => one.link.url !== link.url)
    said = `“${visibly(link.title)}” is back.`
  }
  busy = false
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="links-title"
  onclose={() => onClose(changed)}
>
  <form onsubmit={add} novalidate>
    <div class="body">
      <h2 id="links-title" class="panel-title">Links of “{visibly(work.title)}”</h2>
      <p class="small quiet">Things elsewhere that belong to it, such as a foreman at a service.</p>
      <label for="link-url">Address</label>
      <!-- svelte-ignore a11y_autofocus: it is what this is for -->
      <input id="link-url" type="url" autofocus placeholder="https://…" bind:value={url}>
      <label for="link-title">Title</label>
      <input id="link-title" type="text" maxlength="200" bind:value={title}>
      {#if known}
        <label for="link-known">The same thing on a connection</label>
        <select id="link-known" bind:value={chosen}>
          <option value="">None of them</option>
          {#each known as one (one.key)}
            <option value={one.key}>{one.words}</option>
          {/each}
        </select>
        {#if known.length === 0}
          <p class="small quiet">The connections name nothing right now.</p>
        {/if}
      {:else}
        <p class="small quiet known">
          If a connection knows the thing, the map can show its state.
          <button type="button" aria-disabled={looking} onclick={() => !looking && look()}>
            {looking ? 'Asking…' : 'Look at the connections'}
          </button>
        </p>
      {/if}
      <!-- Below the fields, so that adding one moves none of them. -->
      {#if rows.length > 0}
        <ul aria-label="Links">
          {#each rows as { link, isRemoved } (link.url)}
            <li class={[isRemoved && 'removed']}>
              <span>
                <strong>{visibly(link.title)}</strong>
                <span class="small quiet">{visibly(link.url)}</span>
              </span>
              <!-- One button, so that the keyboard stays on it. -->
              <button
                type="button"
                aria-label="{isRemoved ? 'Put back' : 'Remove'} {visibly(link.title)}"
                onclick={() => (isRemoved ? putBack(link) : remove(link))}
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
        <button type="submit" class="main" aria-disabled={busy}>Add the link</button>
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

  input,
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

  .known {
    margin-top: 16px;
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
