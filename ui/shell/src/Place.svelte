<!--
  Everything that can be done with one panel while arranging, in words. Without a panel, it asks
  which tool to add, and where.
-->
<script lang="ts">
import { untrack } from 'svelte'
import type { Arranger, Here } from './arranging.svelte.ts'
import { idOf, nameOf } from './arranging.svelte.ts'
import { isSameSource, type Opened, type Source, type Tool, titleOf } from './board.svelte.ts'
import { modal } from './hands.ts'
import type { Edge, Side, Spot } from './layout.ts'
import type { Adds } from './shared.ts'
import { titleOfKind } from './shared.ts'
import { folderOf } from './tools.ts'
import { quoted } from './visibly.ts'

interface Props {
  arranger: Arranger
  here: Here
  /** Missing to add a panel. */
  slot: Opened | undefined
  tools: readonly Tool[]
  adds: Adds
  /** The order of a phone is changed in the list, and nothing there has a place or a size. */
  phone: boolean
  onGrow(id: string, axis: Edge['axis'], by: number): void
  onRemove(id: string): void
  /** To the form for a new panel, at this place. Missing if Flab can't make one. */
  onMake?: ((spot: Spot | undefined) => void) | undefined
  /** The panel that was done something with, if it is still there. */
  onClose(id: string | undefined): void
}

const { arranger, here, slot, tools, adds, phone, onGrow, onRemove, onMake, onClose }: Props = $props()

const id = $derived(slot && idOf(slot))
const others = $derived(
  here.board
    .ordered()
    .flatMap((one) => {
      const other = idOf(one)
      return other && other !== id ? [{ id: other, name: titleOf(one) }] : []
    }),
)
/** The folder tells two tools with the same title apart. */
const offered = $derived(
  tools
    .filter((tool) => tool.version !== null)
    .map((tool) => ({
      tool,
      name: tools.some((other) => other !== tool && other.title === tool.title)
        ? `${tool.title} (${folderOf(tool)})`
        : tool.title,
    }))
    .sort((a, b) => a.name.localeCompare(b.name)),
)

type Where = Side | 'swap' | 'far-left' | 'far-right'
const places: [Where, string][] = [
  ['left', 'Left of'],
  ['right', 'Right of'],
  ['above', 'Above'],
  ['below', 'Below'],
  ['tab', 'As a tab with'],
  ['swap', 'In exchange with'],
  ['far-left', 'In a column at the far left'],
  ['far-right', 'In a column at the far right'],
]
let where = $state<Where>()
let panel = $state<string>()
let tool = $state('')
const chosenWhere = $derived(where ?? (slot ? 'left' : 'far-right'))
const chosenPanel = $derived(
  others.find((one) => one.id === panel)?.id ?? others[0]?.id ?? '',
)
const isAtEdge = $derived(chosenWhere === 'far-left' || chosenWhere === 'far-right')
const spot = $derived<Spot | undefined>(
  chosenWhere === 'far-left' || chosenWhere === 'far-right'
    ? { edge: chosenWhere === 'far-left' ? 'left' : 'right' }
    : chosenWhere !== 'swap' && chosenPanel
      ? { panel: chosenPanel, side: chosenWhere }
      : undefined,
)
const chosenTool = $derived(offered.find((one) => one.tool.name === tool)?.tool)

const inputs = $derived(
  Object.entries(slot?.inputs ?? {})
    .filter(([name]) => slot && !here.board.isQuiet(slot, name))
    .map(([name, source]) => ({
      name,
      source,
      kind: titleOfKind(slot?.tool.inputs[name] ?? '', adds),
      choices: slot ? here.board.choices(slot, name) : [],
    })),
)

let dialog = $state<HTMLDialogElement>()
/** What had been said before it opened isn't about anything here. */
const before = untrack(() => arranger.said)
let added: string | undefined

function leave() {
  dialog?.close()
}

function move(event: SubmitEvent) {
  event.preventDefault()
  if (!id) {
    if (!chosenTool) return
    added = arranger.add(here, chosenTool, phone ? { edge: 'right' } : (spot ?? { edge: 'right' }))
  } else if (chosenWhere === 'swap') {
    if (!chosenPanel) return
    arranger.swap(here, id, chosenPanel)
  } else if (spot) arranger.move(here, id, spot)
  leave()
}

function follow(input: string, source: Source) {
  if (id) arranger.connect(here, id, input, source)
}

function change() {
  if (!id || !chosenTool) return
  arranger.change(here, id, chosenTool)
  leave()
}
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="place-title"
  closedby="any"
  onclose={() => onClose(added ?? id)}
