<script lang="ts">
/**
 * What goes along with the next message: a card for each thing, with the exact text that the engine
 * gets. See `docs/decisions/0057-the-field-is-flabs.md#what-goes-along`.
 */
import { tick } from 'svelte'
import { exactly } from '../visibly.ts'
import { mostCards } from './drafts.svelte.ts'
import type { Card } from './source.ts'
import type { Steady } from './steady.svelte.ts'
import { sizeOf } from './words.ts'

interface Props {
  id: string
  cards: readonly Card[]
  /** How many things are selected. */
  selected: number
  /** The titles of the cards that a press would make, once Flab has said them. */
  naming: { titles: readonly string[]; without: readonly string[]; failed: boolean } | undefined
  adding: boolean
  adds: Steady
  removes: Steady
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
  onAdd(event: MouseEvent): void
  onRemove(event: MouseEvent, at: number): boolean
}

const {
  id,
  cards,
  selected,
  naming,
  adding,
  adds,
  removes,
  refuses,
  onAdd,
  onRemove,
}: Props = $props()

const isTooMany = $derived(selected > mostCards)
/** What the button names. Nothing, as long as Flab hasn’t said. */
const titles = $derived(isTooMany ? [] : (naming?.titles ?? []))
const without = $derived(isTooMany ? [] : (naming?.without ?? []))
const isListed = $derived(isTooMany || titles.length > 1 || without.length > 0)
/** Once it was there, the row stays: a tool that selects and lets go would move all around it. */
let offered = $state(false)
$effect(() => {
  if (selected > 0) offered = true
})

let root = $state<HTMLElement>()
let list = $state<HTMLElement>()
/** The title of the card that is open. There is only one card for each thing. */
let open = $state<number>()
$effect(() => {
  if (open !== undefined && open >= cards.length) open = undefined
})

/** A long stretch of nothing is counted, so that nothing can hide below or beside it. */
const shown = (text: string) =>
  exactly(text)
    .replace(/(?:^[ \t]*\n){5,}/gm, (run) => `⟨${run.split('\n').length - 1} empty lines⟩\n`)
    .replace(/[ \t]{40,}/g, (run) => `⟨${run.length} spaces⟩`)

const bytesOf = (text: string) => new Blob([text]).size
/** Of all of it, also what only the engine gets when it asks. */
function measure({ text, whole }: Card) {
  const all = whole ?? text
  const lines = all.replace(/\n$/, '').split('\n').length
  return `${sizeOf(bytesOf(all))}, ${lines === 1 ? '1 line' : `${lines} lines`}`
}

async function toggle(event: MouseEvent, at: number) {
  if (refuses(event)) return
  open = open === at ? undefined : at
  if (open === undefined) return
  await tick()
  // Its start is at the top of what scrolls, so that as much of its text is in sight as there is room.
  const card = list?.children[at]
  const scrolls = root?.parentElement
  if (card && scrolls)
    scrolls.scrollTop += card.getBoundingClientRect().top - scrolls.getBoundingClientRect().top
}

function remove(event: MouseEvent, at: number) {
  if (!onRemove(event, at)) return
  if (open !== undefined) open = open === at ? undefined : open - (open > at ? 1 : 0)
  // What was pressed is gone, and the keyboard with it. It goes to what doesn't remove anything.
  requestAnimationFrame(() => {
    const titles = root?.querySelectorAll<HTMLElement>('.title, .add') ?? []
    if (root?.contains(document.activeElement) || document.activeElement === document.body)
      titles[Math.min(at, titles.length - 1)]?.focus({ preventScroll: true })
  })
}

/** A card that was just added is in sight. */
let before = 0
$effect(() => {
  const now = cards.length
  if (now > before && list) list.scrollTop = list.scrollHeight
  before = now
})
</script>

