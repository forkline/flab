<script lang="ts">
/**
 * Lies over the shown page while somebody points at a part of it. It is Flab's own, so the page gets
 * none of these presses and keys. Where the page helps, its elements are outlined. See
 * `docs/decisions/0111`.
 */
import { onMount, tick } from 'svelte'
import type { Mark } from './marks.ts'
import type { PageSays } from './page-says.svelte.ts'
import { type Box, nameOf, nameOfPlace, type Part, type View, within } from './spot.ts'

interface Props {
  /** Where the page is in this, and how much smaller it is shown. */
  left: number
  width: number
  height: number
  scale: number
  says: PageSays | undefined
  waiting: readonly Mark[]
  /** Gives back why it doesn't work. */
  onAdd(key: string, comment: string, box: Box, part: Part | undefined): Promise<string | undefined>
  /** Asks the agent for the script, if that wasn't done yet. */
  onHelp: (() => Promise<string | undefined>) | undefined
  onLeave(): void
}

const { left, width, height, scale, says, waiting, onAdd, onHelp, onLeave }: Props = $props()

interface Aim {
  box: Box
  part?: Part | undefined
}
/** What is under the pointer or was reached with a key. */
let aim = $state.raw<Aim>()
/** Where the first corner of a rectangle is. */
let from: [number, number] | undefined
/** What somebody writes on now. */
let chosen = $state.raw<Aim & { key: string }>()
/** It stays when somebody presses at another place. */
let words = $state('')
let problem = $state('')
let isAdding = false
/** The page is asked what was chosen. What the pointer does meanwhile changes nothing. */
let isChoosing = false
/** Those of this pointing, at the places where they were made. */
let marks = $state.raw<(Aim & { key: string })[]>([])

const keysId = $props.id()
let sheet: HTMLElement
let input = $state<HTMLTextAreaElement>()
let room = $state(0)
const form = $state({ width: 0, height: 0 })

const view = $derived<View>([width / scale, height / scale])
const shown = $derived(chosen ?? aim)
const placed = $derived(marks.filter(({ key }) => waiting.some((one) => one.key === key)))
const nameOfAim = ({ box, part }: Aim) => (part ? nameOf(part) : nameOfPlace(box))

// Their places count only for the size that the page had then.
let sizeBefore = ''
$effect(() => {
  const size = view.join()
  if (sizeBefore && size !== sizeBefore) [marks, aim, chosen] = [[], undefined, undefined]
  sizeBefore = size
})

const styleOf = ([x, y, wide, high]: Box) =>
  wide > 0 || high > 0
    ? `left: ${x * scale}px; top: ${y * scale}px; width: ${wide * scale}px; height: ${high * scale}px`
    : `left: ${x * scale - 12}px; top: ${y * scale - 12}px; width: 24px; height: 24px; border-radius: 50%`

/** Below the place, or above it, or where there is room. */
const place = $derived.by(() => {
  if (!chosen) return ''
  const [x, y, , high] = chosen.box
  const gap = high > 0 ? 8 : 20
  const [above, below] = [y * scale - gap - form.height, (y + high) * scale + gap]
  const most = height - form.height - 8
  const top = below <= most ? below : above >= 8 ? above : most
  const start = Math.min(Math.max(left + x * scale, 8), room - form.width - 8)
  return `left: ${Math.max(0, start)}px; top: ${Math.max(0, top)}px`
})

function at({ clientX, clientY }: MouseEvent): [number, number] {
  const { left: x, top: y } = sheet.getBoundingClientRect()
  const [wide, high] = view
  const into = (value: number, most: number) => Math.min(Math.max(value / scale, 0), most)
  return [into(clientX - x, wide), into(clientY - y, high)]
}

/** One after the other, and only the latest. */
let asking: Promise<unknown> | undefined
let wanted: [number, number] | undefined
async function look(place: [number, number]) {
  wanted = place
  if (asking || isChoosing || !says?.isHere) return
  while (wanted && !isChoosing) {
    const box: Box = [...wanted, 0, 0]
    wanted = undefined
    const mine = says.at(box)
    asking = mine
    const part = await mine
    if (!from && !chosen && !isChoosing) aim = part && { box: part.box, part }
  }
  asking = undefined
}

// The pointer may be there before the page says that it can help.
$effect(() => {
  if (says?.isHere && wanted) void look(wanted)
})

function down(event: PointerEvent) {
  if (event.button !== 0 || !event.isPrimary) return
  event.preventDefault()
  sheet.setPointerCapture(event.pointerId)
  from = at(event)
}

/** In pixels of the screen. Less than that is a press. */
const drawn = 6

function boxTo(to: [number, number]): Box | undefined {
  if (!from) return
  const [x, y] = [Math.min(from[0], to[0]), Math.min(from[1], to[1])]
  const [wide, high] = [Math.abs(from[0] - to[0]), Math.abs(from[1] - to[1])]
  return Math.max(wide, high) * scale < drawn ? undefined : [x, y, wide, high]
}

