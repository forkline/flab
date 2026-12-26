<!--
  What is drawn over the panels while arranging: the six places where a dragged panel can go, the
  lines between panels that can be dragged, and who follows whom. It is in the box of the panels and
  scrolls with them. Nothing moves before the pointer is let go.
-->
<script lang="ts">
import type { FileColumn } from './api.ts'
import { type Arranger, type Here, idOf, nameOf } from './arranging.svelte.ts'
import { titleOf } from './board.svelte.ts'
import { kindColor, kindName } from './kinds.ts'
import { type Edge, edges, itemsAt, type Side } from './layout.ts'

interface Props {
  arranger: Arranger
  here: Here
  sizesAt(edge: Edge, columns: FileColumn[]): number[]
}

const { arranger, here, sizesAt }: Props = $props()

interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

const zones: [Side | 'swap', string][] = [
  ['above', 'Above'],
  ['left', 'Left'],
  ['tab', 'As a tab'],
  ['swap', 'Swap'],
  ['right', 'Right'],
  ['below', 'Below'],
]

let layer = $state<HTMLElement>()
/** Where the panels are, by their ids, counted from the corner of the box that scrolls. */
let boxes = $state.raw<Record<string, Box>>({})
let size = $state.raw({ width: 0, height: 0 })

/** The panel that is being dragged, and where the pointer would put it. */
let dragged = $state.raw<{ id: string; x: number; y: number }>()
let over = $state.raw<{ id: string; zone?: string | undefined }>()
/** The line that is being dragged, by how far it has gone. */
let pulled = $state.raw<{ edge: Edge; by: number; x: number; y: number }>()

function measure() {
  const box = layer?.parentElement
  if (!box) return
  const corner = box.getBoundingClientRect()
  const found: Record<string, Box> = {}
  for (const slot of box.querySelectorAll<HTMLElement>(':scope > [data-panel]')) {
    const own = slot.getBoundingClientRect()
    if (own.width === 0) continue
    const left = own.left - corner.left + box.scrollLeft
    const top = own.top - corner.top + box.scrollTop
    found[slot.dataset.panel as string] = {
      left,
      top,
      right: left + own.width,
      bottom: top + own.height,
    }
  }
  boxes = found
  const all = Object.values(found)
  size = {
    width: Math.max(0, ...all.map(({ right }) => right)),
    height: Math.max(0, ...all.map(({ bottom }) => bottom)),
  }
}

/** After the page has placed what changed. */
$effect(() => {
  here.board.slots.map((slot) => [slot.panel, slot.inputs])
  arranger.lines
  const box = layer?.parentElement
  if (!box) return
  let frame = requestAnimationFrame(measure)
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(measure)
  })
  observer.observe(box)
  for (const slot of box.querySelectorAll(':scope > [data-panel]')) observer.observe(slot)
  return () => {
    cancelAnimationFrame(frame)
    observer.disconnect()
  }
})

const union = (panels: string[]): Box | undefined => {
  const all = panels.flatMap((panel) => boxes[panel] ?? [])
  if (all.length === 0) return
  return {
    left: Math.min(...all.map(({ left }) => left)),
    top: Math.min(...all.map(({ top }) => top)),
    right: Math.max(...all.map(({ right }) => right)),
    bottom: Math.max(...all.map(({ bottom }) => bottom)),
  }
}

/** The lines between two things, which the pointer can move. */
const handles = $derived.by(() => {
  if (!layer || Object.keys(boxes).length === 0) return []
  // Not `arrangement()`, which writes, and nothing is written while the page is worked out.
  const columns = here.workspace.layout?.columns ?? []
  const seen = (id: string) => boxes[id] !== undefined
  const flows = here.workspace.layout?.flows === true
  return edges(columns, { seen }).flatMap((edge) => {
    if (flows && edge.axis === 'height') return []
    const items = itemsAt(columns, edge).map(union)
    const first = items[edge.index]
    const next = items.slice(edge.index + 1).find((item) => item !== undefined)
    if (!first || !next) return []
    const upright = edge.axis === 'width'
    const middle = upright ? (first.right + next.left) / 2 : (first.bottom + next.top) / 2
    const from = upright ? Math.min(first.top, next.top) : Math.min(first.left, next.left)
    const to = upright ? Math.max(first.bottom, next.bottom) : Math.max(first.right, next.right)
    const style = upright
      ? `left:${middle - 12}px;top:${from}px;width:24px;height:${to - from}px`
      : `left:${from}px;top:${middle - 12}px;width:${to - from}px;height:24px`
    return [{ edge, upright, style, key: JSON.stringify(edge) }]
  })
})

/** Where the line from the middle of one box to the middle of another leaves the first. */
function border(box: Box, towards: { x: number; y: number }) {
  const [x, y] = [(box.left + box.right) / 2, (box.top + box.bottom) / 2]
  const [dx, dy] = [towards.x - x, towards.y - y]
  const across = dx ? (box.right - box.left) / 2 / Math.abs(dx) : Number.POSITIVE_INFINITY
  const down = dy ? (box.bottom - box.top) / 2 / Math.abs(dy) : Number.POSITIVE_INFINITY
  const part = Math.min(across, down, 1)
  return { x: x + dx * part, y: y + dy * part }
}