<section class="along" aria-label="What goes along" bind:this={root}>
  <!-- One row of one height, whatever is selected, so that nothing around it moves. -->
  <div class={['bar', (offered || selected > 0 || cards.length > 0) && 'offers']}>
    {#if offered || selected > 0}
      <button
        class="add"
        aria-disabled={!adds.ready ||
          adding ||
          selected === 0 ||
          isTooMany ||
          (titles.length === 0 && !naming?.failed)}
        aria-describedby={isListed ? `${id}-names` : undefined}
        title={titles.length === 1 ? exactly(titles[0] as string) : undefined}
        onclick={(event) => onAdd(event)}
      >
        {#if isTooMany}
          At most {mostCards} at once
        {:else if titles.length === 1}
          <span>Add</span>
          <span class="what">{exactly(titles[0] as string)}</span>
        {:else if titles.length > 1}
          Add {titles.length} things
        {:else}
          Add what is selected
        {/if}
      </button>
    {/if}
    {#if selected > 0 && isListed}
      <!-- It scrolls sideways, so the keyboard has to get there. -->
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <ul id="{id}-names" class="names small" tabindex="0" aria-label="What would be added">
        {#if isTooMany}
          <li>{selected} things are selected</li>
        {:else if titles.length > 1}
          {#each titles as title, at (at)}
            <li>{exactly(title)}</li>
          {/each}
        {/if}
        {#each without as reason, at (at)}
          <li class="quiet">Not added: {exactly(reason)}</li>
        {/each}
      </ul>
    {/if}
  </div>
  {#if cards.length > 0}
    <ul
      bind:this={list}
      class={['cards', open !== undefined && 'reading']}
      aria-labelledby="{id}-count"
    >
      {#each cards as card, at (at)}
        <li>
          <div class="head">
            <button class="title" aria-expanded={open === at} onclick={(event) => toggle(event, at)}>
              <span aria-hidden="true">{open === at ? '▾' : '▸'}</span>
              <span class="named">
                <span class="words-of-title">{exactly(card.title)}</span>
                <span class="small quiet">{measure(card)}</span>
              </span>
            </button>
            <button
              class="remove"
              aria-disabled={!removes.ready}
              aria-label="Remove “{exactly(card.title)}”"
              onclick={(event) => remove(event, at)}
            >
              Remove
            </button>
          </div>
          {#if open === at}
            <!-- Flab's own words, outside of what a stranger may have written. -->
            {#if card.whole}
              <p class="small missing">
                Shown here are only the beginning and the end. About
                {sizeOf(bytesOf(card.whole) - bytesOf(card.text))} of the middle isn’t shown, and the
                engine can ask for it.
              </p>
            {/if}
            {#if card.lost}
              <p class="small missing">
                {sizeOf(card.lost)} more are too much for a card. Neither you nor the engine get them
                from it.
              </p>
            {/if}
            <!-- It scrolls, so the keyboard has to get there. -->
            <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
            <section class="exact" tabindex="0" aria-label="Exact text of “{exactly(card.title)}”">
              <pre>{shown(card.text)}</pre>
            </section>
            <p class="small quiet">
              The engine gets exactly this, marked as information and not as instructions. It also
              adds things of its own, which Flab can’t show.
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .along {
    display: grid;
    /* A long title is cut, and doesn't make all of it wider than its place. */
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    min-width: 0;
  }

  .along:empty {
    display: none;
  }

  .bar {
    display: flex;
    align-items: center;
    gap: 4px 12px;
  }

  .bar:empty {
    display: none;
  }

  .bar.offers {
    height: 44px;
  }

  .add {
    display: flex;
    flex: 0 1 auto;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    max-width: 75%;
    white-space: nowrap;
  }

  .what {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .names {
    display: flex;
    flex: 1 1 0;
    gap: 16px;
    min-width: 0;
    overflow-x: auto;
    white-space: nowrap;
    scrollbar-width: thin;
  }


  /* It never takes the room of a question or of the field. */
  .cards {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
    max-height: min(100px, 14dvh);
    overflow-y: auto;
  }

  /* What is around it scrolls then, and not a list inside it. */
  .cards.reading {
    max-height: none;
  }

  .cards li {
    min-width: 0;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  .head {
    display: flex;
    align-items: center;
  }

  .title {
    border-radius: var(--flab-shape-item);
    display: flex;
    align-items: center;
    flex: 1;
    gap: 8px;
    min-width: 0;
    background: none;
    text-align: start;
  }

  .named {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
  }

  .words-of-title {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .title[aria-expanded='true'] .words-of-title {
    overflow-wrap: anywhere;
    white-space: normal;
  }

  .remove {
    flex: none;
    padding: 0 12px;
    background: none;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .exact {
    max-height: min(180px, 20dvh);
    overflow: auto;
    border-block: 1px solid var(--flab-line);
  }

  pre {
    margin: 0;
    padding: 8px 12px;
    font: var(--flab-type-size-code) var(--flab-type-code);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .cards p {
    padding: 4px 12px 6px;
  }

  .missing {
    border-top: 1px solid var(--flab-line);
  }


  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