function move(event: PointerEvent) {
  const to = at(event)
  const box = boxTo(to)
  if (box) [aim, chosen] = [{ box }, undefined]
  else if (!from && !chosen && event.pointerType !== 'touch') void look(to)
}

async function up(event: PointerEvent) {
  if (!from) return
  const to = at(event)
  const box = boxTo(to) ?? [...to, 0, 0]
  from = undefined
  const isDrawn = box[2] > 0 || box[3] > 0
  // One can write at once. What is there is told a moment later.
  const key = crypto.randomUUID()
  choose({ box }, key)
  isChoosing = true
  const part = await says?.at(box)
  isChoosing = false
  if (part && chosen?.key === key) chosen = { key, box: isDrawn ? box : part.box, part }
}

function choose(next: Aim, key: string = crypto.randomUUID()) {
  problem = ''
  aim = undefined
  chosen = { ...next, key }
  void tick().then(() => input?.focus({ preventScroll: true }))
}

function change(mark: Aim & { key: string }) {
  words = waiting.find(({ key }) => key === mark.key)?.comment ?? ''
  choose(mark, mark.key)
}

function leaveForm() {
  ;[chosen, problem] = [undefined, '']
  sheet.focus({ preventScroll: true })
}

async function add() {
  const [comment, now] = [words.trim(), chosen]
  if (!comment || !now || isAdding) return
  isAdding = true
  const why = await onAdd(now.key, comment, now.box, now.part)
  isAdding = false
  if (why !== undefined) {
    problem = why
    return
  }
  marks = [...marks.filter(({ key }) => key !== now.key), now]
  ;[chosen, words, problem] = [undefined, '', '']
  await tick()
  // Mostly it is in the field below the conversation now. On a phone that isn't in sight.
  if (!document.activeElement || document.activeElement === document.body)
    sheet.focus({ preventScroll: true })
}

async function help() {
  problem = (await onHelp?.()) ?? ''
  input?.focus({ preventScroll: true })
}

function wrote(event: KeyboardEvent) {
  if (event.isComposing) return
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    leaveForm()
  } else if (event.key === 'Enter' && !event.shiftKey && event.target === input) {
    event.preventDefault()
    void add()
  }
}

const arrows: Record<string, readonly [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
}
/** So far one press on an arrow goes, in pixels of the screen. */
const stride = 16

async function key(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey || event.target !== sheet) return
  if (event.key === 'Escape') {
    event.preventDefault()
    event.stopPropagation()
    return onLeave()
  }
  if (event.key === 'Enter' || event.key === ' ') {
    event.preventDefault()
    if (aim) choose(aim)
    return
  }
  const arrow = arrows[event.key]
  if (!arrow) return
  event.preventDefault()
  const [right, below] = arrow
  if (says?.isHere) {
    const part = await says.next(right + below > 0 ? 1 : -1)
    marks = []
    if (part && !chosen) aim = { box: part.box, part }
    return
  }
  const by = stride / scale
  const [x, y, wide, high] = aim?.box ?? [view[0] / 2, view[1] / 2, 0, 0]
  const box: Box = event.shiftKey
    ? [x, y, Math.max(0, wide + right * by), Math.max(0, high + below * by)]
    : [x + right * by, y + below * by, wide, high]
  if (!aim && !event.shiftKey) aim = { box: [x, y, 0, 0] }
  else aim = { box: within(box, view) }
}

/** Only the page can move what is in it. */
function turn(event: WheelEvent) {
  if (!says?.isHere || chosen) return
  event.preventDefault()
  const lines = event.deltaMode === 1 ? 20 : 1
  marks = []
  aim = undefined
  void says.scroll(...at(event), event.deltaX * lines, event.deltaY * lines)
}

/** As high as what is in it. */
const grows = (area: HTMLTextAreaElement) => {
  void words
  area.style.height = 'auto'
  area.style.height = `${area.scrollHeight + 2}px`
}

onMount(() => sheet.focus({ preventScroll: true }))
</script>

