<!--
  The workspaces: their order, which are hidden, a copy, and removing one. The order is yours, and
  Flab opens on the first one that isn't hidden.
-->
<script lang="ts">
import { tick } from 'svelte'
import { modal } from './hands.ts'

export interface Listed {
  id: string
  title: string
  hidden: boolean
  /** Flab's own, which can't be removed. */
  flabs: boolean
  /** Made in the page, with no file. */
  made: boolean
}

interface Props {
  places: Listed[]
  removed: readonly { name: string; title: string }[]
  onOrder(order: string[], hidden: string[]): Promise<void>
  onNew(from?: string): void
  onRemove(id: string): Promise<void>
  onBack(name: string): Promise<void>
  onClose(): void
}

const { places, removed, onOrder, onNew, onRemove, onBack, onClose }: Props = $props()

const first = $derived(places.find((place) => !place.hidden)?.id)
let dialog = $state<HTMLDialogElement>()
let said = $state('')

const hiddenOf = (list: Listed[]) => list.filter((one) => one.hidden).map((one) => one.id)

async function send(list: Listed[], words: string) {
  try {
    await onOrder(
      list.map(({ id }) => id),
      hiddenOf(list),
    )
    said = words
  } catch (error) {
    said = error instanceof Error ? error.message : String(error)
  }
}

async function move(at: number, by: -1 | 1) {
  const list = [...places]
  const [one] = list.splice(at, 1)
  if (!one) return
  list.splice(at + by, 0, one)
  await send(list, `${one.title} is now ${at + by + 1} of ${list.length}.`)
  // The row moved, so the keyboard goes along with it.
  await tick()
  const row = dialog?.querySelector(`[data-row="${one.id}"]`)
  const wanted = row?.querySelector<HTMLElement>(`[data-by="${by}"]:not([aria-disabled="true"])`)
  ;(wanted ?? row?.querySelector<HTMLElement>('button'))?.focus()
}

function hide(one: Listed) {
  const list = places.map((other) => (other === one ? { ...one, hidden: !one.hidden } : other))
  if (list.every((other) => other.hidden)) {
    said = 'One workspace has to stay, to land on.'
    return
  }
  void send(list, `${one.title} is ${one.hidden ? 'shown' : 'hidden'} now.`)
}
/** Says why, if Flab didn't do it. What there is stays as it was. */
async function tried(what: string, done: Promise<void>) {
  said = ''
  try {
    await done
  } catch (error) {
    said = `Flab couldn’t ${what}. ${error instanceof Error ? error.message : ''}`
  }
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="workspaces-title"
  closedby="any"
  onclose={onClose}
>
  <h2 id="workspaces-title" class="panel-title">Workspaces</h2>
  <p class="quiet small">
    The order is yours, on this computer. Flab opens on the first one, and a phone shows the first
    three. Hidden ones are in the commands.
  </p>
  <ol>
    {#each places as one, at (one.id)}
      <li data-row={one.id}>
        <span class="name">
          <strong>{one.title}</strong>
          <small class="quiet">
            {[
              one.id === first && 'Opens first',
              one.hidden && 'Hidden',
              one.made && 'Only on this computer',
            ]
              .filter(Boolean)
              .join(' · ')}
          </small>
        </span>
        <button
          data-by="-1"
          aria-label="Move {one.title} up"
          aria-disabled={at === 0}
          onclick={() => at > 0 && void move(at, -1)}>Up</button
        >
        <button
          data-by="1"
          aria-label="Move {one.title} down"
          aria-disabled={at === places.length - 1}
          onclick={() => at < places.length - 1 && void move(at, 1)}>Down</button
        >
        <button aria-label="{one.hidden ? 'Show' : 'Hide'} {one.title}" onclick={() => hide(one)}>
          {one.hidden ? 'Show' : 'Hide'}
        </button>
        <button aria-label="Copy {one.title}" onclick={() => onNew(one.id)}>Copy</button>
        {#if !one.flabs}
          <button aria-label="Remove {one.title}" onclick={() => void tried(`remove “${one.title}”`, onRemove(one.id))}>
            Remove…
          </button>
        {/if}
      </li>
    {/each}
  </ol>
  <p class="said" role="status">{said}</p>
  {#if removed.length > 0}
    <h3>Removed</h3>
    <ul>
      {#each removed as one (one.name)}
        <li>
          <span class="name">{one.title}</span>
          <button aria-label="Bring back {one.title}" onclick={() => void tried(`bring “${one.title}” back`, onBack(one.name))}>
            Bring back
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="buttons">
    <button onclick={() => onNew()}>New workspace</button>
    <button onclick={onClose}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(620px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  p {
    margin: 8px 0;
  }

  ol,
  ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .name {
    display: grid;
    flex: 1 1 180px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li button {
    min-width: 44px;
    min-height: 44px;
  }

  [aria-disabled='true'] {
    opacity: 0.55;
  }

  h3 {
    margin: 12px 0 8px;
  }

  .said:empty {
    margin: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 10px;
    margin-top: 14px;
  }
</style>
