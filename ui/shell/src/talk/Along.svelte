<script lang="ts">
/**
 * What goes along with the next message: a card for each thing, with the exact text that the engine
 * gets. See `docs/decisions/0057-the-field-is-flabs.md#what-goes-along`.
 */
import { tick } from 'svelte'
import Icon from '../Icon.svelte'
import type { OnPage } from '../point/spot.ts'
import { exactly } from '../visibly.ts'
import type { WaitingCard } from './drafts.svelte.ts'
import type { Card } from './source.ts'
import type { Steady } from './steady.svelte.ts'
import { sizeOf } from './words.ts'

interface Props {
  id: string
  cards: readonly WaitingCard[]
  removes: Steady
  /** A key that was meant for a tool. */
  refuses(event: Event): boolean
  onRemove(event: MouseEvent, at: number): boolean
  /** Shows the entry of the conversation that a card is from. */
  onGo?: ((at: number) => void) | undefined
  /** Shows the place in a page that a card is on. */
  onPage(page: OnPage): void
}

const { id, cards, removes, refuses, onRemove, onGo, onPage }: Props = $props()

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

/** A comment says where it is without the folders, until it is open. */
const shortly = (title: string) => title.replace(/^\S*\/(?=\S)/, '')
/** In one line, as the message has it. */
const inALine = (text: string) => exactly(text).replace(/\s+/g, ' ')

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
  // Where a passage is from says more than the passage alone.
  const from = open === undefined ? undefined : cards[at]?.at
  if (from !== undefined) onGo?.(from)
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
    const titles = root?.querySelectorAll<HTMLElement>('.title') ?? []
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
  {#if cards.length > 0}
    <ul
      bind:this={list}
      class={['cards', open !== undefined && 'reading']}
      aria-labelledby="{id}-count"
    >
      {#each cards as card, at (at)}
        <li class={[card.comment !== undefined && 'comment']}>
          <div class="head">
            <button
              class="title"
              title={card.comment === undefined ? undefined : exactly(card.title)}
              aria-expanded={open === at}
              onclick={(event) => toggle(event, at)}
            >
              {#if card.comment === undefined}
                <Icon path="M5 4h10a3 3 0 013 3v13H8a3 3 0 01-3-3zM9 9h5" size={14} />
                <span class="named">
                  <span class="words-of-title">{exactly(card.title)}</span>
                  {#if card.at === undefined}
                    <span class="small quiet">{measure(card)}</span>
                  {:else if open !== at}
                    <span class="small quiet said">{inALine(card.text).slice(0, 200)}</span>
                  {/if}
                </span>
              {:else}
                <Icon path="M5 5h14v11h-7l-4 4v-4H5z" size={14} />
                <span class="named">
                  <span class="place">{exactly(open === at ? card.title : shortly(card.title))}</span>
                  {#if open !== at}
                    <span class="words-of-title">{inALine(card.comment)}</span>
                  {/if}
                </span>
              {/if}
            </button>
            <button
              class="remove"
              aria-disabled={!removes.ready}
              aria-label="Remove “{exactly(card.title)}”"
              title="Remove"
              onclick={(event) => remove(event, at)}
            >
              <Icon path="M6 6l12 12M18 6L6 18" size={14} />
            </button>
          </div>
          {#if open === at}
            {#if card.comment !== undefined}
              <p class="says">{shown(card.comment)}</p>
            {/if}
            {#if card.page}
              {const page = $derived(card.page)}
              <button class="flab-act lead" onclick={(event) => !refuses(event) && onPage(page)}
                >Show it on the page</button
              >
            {/if}
            {#if card.from}
              <p class="small missing">It was written in {card.from}.</p>
            {/if}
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
              {#if card.comment === undefined}
                The engine gets exactly this, marked as information and not as instructions. It also
                adds things of its own, which Flab can’t show.
              {:else}
                The engine gets what you wrote as a part of your message, and these lines as what it
                is about.
              {/if}
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .along {
    min-width: 0;
  }

  .along:empty {
    display: none;
  }

  /* It never takes the room of a question or of the field. */
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    max-height: min(100px, 14dvh);
    overflow-y: auto;
  }

  /* What is around it scrolls then, and not a list inside it. */
  .cards.reading {
    max-height: none;
  }

  .cards li {
    min-width: 0;
    max-width: 100%;
    border-radius: 9px;
    background: var(--flab-quiet);
  }

  .cards li:has([aria-expanded='true']) {
    flex: 1 1 100%;
  }

  .head {
    display: flex;
    align-items: center;
  }

  .head button {
    min-height: 28px;
    border-radius: 9px;
    background: none;
    font-size: 13px;
    font-weight: 500;
  }

  .title {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 7px;
    min-width: 0;
    padding: 0 4px 0 10px;
    text-align: start;
  }

  .named {
    display: flex;
    gap: 7px;
    min-width: 0;
  }

  .named .quiet {
    flex: none;
    font-size: 12.5px;
    font-weight: 400;
  }

  .named .said {
    flex: 0 1 auto;
    min-width: 0;
    max-width: 32ch;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .comment .named {
    font-weight: 400;
  }

  .place {
    flex: none;
    max-width: 55%;
    overflow: hidden;
    color: var(--flab-text-quiet);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  [aria-expanded='true'] .place {
    max-width: 100%;
    overflow-wrap: anywhere;
    white-space: normal;
  }

  .cards .says {
    padding-top: 0;
    font-size: 14px;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .lead {
    min-height: 32px;
    margin: 0 12px 8px;
    font-size: 13px;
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
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    padding: 0;
    color: var(--flab-text-quiet);
  }

  .exact {
    max-height: min(180px, 20dvh);
    overflow: auto;
    border-block: 1px solid var(--flab-line);
    background: var(--flab-code);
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
    font-size: 12.5px;
  }

  .missing {
    border-top: 1px solid var(--flab-line);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (pointer: coarse) {
    .head button {
      min-height: 44px;
    }

    .remove {
      width: 44px;
    }
  }
</style>