const middleOf = (box: Box) => ({ x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2 })
/** So that two kinds differ also without their colours. */
const dashes = ['none', '10 6', '3 5', '14 4 3 4']

/** Who follows whom, a line from the one that selects to the one that follows. */
const lines = $derived.by(() => {
  if (!arranger.lines) return []
  const kinds: string[] = []
  return here.board.slots.flatMap((slot) =>
    Object.entries(slot.inputs).flatMap(([input, source]) => {
      if (!('follow' in source)) return []
      const on = here.board.slots.find((one) => one.id === Number.parseInt(source.follow, 10))
      const [from, to] = [on && boxes[idOf(on) ?? ''], boxes[idOf(slot) ?? '']]
      if (!on || !from || !to) return []
      const kind = slot.tool.inputs[input] ?? ''
      if (!kinds.includes(kind)) kinds.push(kind)
      const start = border(from, middleOf(to))
      const end = border(to, middleOf(from))
      // Behind the middle, so that two lines between the same panels don't share a label.
      const part = from.left <= to.left ? 0.6 : 0.4
      return [
        {
          key: `${slot.id}/${input}`,
          start,
          end,
          label: { x: start.x + (end.x - start.x) * 0.5, y: start.y + (end.y - start.y) * part },
          words: `${titleOf(slot)} follows ${titleOf(on)}: ${kindName(kind).toLowerCase()}`,
          colour: kindColor(kind),
          dash: dashes[kinds.indexOf(kind) % dashes.length],
        },
      ]
    }),
  )
})

/** What can scroll, from the box of the panels outwards. */
function scrollers(from: Element) {
  const found: Element[] = []
  for (let at: Element | null = from; at; at = at.parentElement) {
    const { overflowX, overflowY } = getComputedStyle(at)
    if (/auto|scroll/.test(`${overflowX} ${overflowY}`)) found.push(at)
  }
  return found
}

/** How close to an edge the pointer makes it scroll. */
const near = 40

function scrollAt(x: number, y: number) {
  const box = layer?.parentElement
  for (const element of box ? scrollers(box) : []) {
    const { left, right, top, bottom } = element.getBoundingClientRect()
    const towards = (at: number, from: number, to: number) =>
      at < from + near ? -12 : at > Math.min(to, innerWidth) - near ? 12 : 0
    element.scrollBy(towards(x, left, right), towards(y, top, Math.min(bottom, innerHeight)))
  }
}

/** Follows the pointer until it is let go, or `Escape` stops it. */
function follow(move: (event: PointerEvent) => void, drop: () => void, stop: () => void) {
  const gone = new AbortController()
  const { signal } = gone
  const end = () => {
    gone.abort()
    stop()
  }
  addEventListener('pointermove', move, { signal })
  addEventListener(
    'pointerup',
    () => {
      drop()
      end()
    },
    { signal },
  )
  addEventListener('pointercancel', end, { signal })
  addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Escape') return
      // It stops the drag, and doesn't put back what was arranged before.
      event.preventDefault()
      event.stopImmediatePropagation()
      end()
    },
    { signal, capture: true },
  )
}

function aim(x: number, y: number) {
  const under = document.elementsFromPoint(x, y)
  const zone = under.find((element) => element.matches('[data-zone]')) as HTMLElement | undefined
  const slot = under
    .map((element) => element.closest<HTMLElement>('[data-panel]'))
    .find((element) => element && element.parentElement === layer?.parentElement)
  const id = slot?.dataset.panel ?? (zone ? over?.id : undefined)
  over = id && id !== dragged?.id ? { id, zone: zone?.dataset.zone } : undefined
}

export function drag(event: PointerEvent, id: string) {
  if (event.button !== 0) return
  const start = { x: event.clientX, y: event.clientY }
  let pointer = start
  let frame = 0
  const scrolling = () => {
    if (dragged) {
      scrollAt(pointer.x, pointer.y)
      aim(pointer.x, pointer.y)
    }
    frame = requestAnimationFrame(scrolling)
  }
  follow(
    ({ clientX: x, clientY: y }) => {
      pointer = { x, y }
      // A press that trembles is no drag.
      if (!dragged && Math.hypot(x - start.x, y - start.y) < 6) return
      dragged = { id, x, y }
      if (!frame) frame = requestAnimationFrame(scrolling)
      aim(x, y)
    },
    () => {
      if (!dragged || !over?.zone) return
      if (over.zone === 'swap') arranger.swap(here, id, over.id)
      else arranger.move(here, id, { panel: over.id, side: over.zone as Side })
    },
    () => {
      cancelAnimationFrame(frame)
      dragged = undefined
      over = undefined
    },
  )
}

