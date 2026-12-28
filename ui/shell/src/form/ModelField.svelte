<script lang="ts">
/**
 * Which model an engine uses: chosen from what the engine offers, found by typing, or written if it
 * isn't in the list. The first choice leaves it to the engine.
 */
import { tick } from 'svelte'
import FormField from './FormField.svelte'
import ModelList from './ModelList.svelte'
import ModelsAsked from './ModelsAsked.svelte'
import { type KnownModels, nameOfModel, unchosenWords } from './models.svelte.ts'

interface Props {
  id: string
  label?: string
  /** The engine, as people know it. */
  engine: string
  known: KnownModels
  /** Empty for the usual one, or else the engine's own. */
  value: string
  /** The one that counts if nobody chooses here, where that isn't the engine's own. */
  usual?: string | null | undefined
  /** One has to be chosen, because the file that gets it can't leave it out. */
  required?: boolean
  help?: string | undefined
  error?: string | undefined
  /** Has the engine say its models anew. */
  onAsk?: (() => void) | undefined
  onChange(value: string): void
}

const {
  id,
  label = 'Model',
  engine,
  known,
  value,
  usual,
  required = false,
  help,
  error,
  onAsk,
  onChange,
}: Props = $props()

const shown = $derived(
  value ? nameOfModel(known, value) : required ? '' : unchosenWords(engine, known, usual),
)

let field: HTMLInputElement
let list = $state<ModelList>()
let active = $state<string>()
let open = $state(false)
/** What was typed since the list was opened. */
let typed = $state<string>()

/** Where the list has room, below the field or above it. It is above all else, so nothing cuts it. */
function place() {
  const element = list?.element()
  if (!element || !open) return
  const { top, bottom, left, width } = field.getBoundingClientRect()
  const below = innerHeight - bottom - 12
  const above = top - 12
  // Below, unless there is more room above and the list needs it.
  const isBelow = below >= Math.min(260, element.scrollHeight, above)
  // Wide enough for its names, also below a short field, and never over the edge.
  const wide = Math.min(Math.max(width, 320), innerWidth - 16)
  element.style.left = `${Math.max(8, Math.min(left, innerWidth - wide - 8))}px`
  element.style.width = `${wide}px`
  element.style.maxHeight = `${Math.min(360, isBelow ? below : above)}px`
  element.style.top = isBelow ? `${bottom + 4}px` : 'auto'
  element.style.bottom = isBelow ? 'auto' : `${innerHeight - top + 4}px`
}

async function show() {
  if (open) return
  open = true
  typed = undefined
  await tick()
  list?.element()?.showPopover()
  place()
  field.select()
  void list?.goToChosen()
}

async function search(text: string) {
  if (!open) await show()
  typed = text
  await tick()
  // To the best match, which is the one that Enter chooses.
  void list?.goTo(0)
}

function hide() {
  if (!open) return
  open = false
  typed = undefined
}

function choose(chosen: string) {
  hide()
  if (chosen !== value) onChange(chosen)
}

function onkeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    if (!open) return void show()
    list?.step(event.key === 'ArrowDown' ? 1 : -1)
  } else if (event.key === 'Enter' && open) {
    event.preventDefault()
    list?.chooseActive()
  } else if (event.key === 'Escape' && open) {
    event.preventDefault()
    event.stopPropagation()
    hide()
  }
}
</script>

<svelte:window onresize={place} onscrollcapture={(event) => event.target !== list?.element() && place()} />

<FormField {id} {label} {help} {error}>
  {#snippet children(describes)}
    <input
      bind:this={field}
      {id}
      role="combobox"
      aria-expanded={open}
      aria-controls="{id}-list"
      aria-activedescendant={open ? active : undefined}
      aria-autocomplete="list"
      aria-describedby={describes}
      aria-invalid={error ? true : undefined}
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
      placeholder={open ? 'Type to find one' : ''}
      value={open ? (typed ?? shown) : shown}
      onclick={() => void show()}
      oninput={(event) => {
        // What is typed here is a search, and no change of the form around it.
        event.stopPropagation()
        void search(event.currentTarget.value)
      }}
      {onkeydown}
      onblur={hide}
    >
    {#if open}
      <ModelList
        bind:this={list}
        bind:active
        {id}
        {label}
        {engine}
        {known}
        {value}
        first={required ? undefined : { value: '', name: unchosenWords(engine, known, usual) }}
        sought={typed?.trim() ?? ''}
        floating
        onChoose={choose}
      />
    {/if}
    {#if onAsk}<ModelsAsked {engine} {known} {onAsk} />{/if}
  {/snippet}
</FormField>

<style>
  input {
    text-overflow: ellipsis;
  }
</style>