<div class="over" bind:clientWidth={room}>
  <!-- An application for a screen reader, because the arrows are its own. What they reach is said below. -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="sheet"
    role="application"
    tabindex="0"
    aria-label="Point at a part of the page"
    aria-describedby={keysId}
    style="left: {left}px; width: {width}px; height: {height}px"
    bind:this={sheet}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={() => (from = undefined)}
    onpointerleave={() => {
      if (!from) aim = undefined
    }}
    onwheel={turn}
    onkeydown={key}
  >
    {#each placed as mark, at (mark.key)}
      {#if mark.key !== chosen?.key}
        <div class="box kept" style={styleOf(mark.box)}>
          <button
            class={['number', Math.min(mark.box[0], mark.box[1]) * scale < 20 && 'inside']}
            aria-label="Change the comment on {nameOfAim(mark)}"
            title={waiting.find(({ key }) => key === mark.key)?.comment}
            onpointerdown={(event) => event.stopPropagation()}
            onclick={() => change(mark)}>{at + 1}</button
          >
        </div>
      {/if}
    {/each}
    {#if shown}
      <div class={['box', !chosen && 'aimed']} style={styleOf(shown.box)}>
        {#if shown.part && !chosen}
          <span
            class={['name', shown.box[1] * scale < 24 && 'inside']}
            style="max-width: {Math.min(320, width - shown.box[0] * scale)}px">{nameOf(shown.part)}</span
          >
        {/if}
      </div>
    {/if}
    {#if !shown && placed.length === 0}
      <p class="how">Press a place, or draw around it</p>
    {/if}
    <p class="said" role="status">{aim ? nameOfAim(aim) : ''}</p>
  </div>

  <p class="said" id={keysId}>The arrows move, Enter chooses, Escape leaves.</p>

  {#if chosen}
    {const name = $derived(nameOfAim(chosen))}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <fieldset
      class="form"
      aria-label="Comment on {name}"
      style={place}
      bind:offsetWidth={form.width}
      bind:offsetHeight={form.height}
      onkeydown={wrote}
    >
      <textarea
        rows="1"
        placeholder="What should change here?"
        aria-label="What should change here?"
        bind:value={words}
        bind:this={input}
        {@attach grows}
      ></textarea>
      {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
      <div class="row">
        {#if onHelp && !says?.isHere}
          <button
            class="help"
            title="Asks the agent to add a small script to the page, for development only. Then Flab knows which element you point at, and not only where it is."
            onclick={help}>Name the element too</button
          >
        {:else}
          <span class="where">{name}</span>
        {/if}
        <button onclick={leaveForm}>Cancel</button>
        <button class="primary" aria-disabled={!words.trim()} onclick={add}>Comment</button>
      </div>
    </fieldset>
  {/if}
</div>

<style>
  .over {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .sheet {
    position: absolute;
    top: 0;
    overflow: hidden;
    outline-offset: -2px;
    cursor: crosshair;
    touch-action: none;
    user-select: none;
  }

  /* The same look as where one points in a tool of Flab's: `ui/tool/src/point.ts`. */
  .box {
    position: absolute;
    box-sizing: border-box;
    border: 2px solid var(--flab-accent-fill);
    border-radius: 4px;
    pointer-events: none;
  }

  .aimed {
    background: color-mix(in srgb, var(--flab-accent-fill) 10%, transparent);
  }

  .name {
    position: absolute;
    bottom: 100%;
    left: -2px;
    box-sizing: border-box;
    width: max-content;
    padding: 1px 8px;
    border-radius: 4px 4px 0 0;
    overflow: hidden;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
    font: 600 var(--flab-type-size-small) / 1.6 var(--flab-type-text);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* At the top of the page there is no room above. */
  .name.inside {
    top: 0;
    bottom: auto;
  }

  .number {
    position: absolute;
    top: -12px;
    left: -12px;
    display: grid;
    place-items: center;
    width: 24px;
    min-height: 24px;
    padding: 0;
    border: 2px solid #fff;
    border-radius: 50%;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
    font-size: 12px;
    font-weight: 700;
    pointer-events: auto;
  }

  /* At the edge of the page there is no room outside. */
  .number.inside {
    top: 0;
    left: 0;
  }

  .how {
    position: absolute;
    bottom: 12px;
    left: 50%;
    padding: 5px 12px;
    border-radius: 999px;
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
    font-size: var(--flab-type-size-small);
    white-space: nowrap;
    pointer-events: none;
    transform: translateX(-50%);
  }

  .said {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  .form {
    position: absolute;
    box-sizing: border-box;
    width: min(360px, calc(100% - 16px));
    min-width: 0;
    margin: 0;
    padding: 8px;
    border: 1px solid var(--flab-line);
    border-radius: min(10px, var(--flab-shape-item));
    background: var(--flab-panel);
    box-shadow: 0 6px 24px rgb(0 0 0 / 22%);
  }

  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    max-height: 140px;
    padding: 7px 9px;
    border: 1px solid var(--flab-line);
    border-radius: min(8px, var(--flab-shape-item));
    background: var(--flab-panel);
    color: var(--flab-text);
    font: inherit;
    resize: none;
  }

  .problem {
    padding: 6px 2px 0;
    color: var(--flab-bad-text);
    font-size: var(--flab-type-size-small);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-top: 8px;
  }

  .row button {
    flex: none;
    min-height: 32px;
    padding: 0 12px;
    border-radius: min(8px, var(--flab-shape-item));
    font-size: var(--flab-type-size-small);
  }

  .row .primary {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .row .primary[aria-disabled='true'] {
    opacity: 0.6;
  }

  .row .help {
    margin-right: auto;
    padding: 0 4px;
    background: none;
    color: var(--flab-text-quiet);
  }

  .where {
    flex: 1;
    min-width: 0;
    padding-left: 4px;
    overflow: hidden;
    color: var(--flab-text-quiet);
    font-size: var(--flab-type-size-small);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  @media (pointer: coarse) {
    .row button {
      min-height: 44px;
    }

    .number {
      top: -18px;
      left: -18px;
      width: 36px;
      min-height: 36px;
    }
  }
</style>