function pull(event: PointerEvent, edge: Edge, upright: boolean) {
  if (event.button !== 0 || arranger.settling) return
  event.preventDefault()
  const start = upright ? event.clientX : event.clientY
  const columns = here.board.arrangement().columns
  const sizes = sizesAt(edge, columns)
  const all = sizes.reduce((sum, one) => sum + one, 0)
  follow(
    ({ clientX: x, clientY: y }) => {
      pulled = { edge, x, y, by: Math.round((((upright ? x : y) - start) / all) * 100) }
    },
    () => {
      if (pulled?.by) arranger.resize(here, edge, pulled.by, sizesAt)
    },
    () => {
      pulled = undefined
    },
  )
}

const target = $derived(over ? boxes[over.id] : undefined)
</script>

<div class="layer" bind:this={layer}>
  {#if arranger.lines}
    <svg width={size.width} height={size.height} aria-hidden="true">
      <defs>
        <marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto">
          <path d="M0 0L10 5L0 10z" fill="context-stroke" />
        </marker>
      </defs>
      {#each lines as { key, start, end, colour, dash } (key)}
        <path class="under" d="M{start.x} {start.y}L{end.x} {end.y}" />
        <path
          class="line"
          d="M{start.x} {start.y}L{end.x} {end.y}"
          style:stroke={colour}
          stroke-dasharray={dash}
          marker-end="url(#arrow)"
        />
      {/each}
    </svg>
    <ul aria-label="Connections">
      {#each lines as { key, label, words, colour } (key)}
        <li style="left:{label.x}px;top:{label.y}px" style:border-color={colour}>{words}</li>
      {/each}
    </ul>
  {/if}
  {#each handles as { edge, upright, style, key } (key)}
    <div
      class={['pull', upright ? 'upright' : 'level']}
      aria-hidden="true"
      data-edge={key}
      {style}
      onpointerdown={(event) => pull(event, edge, upright)}
    ></div>
  {/each}
  {#if pulled}
    <span class="chip" style="left:{pulled.x}px;top:{pulled.y}px">
      {pulled.by > 0 ? '+' : ''}{pulled.by}%
    </span>
  {/if}
  {#if target}
    <div
      class="zones"
      style="left:{target.left}px;top:{target.top}px;width:{target.right -
        target.left}px;height:{target.bottom - target.top}px"
    >
      {#each zones as [zone, words] (zone)}
        <div class={['zone', zone, over?.zone === zone && 'aimed']} data-zone={zone}>{words}</div>
      {/each}
    </div>
  {/if}
  {#if dragged}
    <span class="chip" style="left:{dragged.x}px;top:{dragged.y}px">
      {nameOf(here.board, dragged.id)}
    </span>
  {/if}
</div>

<style>
  .layer {
    position: absolute;
    top: 0;
    left: 0;
    z-index: 3;
  }

  svg {
    position: absolute;
    overflow: visible;
    pointer-events: none;
    fill: none;
  }

  /* A line of the page's colour below, so that it can be told from what it crosses. */
  .under {
    stroke: var(--flab-panel);
    stroke-width: 7;
  }

  .line {
    stroke-width: 3;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    position: absolute;
    width: max-content;
    max-width: 220px;
    padding: 3px 8px;
    border: 2px solid;
    border-radius: min(var(--flab-shape-button), 10px);
    background: var(--flab-panel);
    color: var(--flab-text);
    font-size: var(--flab-type-size-small);
    translate: -50% -50%;
    pointer-events: none;
  }

  .pull {
    position: absolute;
    touch-action: none;
  }

  .upright {
    cursor: col-resize;
  }

  .level {
    cursor: row-resize;
  }

  .pull::after {
    position: absolute;
    content: '';
    border-radius: 2px;
    background: var(--flab-text-quiet);
  }

  .upright::after {
    inset: 30% 10px;
  }

  .level::after {
    inset: 10px 30%;
  }

  .zones {
    position: absolute;
    display: grid;
    grid-template-areas:
      'above above above above'
      'left tab swap right'
      'below below below below';
    grid-template-columns: 1fr 1.3fr 1.3fr 1fr;
    grid-template-rows: minmax(24px, 1fr) minmax(24px, 1.4fr) minmax(24px, 1fr);
    gap: 4px;
    padding: 4px;
  }

  .zone {
    display: grid;
    place-items: center;
    min-width: 24px;
    border: 2px solid var(--flab-text-quiet);
    border-radius: min(var(--flab-shape-button), 10px);
    background: var(--flab-panel);
    color: var(--flab-text);
    font-size: var(--flab-type-size-small);
    font-weight: 600;
    text-align: center;
  }

  .above {
    grid-area: above;
  }

  .left {
    grid-area: left;
  }

  .tab {
    grid-area: tab;
  }

  .swap {
    grid-area: swap;
  }

  .right {
    grid-area: right;
  }

  .below {
    grid-area: below;
  }

  .aimed {
    background: var(--flab-accent-fill);
    border-color: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  /* Follows the pointer, which the page counts from the corner of the window. */
  .chip {
    position: fixed;
    z-index: 4;
    padding: 4px 10px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-text);
    color: var(--flab-panel);
    font-weight: 600;
    translate: 12px 12px;
    pointer-events: none;
  }
</style>
