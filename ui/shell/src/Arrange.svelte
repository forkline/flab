<!--
  Arranging the workspace in front: its bar, what is said about each step, the keys, and on a phone
  the list, which changes only the order there.
-->
<script lang="ts">
import { tick, untrack } from 'svelte'
import type { FileColumn } from './api.ts'
import { type Arranger, followsWords, type Here, idOf, nameOf, slotOf } from './arranging.svelte.ts'
import { type Opened, type Tool, titleOf } from './board.svelte.ts'
import { modal } from './hands.ts'
import Icon from './Icon.svelte'
import { chosenKeys } from './keys.svelte.ts'
import { type Direction, type Edge, itemsAt, type Spot } from './layout.ts'
import Place from './Place.svelte'
import type { Adds } from './shared.ts'
import { quoted } from './visibly.ts'

interface Props {
  arranger: Arranger
  here: Here
  tools: readonly Tool[]
  adds: Adds
  phone: boolean
  /** The workspace in the page, in which the panels are looked for. */
  root: HTMLElement | undefined
  /** To the form for a new panel. Missing if Flab can't make one. */
  onMake?: ((spot: Spot | undefined) => void) | undefined
  /** Brings a panel to the front, among its tabs. */
  show(slot: number): void
  /** Arranging has ended, and the keyboard goes back to where it began. */
  onDone(): void
}

const { arranger, here, tools, adds, phone, root, show, onDone, onMake }: Props = $props()

const id = $derived(here.workspace.id)
const isOn = $derived(arranger.on === id)

/** The dialog about one panel, or to add one. */
let placing = $state.raw<{ slot: Opened | undefined }>()
/** A panel that others follow, which the person is about to leave out. */
let leaving = $state.raw<{ id: string; followers: string[] }>()

const handle = (panel: string) =>
  root?.querySelector<HTMLElement>(
    phone ? `[data-row="${panel}"] .more` : `[data-panel="${panel}"] .handle`,
  )

/** Gives the keyboard to a panel, so that the next key is about it. */
export async function focus(panel: string | undefined) {
  const slot = panel ? slotOf(here.board, panel) : undefined
  if (slot) show(slot.id)
  await tick()
  const found = (panel && handle(panel)) || root?.querySelector<HTMLElement>('.arranging button')
  found?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  found?.focus({ preventScroll: true })
}

export async function start() {
  arranger.start(here)
  await tick()
  const [first] = here.board.ordered()
  await focus(first && idOf(first))
}

export function place(slot: Opened | undefined) {
  placing = { slot }
}

export function remove(panel: string) {
  const followers = arranger.followers(here, panel)
  if (followers.length > 0) leaving = { id: panel, followers }
  else void leaveOut(panel)
}

async function leaveOut(panel: string) {
  const order = here.board.ordered().flatMap((slot) => idOf(slot) ?? [])
  const at = order.indexOf(panel)
  leaving = undefined
  arranger.remove(here, panel)
  await focus(order[at + 1] ?? order[at - 1])
}

/** How large the items at a line are on the screen. One that isn't there counts like the others. */
export function sizesAt(edge: Edge, columns: FileColumn[]): number[] {
  const side = edge.axis === 'width' ? 'width' : 'height'
  const sizes = itemsAt(columns, edge).map((panels) => {
    const boxes = panels.flatMap((panel) => {
      const box = root?.querySelector(`[data-panel="${panel}"]`)?.getBoundingClientRect()
      return box && box[side] > 0 ? [box] : []
    })
    if (boxes.length === 0) return 0
    return edge.axis === 'width'
      ? Math.max(...boxes.map((box) => box.right)) - Math.min(...boxes.map((box) => box.left))
      : Math.max(...boxes.map((box) => box.bottom)) - Math.min(...boxes.map((box) => box.top))
  })
  const seen = sizes.filter((size) => size > 0)
  const usual = seen.reduce((sum, size) => sum + size, 0) / (seen.length || 1)
  return sizes.map((size) => Math.round(size || usual || 1))
}

