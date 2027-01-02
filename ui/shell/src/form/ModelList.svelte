<script lang="ts">
/**
 * The models of one engine, to choose from: in groups, narrowed by what was typed, with what was
 * typed as a model if it isn't there. Whoever shows it has the keyboard, in a field of their own, and
 * passes on the keys.
 */
import { tick } from 'svelte'
import { visibly } from '../visibly.ts'
import { inGroups, type KnownModels, matching } from './models.svelte.ts'

/** `stands` is the model that a choice with words of its own leads to. */
type Choice = { value: string; name: string; about?: string | undefined; stands?: string | undefined }

interface Props {
  /** Of what it belongs to. The list has `{id}-list`. */
  id: string
  label: string
  /** The engine, as people know it. */
  engine: string
  known: KnownModels
  /** The one that is chosen. */
  value: string
  /**
   * The first choice, which has words of its own: the usual model or the engine’s own. It isn't
   * offered while somebody searches.
   */
  first?: Choice | undefined
  /** What was typed since it was opened. */
  sought: string
  /** It is above all else, where whoever shows it places it. */
  floating?: boolean
  /** One line for each, with what there is to say about it at its right. */
  isBrief?: boolean
  /** What stands beside a model, such as that it is in use. Without it, the chosen one is ticked. */
  marks?: Record<string, string> | undefined
  /** The id of the option that Enter would choose. */
  active?: string | undefined
  onChoose(value: string): void
}

let {
  id,
  label,
  engine,
  known,
  value,
  first,
  sought,
  floating = false,
  isBrief = false,
  marks,
  active = $bindable(),
  onChoose,
}: Props = $props()

/** More than these nobody looks through, and typing finds the others. */
const MOST = 200
const all = $derived(known.list?.models ?? [])
const fitting = $derived(matching(all, sought))
/** The first choice stands for a model of its own, which isn't offered a second time. */
const rest = $derived(sought ? fitting : fitting.filter((one) => one.value !== first?.value && (one.value !== first?.stands || one.value === value)))
const offers = $derived.by((): { group: string | null; its: Choice[] }[] => {
  const found = inGroups(rest.slice(0, MOST)).map(([group, models]) => ({
    group,
    its: models.map((model) => ({
      value: model.value,
      name: model.name,
      about: model.description ?? (model.name === model.value ? undefined : model.value),
    })),
  }))
  const top: Choice[] = !first || sought ? [] : [first]
  const isThere = all.some((one) => one.value === sought)
  const written: Choice[] = sought && !isThere ? [{ value: sought, name: `Use “${sought}”` }] : []
  return [{ group: null, its: top }, ...found, { group: null, its: written }].filter(
    ({ its }) => its.length > 0,
  )
})
const flat = $derived(offers.flatMap(({ its }) => its))

let list = $state<HTMLElement>()
let at = $state(0)
$effect(() => {
  active = flat[at] ? `${id}-${at}` : undefined
})

export const element = () => list

/** Makes this the one that Enter chooses, and brings it into sight. */
export async function goTo(index: number) {
  at = index
  await tick()
  // All the way up, so that what heads the first one is seen with it.
  if (index === 0 && list) list.scrollTop = 0
  list?.querySelector(`#${CSS.escape(`${id}-${index}`)}`)?.scrollIntoView({ block: 'nearest' })
}

/** To the one that is chosen, when the list opens. */
export const goToChosen = () => goTo(Math.max(0, flat.findIndex((one) => one.value === value)))

/** One down, or with -1 one up, and round at the end. */
export function step(by: 1 | -1) {
  if (flat.length) void goTo((at + by + flat.length) % flat.length)
}

export function chooseActive() {
  const choice = flat[at]
  if (choice) onChoose(choice.value)
}
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the field has the keyboard) -->
<div
  bind:this={list}
  class={['list', floating && 'floating', isBrief && 'brief']}
  popover={floating ? 'manual' : undefined}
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
        {const mark = $derived(marks?.[choice.value])}
        <div
          id="{id}-{number}"
          role="option"
          tabindex="-1"
          aria-selected={choice.value === value}
          class={['option', number === at && 'at']}
          onpointermove={() => (at = number)}
          onclick={() => onChoose(choice.value)}
          onkeydown={undefined}
        >
          <span class="name">{visibly(choice.name)}{#if mark}<span class="mark small">{mark}</span>{:else if !marks && choice.value === value}<span aria-hidden="true">✓</span>{/if}</span>
          {#if choice.about}<span class="about small quiet" title={isBrief ? visibly(choice.about) : undefined}>{visibly(choice.about)}</span>{/if}
        </div>
      {/each}
    </div>
  {/each}
  {#if rest.length > MOST}
    <p class="state small quiet">{rest.length - MOST} more. Type to find them.</p>
  {:else if known.list?.more}
    <p class="state small quiet">{visibly(engine)} has more than Flab keeps. Type the name of one.</p>
  {/if}
</div>

<style>
  .list {
    overflow: auto;
  }

  .floating {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 6px;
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
    align-items: baseline;
    gap: 10px;
  }

  .mark {
    flex: none;
  }

  .brief .option {
    grid-template-columns: auto minmax(0, 1fr);
    align-items: baseline;
    gap: 10px;
    min-height: 34px;
    padding-block: 0;
  }

  .brief .about {
    overflow: hidden;
    text-align: end;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Alone, it has the whole line, with its mark at the end. */
  .brief .name:last-child {
    grid-column: 1 / -1;
  }

  @media (pointer: coarse), (width < 760px) {
    .brief .option {
      min-height: 44px;
    }
  }

  .option.at {
    background: var(--flab-selected-fill);
    color: var(--flab-selected-text);
  }

  .option.at .quiet {
    color: inherit;
  }
</style>