>
  <h2 id="place-title" class="panel-title">
    {slot ? `Place ${quoted(titleOf(slot))}` : 'Add a panel'}
  </h2>

  {#if !slot && onMake}
    <p class="make">
      <button
        type="button"
        onclick={() => {
          const at = phone ? undefined : spot
          leave()
          onMake(at)
        }}
      >
        Make a panel
      </button>
      <span class="quiet small">
        A new one, from your data, at the place below. Or choose a tool that there is.
      </span>
    </p>
  {/if}

  {#if !slot || !phone}
    <form novalidate onsubmit={move}>
      {#if !slot}
        <label>
          Tool
          <select bind:value={tool}>
            <option value="" disabled>Choose a tool</option>
            {#each offered as { tool, name } (tool.name)}
              <option value={tool.name}>{name}</option>
            {/each}
          </select>
        </label>
      {/if}
      {#if !phone}
        <label>
          Where
          <select bind:value={() => chosenWhere, (value) => (where = value)}>
            {#each places as [value, words] (value)}
              {#if slot || value !== 'swap'}<option {value}>{words}</option>{/if}
            {/each}
          </select>
        </label>
        <label>
          Panel
          <select bind:value={() => chosenPanel, (value) => (panel = value)} disabled={isAtEdge}>
            {#each others as { id, name } (id)}
              <option value={id}>{name}</option>
            {/each}
          </select>
        </label>
      {/if}
      <button disabled={slot ? !spot && !(chosenWhere === 'swap' && chosenPanel) : !chosenTool}>
        {slot ? 'Move' : 'Add'}
      </button>
    </form>
  {/if}

  {#if id}
    {#if !phone}
      <fieldset class="row">
        <legend>Size</legend>
        <button type="button" onclick={() => onGrow(id, 'width', 5)}>Wider</button>
        <button type="button" onclick={() => onGrow(id, 'width', -5)}>Narrower</button>
        <button type="button" onclick={() => onGrow(id, 'height', 5)}>Taller</button>
        <button type="button" onclick={() => onGrow(id, 'height', -5)}>Shorter</button>
      </fieldset>
      <!-- The one outside of an open dialog isn't read out. -->
      <p class="quiet" role="status">{arranger.said === before ? '' : arranger.said}</p>
    {/if}

    {#each inputs as { name, source, kind, choices } (name)}
      <fieldset>
        <legend>
          {inputs.length === 1 ? 'Shows' : `Shows as ${quoted(name)}`} the {kind.toLowerCase()} of
        </legend>
        {#each choices as choice (JSON.stringify(choice.source))}
          <label class={['radio', choice.isCircle && 'quiet']}>
            <input
              type="radio"
              name="place-{name}"
              checked={isSameSource(choice.source, source)}
              disabled={choice.isCircle}
              onchange={() => follow(name, choice.source)}
            >
            <span>
              {choice.from}
              {#if choice.isCircle}
                <small>Not possible: it follows this panel, so they would go round in a circle.</small>
              {/if}
            </span>
          </label>
        {/each}
        <label class="radio">
          <input
            type="radio"
            name="place-{name}"
            checked={'pin' in source}
            onchange={() => follow(name, { pin: here.board.resolve(source) })}
          >
          <span>{here.board.resolve(source) ? 'Always the one it shows now' : 'Nothing'}</span>
        </label>
      </fieldset>
    {/each}

    <fieldset class="row">
      <legend>Show something else here</legend>
      <select aria-label="Tool for this place" bind:value={tool}>
        <option value="" disabled>Choose a tool</option>
        {#each offered as { tool, name } (tool.name)}
          <option value={tool.name}>{name}</option>
        {/each}
      </select>
      <button type="button" disabled={!chosenTool} onclick={change}>Change</button>
    </fieldset>
  {/if}

  <div class="end">
    {#if id}
      <button
        type="button"
        onclick={() => {
          const gone = id
          leave()
          onRemove(gone)
        }}
      >
        Remove {nameOf(here.board, id)}
      </button>
    {/if}
    <button type="button" onclick={leave}>Close</button>
  </div>
</dialog>

<style>
  dialog {
    width: min(480px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
  }

  .make {
    display: grid;
    gap: 6px;
    margin: 14px 0 0;
  }

  .make button {
    justify-self: start;
  }

  form {
    display: grid;
    gap: 10px;
    margin-top: 14px;
  }

  label {
    display: grid;
    gap: 4px;
  }

  select {
    min-height: 44px;
    min-width: 0;
  }

  fieldset {
    margin: 14px 0 0;
    padding: 0;
    border: 0;
  }

  .row,
  .end {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .row select {
    flex: 1 1 200px;
  }

  legend {
    padding: 0;
    font-weight: 600;
  }

  .radio {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 44px;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    accent-color: var(--flab-accent-fill);
  }

  small {
    display: block;
    font-size: 0.9em;
  }

  .end {
    justify-content: flex-end;
    margin-top: 18px;
  }
</style>