export function grow(panel: string, axis: Edge['axis'], by: number) {
  arranger.grow(here, panel, axis, by, sizesAt)
}

const arrows: Record<string, Direction> = {
  ArrowLeft: 'left',
  ArrowRight: 'right',
  ArrowUp: 'up',
  ArrowDown: 'down',
}

/** The panel in that direction that is nearest, as one sees them. */
function neighbour(from: Element, direction: Direction) {
  const middle = (element: Element) => {
    const { left, top, width, height } = element.getBoundingClientRect()
    return { x: left + width / 2, y: top + height / 2, width }
  }
  const at = middle(from)
  const found = [...(root?.querySelectorAll('.handle') ?? [])].flatMap((other) => {
    if (other === from || !other.checkVisibility()) return []
    const to = middle(other)
    const [dx, dy] = [to.x - at.x, to.y - at.y]
    const ahead = { left: -dx, right: dx, up: -dy, down: dy }[direction]
    const aside = Math.abs(direction === 'left' || direction === 'right' ? dy : dx)
    return ahead > 1 ? [{ other: other as HTMLElement, far: ahead + 2 * aside }] : []
  })
  return found.sort((a, b) => a.far - b.far)[0]?.other
}

/** The keys while the bar of a panel has the keyboard. */
export async function key(event: KeyboardEvent, slot: Opened) {
  const panel = idOf(slot)
  if (!panel || event.ctrlKey || event.metaKey) return
  const direction = arrows[event.key]
  if (event.key === 'Delete') {
    event.preventDefault()
    remove(panel)
  } else if (!direction) return
  else if (event.altKey) {
    event.preventDefault()
    const axis = direction === 'left' || direction === 'right' ? 'width' : 'height'
    grow(panel, axis, direction === 'right' || direction === 'down' ? 5 : -5)
  } else if (event.shiftKey) {
    event.preventDefault()
    arranger.step(here, panel, direction)
    await focus(panel)
  } else {
    const next = neighbour(event.currentTarget as Element, direction)
    if (!next) return
    event.preventDefault()
    next.focus()
    next.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  }
}

function end() {
  arranger.done()
  onDone()
}

function onkeydown(event: KeyboardEvent) {
  if (!isOn || event.defaultPrevented || !root?.checkVisibility()) return
  if (document.querySelector('dialog[open]')) return
  if (event.key === 'Escape') {
    event.preventDefault()
    arranger.putBack(here)
    end()
    return
  }
  const action = chosenKeys.actionFor(event)
  if (action !== 'arrange_undo' && action !== 'arrange_redo') return
  event.preventDefault()
  if (action === 'arrange_redo') arranger.redo(here)
  else arranger.undo(here)
}

// What is opened while arranging is a part of the layout, like the rest.
$effect(() => {
  if (isOn && here.board.slots.some((slot) => !idOf(slot))) untrack(() => arranger.takeIn(here))
})

const rows = $derived(
  here.board.ordered().flatMap((slot) => {
    const panel = idOf(slot)
    return panel ? [{ slot, panel }] : []
  }),
)
</script>

<svelte:window {onkeydown} />

