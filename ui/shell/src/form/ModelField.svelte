<script lang="ts">
/**
 * Which model an engine uses: chosen from what the engine offers, found by typing, or written if it
 * isn't in the list. The first choice leaves it to the engine.
 */
import { tick } from 'svelte'
import { visibly } from '../visibly.ts'
import FormField from './FormField.svelte'
import { inGroups, type KnownModels, matching } from './models.svelte.ts'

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

const all = $derived(known.list?.models ?? [])
const own = $derived(all.find((one) => one.value === known.list?.own))
const chosen = $derived(all.find((one) => one.value === value))
const nameOf = (value: string) => all.find((one) => one.value === value)?.name ?? value
const ownName = $derived(
  usual ? `Usual: ${nameOf(usual)}` : `${engine}’s own${own ? ` (${own.name})` : ''}`,
)
const shown = $derived(chosen?.name ?? (value || (required ? '' : ownName)))

let field: HTMLInputElement
let list = $state<HTMLElement>()
let open = $state(false)
/** What was typed since the list was opened. */
let typed = $state<string>()
let at = $state(0)

type Choice = { value: string; name: string; about?: string | undefined }

const sought = $derived(typed?.trim() ?? '')
/** More than these nobody looks through, and typing finds the others. */
const MOST = 200
const fitting = $derived(matching(all, sought))
const offers = $derived.by((): { group: string | null; its: Choice[] }[] => {
  const found = inGroups(fitting.slice(0, MOST)).map(([group, models]) => ({
    group,
    its: models.map((model) => ({
      value: model.value,
      name: model.name,
      about: model.description ?? (model.name === model.value ? undefined : model.value),
    })),
  }))
  const first: Choice[] = required || sought ? [] : [{ value: '', name: ownName }]
  const isThere = all.some((one) => one.value === sought)
  const written: Choice[] = sought && !isThere ? [{ value: sought, name: `Use “${sought}”` }] : []
  return [
    { group: null, its: first },
    ...found,
    { group: null, its: written },
  ].filter(({ its }) => its.length > 0)
})
const flat = $derived(offers.flatMap(({ its }) => its))
const active = $derived(open && flat[at] ? `${id}-${at}` : undefined)
const count = $derived(flat.length)

/** Where the list has room, below the field or above it. It is above all else, so nothing cuts it. */
function place() {
  if (!list || !open) return
  const { top, bottom, left, width } = field.getBoundingClientRect()
  const below = innerHeight - bottom - 12
  const above = top - 12
  // Below, unless there is more room above and the list needs it.
  const isBelow = below >= Math.min(260, list.scrollHeight, above)
  // Wide enough for its names, also below a short field, and never over the edge.
  const wide = Math.min(Math.max(width, 320), innerWidth - 16)
  list.style.left = `${Math.max(8, Math.min(left, innerWidth - wide - 8))}px`
  list.style.width = `${wide}px`
  list.style.maxHeight = `${Math.min(360, isBelow ? below : above)}px`
  list.style.top = isBelow ? `${bottom + 4}px` : 'auto'
  list.style.bottom = isBelow ? 'auto' : `${innerHeight - top + 4}px`
}

async function show() {
  if (open) return
  open = true
  typed = undefined
  await tick()
  list?.showPopover()
  place()
  field.select()
  const now = flat.findIndex((one) => one.value === value)
  void goTo(Math.max(0, now))
}

async function search(text: string) {
  if (!open) await show()
  typed = text
  // To the best match, which is the one that Enter chooses.
  void goTo(0)
}

function hide() {
  if (!open) return
  open = false
  typed = undefined
}

async function goTo(index: number) {
  at = index
  await tick()
  // All the way up, so that what heads the first one is seen with it.
  if (index === 0 && list) list.scrollTop = 0
  list?.querySelector(`#${CSS.escape(`${id}-${index}`)}`)?.scrollIntoView({ block: 'nearest' })
}

function choose(choice: Choice | undefined) {
  if (!choice) return
  hide()
  if (choice.value !== value) onChange(choice.value)
}

function onkeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    if (!open) return void show()
    const step = event.key === 'ArrowDown' ? 1 : -1
    if (count) void goTo((at + step + count) % count)
  } else if (event.key === 'Enter' && open) {
    event.preventDefault()
    choose(flat[at])
  } else if (event.key === 'Escape' && open) {
    event.preventDefault()
    event.stopPropagation()
    hide()
  }
}

const when = (time: string) =>
  new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(Date.parse(time))
</script>

<svelte:window onresize={place} onscrollcapture={(event) => event.target !== list && place()} />

<FormField {id} {label} {help} {error}>
  {#snippet children(describes)}
    <input
      bind:this={field}
      {id}
      role="combobox"
      aria-expanded={open}
      aria-controls="{id}-list"
      aria-activedescendant={active}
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
      <!-- svelte-ignore a11y_no_static_element_interactions (the field has the keyboard) -->
      <div
        bind:this={list}
        class="list"
        popover="manual"
        id="{id}-list"
        role="listbox"
        tabindex="-1"
        aria-label={label}
        onpointerdown={(event) => event.preventDefault()}
      >
        {#if all.length === 0}
          <p class="state small quiet">
            {known.asking
              ? `Asking ${visibly(engine)}…`
              : known.list?.choice === false
                ? `${visibly(engine)} offers no choice of models. Type the name of one.`
                : `${visibly(engine)} hasn’t said its models yet. Type the name of one.`}
          </p>
        {/if}
        {#each offers as { group, its }, index (`${index} ${group}`)}
          {const before = $derived(offers.slice(0, index).reduce((sum, one) => sum + one.its.length, 0))}
          <!-- biome-ignore lint/a11y/useSemanticElements: a fieldset can't be in a listbox -->
          <div role="group" aria-labelledby={group === null ? undefined : `${id}-group-${index}`}>
            {#if group !== null}<p id="{id}-group-{index}" class="group-name small quiet">{visibly(group)}</p>{/if}
            {#each its as choice, place (choice.value)}
              {const number = $derived(before + place)}
              <div
                id="{id}-{number}"
                role="option"
                tabindex="-1"
                aria-selected={choice.value === value}
                class={['option', number === at && 'at']}
                onpointermove={() => (at = number)}
                onclick={() => choose(choice)}
                onkeydown={undefined}
              >
                <span class="name">{visibly(choice.name)}{#if choice.value === value}<span aria-hidden="true">✓</span>{/if}</span>
                {#if choice.about}<span class="small quiet">{visibly(choice.about)}</span>{/if}
              </div>
            {/each}
          </div>
        {/each}
        {#if fitting.length > MOST}
          <p class="state small quiet">{fitting.length - MOST} more. Type to find them.</p>
        {:else if known.list?.more}
          <p class="state small quiet">{visibly(engine)} has more than Flab keeps. Type the name of one.</p>
        {/if}
      </div>
    {/if}
    {#if onAsk}
      <div class="from small quiet" role="status">
        {#if known.problem}
          <p>{visibly(known.problem)}</p>
        {:else if known.list?.at}
          <p>{known.list.models.length} {known.list.models.length === 1 ? 'model' : 'models'}, as of {when(known.list.at)}</p>
        {/if}
        <button type="button" aria-disabled={known.asking} onclick={() => known.asking || onAsk()}>
          {known.asking ? 'Asking…' : known.list?.at ? 'Ask again' : `Ask ${visibly(engine)} for its models`}
        </button>
      </div>
    {/if}
  {/snippet}
</FormField>

<style>
  input {
    text-overflow: ellipsis;
  }

  .list {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 6px;
    overflow: auto;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    box-shadow: 0 8px 28px rgb(0 0 0 / 0.25);
    color: var(--flab-text);
  }

  .state,
  .group-name {
    padding: 8px 10px 4px;
  }

  .option {
    display: grid;
    align-content: center;
    min-height: 44px;
    padding: 6px 10px;
    border-radius: calc(var(--flab-shape-item) - 2px);
    cursor: pointer;
    overflow-wrap: anywhere;
  }

  .name {
    display: flex;
    justify-content: space-between;
    gap: 10px;
  }

  .option.at {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .option.at .quiet {
    color: inherit;
  }

  .from {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }
</style>