{#if isOn}
  <fieldset class="arranging" aria-label="Arranging">
    <button aria-disabled={!arranger.canUndo(id)} onclick={() => arranger.undo(here)}>Undo</button>
    <button aria-disabled={!arranger.canRedo(id)} onclick={() => arranger.redo(here)}>Redo</button>
    <!-- Where there is none yet, the button is in the middle. -->
    {#if here.board.slots.length > 0}
      <button aria-haspopup="dialog" onclick={() => place(undefined)}>Add a panel</button>
    {/if}
    {#if !phone}
      <button aria-pressed={arranger.lines} onclick={() => (arranger.lines = !arranger.lines)}>
        Connections
      </button>
    {/if}
    <button
      aria-disabled={!arranger.canPutBack(here.workspace)}
      onclick={() => arranger.putBack(here)}
    >
      Put back
    </button>
    <button class="done" onclick={end}>Done</button>
  </fieldset>
  <p class="quiet">
    {#if phone}
      The order here is only for a phone. Adding and removing count on every screen.
    {:else}
      Drag a panel by its name. With the keyboard: arrows choose, Shift moves, Alt resizes, Enter
      opens Place, Delete removes, Escape puts everything back.
    {/if}
  </p>
{/if}
<!-- Always there, so that a screen reader says what is put into it. -->
<p class={isOn && arranger.said ? 'said' : 'words'} role="status">{isOn ? arranger.said : ''}</p>

{#if isOn && phone}
  <ol aria-label="Panels, in the order on a phone">
    {#each rows as { slot, panel } (slot.id)}
      <li data-row={panel}>
        <span class="name">
          <strong>{titleOf(slot)}</strong>
          <small>{followsWords(here.board, slot)}</small>
        </span>
        <button aria-label="Move {titleOf(slot)} up" onclick={() => arranger.shift(here, panel, -1)}>
          <Icon path="M12 19V5M6 11l6-6 6 6" />
        </button>
        <button
          aria-label="Move {titleOf(slot)} down"
          onclick={() => arranger.shift(here, panel, 1)}
        >
          <Icon path="M12 5v14M6 13l6 6 6-6" />
        </button>
        <button
          class="more"
          aria-label="More about {titleOf(slot)}"
          aria-haspopup="dialog"
          onclick={() => place(slot)}
        >
          <Icon path="M5 12h.01M12 12h.01M19 12h.01" />
        </button>
      </li>
    {/each}
  </ol>
{/if}

<!-- A new one each time: a dialog that has closed says so only a moment later. -->
{#each placing ? [placing] : [] as opened (opened)}
  <Place
    {arranger}
    {here}
    slot={opened.slot}
    {tools}
    {adds}
    {phone}
    onGrow={grow}
    onRemove={remove}
    onMake={onMake && ((spot) => {
      end()
      onMake(spot)
    })}
    onClose={(panel) => {
      // Another one has been opened since, and this one was the last to hear that it closed.
      if (placing !== opened) return
      placing = undefined
      // A question about leaving it out has the keyboard first.
      if (!leaving) void focus(panel)
    }}
  />
{/each}

{#if leaving}
  <dialog
    {@attach modal}
    aria-labelledby="leave-title"
    closedby="any"
    onclose={() => (leaving = undefined)}
  >
    <h2 id="leave-title" class="panel-title">Remove {quoted(nameOf(here.board, leaving.id))}?</h2>
    <p>
      {leaving.followers.map(quoted).join(' and ')}
      {leaving.followers.length === 1 ? 'follows' : 'follow'} it, and will show nothing until you
      choose what to follow.
    </p>
    <div>
      <button onclick={() => (leaving = undefined)}>Keep it</button>
      <button onclick={() => leaving && leaveOut(leaving.id)}>Remove</button>
    </div>
  </dialog>
{/if}

<style>
  fieldset {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    border: 0;
  }

  [aria-disabled='true'] {
    opacity: 0.55;
  }

  button[aria-pressed='true'] {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .done {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .said {
    flex: none;
    font-weight: 600;
  }

  .words {
    position: absolute;
    overflow: hidden;
    clip-path: inset(50%);
    width: 1px;
    height: 1px;
    white-space: nowrap;
  }

  ol {
    display: grid;
    flex: 1;
    gap: 8px;
    align-content: start;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-panel);
    background: var(--flab-panel);
  }

  .name {
    display: grid;
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  li button {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    padding: 0;
  }

  dialog {
    width: min(420px, 100vw - 24px);
    padding: 20px;
  }

  dialog div {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 18px;
  }
</style>
