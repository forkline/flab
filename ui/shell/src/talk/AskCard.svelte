<script lang="ts">
import type { Agent, OpenRequest } from '@forkline/flab-tool'
import { diff } from '@forkline/flab-tool/diff'
import { untrack } from 'svelte'
import { on } from 'svelte/events'
import { agentIn, askedOf, type Part } from './asks.ts'
import type { Answer } from './source.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  id: string
  request: OpenRequest
  agents: readonly Agent[] | undefined
  /** The name of the engine that the person talks to. */
  engine: string
  /** Where the conversation works, if that is the person's own folder. */
  folder: string | undefined
  steady: Steady
  /** The answer is on its way, or it is there and the question will go away. */
  sent: boolean
  problem: string | undefined
  onAnswer(answer: Answer): void
}

const {
  id,
  request,
  agents,
  engine,
  folder,
  steady,
  sent,
  problem,
  onAnswer,
}: Props = $props()

const asked = $derived(
  askedOf(request.request, request.covers, folder, request.allows, request.shows),
)
/** Nobody allows what they can't see. */
const may = (answer: 'once' | 'conversation') =>
  !asked.hidden && request.answers?.includes(answer) === true
/** The answer that counts for the rest of the conversation. It leads, if there is one. */
const lasts = $derived(may('conversation') ? asked.always : undefined)
/** A short rule has room beside the answers. */
const isShort = $derived((lasts?.means.length ?? 0) <= 90)
const meaning = $derived(lasts && `${lasts.means}, for all agents of this conversation.`)
/** Exactly the command that stands there is all that it allows, so nothing is left to be read first. */
const hasRule = $derived(lasts !== undefined && !lasts.isPlain)
/** The question says already what it is. */
const isSaid = (label: string) => ['Command', 'File', 'Files'].includes(label)
const locked = $derived(sent || !steady.ready)

/** Whether all of the text was in sight in this layout. Nobody allows what they haven't got to. */
let seen = $state(false)
/** The same for the rule that “Allow … here” gives a yes to. It is beside the answers. */
let seenRule = $state(false)
/** What is in sight now is below something that wasn't, so the way to a yes is up. */
let skipped = $state(false)
/** It wasn't at first, so the card says why “Allow” waits. */
let isLong = $state(false)
let end = $state<HTMLElement>()
let bar = $state<HTMLElement>()
let rule = $state<HTMLElement>()
let lookAgain = () => {}
/** Counts the layouts. `seen` and `seenRule` are for the one of now. */
let layout = 0
/**
 * What counted when the press began that is still going on. Without one, the press came all at once,
 * such as from a screen reader.
 */
let began: { by: string; layout: number; seen: boolean; seenRule: boolean } | undefined

/** How far down something has been in sight, from its start on, and which part of it is now. */
class Read {
  to = 0
  from = Number.POSITIVE_INFINITY
  #last = 0

  /** Whoever scrolls has been past all that is between. A focus that moves leaves it out. */
  look(from: number, to: number, isJump: boolean) {
    const start = isJump ? from : Math.min(from, this.from)
    if (start <= this.to + 1) this.to = Math.max(this.to, to, isJump ? 0 : this.#last)
    this.from = from
    this.#last = to
  }
}

function watchEnd(article: HTMLElement) {
  const scroller = article.closest('.above') ?? article
  let text = new Read()
  let means = new Read()
  /** The sizes that `layout` is for. */
  let sizes: number[] = []
  /** What is asked, in words. */
  let words = untrack(wordsNow)
  /** Where the card is in what scrolls. */
  let place = 0
  /** The focus moved, and the page may not have told yet that it scrolled there. */
  let hasFocused = false
  let focusing: ReturnType<typeof setTimeout> | undefined

  /** The part of the screen in which the card can be seen, and all sizes that it depends on. */
  function roomNow() {
    // Somebody who zoomed in with two fingers sees less than the page has.
    const { offsetTop = 0, height = innerHeight } = visualViewport ?? {}
    const room = { top: offsetTop, bottom: Math.min(offsetTop + height, innerHeight) }
    const heights = [innerHeight, height]
    for (let at = article.parentElement; at && at !== document.body; at = at.parentElement) {
      if (getComputedStyle(at).overflowY === 'visible') continue
      const box = at.getBoundingClientRect()
      room.top = Math.max(room.top, box.top)
      room.bottom = Math.min(room.bottom, box.bottom)
      heights.push(box.height)
    }
    return { ...room, heights }
  }
  /**
   * The answers stay at the bottom only below the start of their own question. Otherwise they would
   * sit under another one, and somebody would answer what they never saw. They are after the text
   * then, where nothing covers them. It changes where they are drawn, not their order.
   */
  function pin() {
    const start = article.querySelector('h3 code, .part pre')
    if (!bar || !start) return
    const box = scroller.getBoundingClientRect()
    const line = start.getBoundingClientRect().top + 20
    const isBelowStart = line <= Math.min(box.bottom, innerHeight) - bar.offsetHeight
    if (bar.classList.contains('pinned') === isBelowStart) return
    bar.classList.toggle('pinned', isBelowStart)
    // Buttons that appear under a finger don't count at once.
    if (isBelowStart) steady.touch()
  }
  /** After any change of a size or of the text, reading begins at the start again. */
  function beginAnew() {
    layout++
    text = new Read()
    means = new Read()
    seen = false
    seenRule = false
  }
  function look() {
    pin()
    if (!end || !bar) return
    const { top, bottom, heights } = roomNow()
    const { top: start, width } = article.getBoundingClientRect()
    const length = end.getBoundingClientRect().bottom - start
    const box = rule?.getBoundingClientRect()
    // Not how far something is scrolled, or somebody could lose the end again on the way to the answers.
    const now = [width, length, bar.offsetHeight, box?.height ?? 0, ...heights]
    const isNew = now.length !== sizes.length || now.some((one, at) => Math.abs(one - (sizes[at] ?? 0)) > 1)
    if (isNew) {
      sizes = now
      beginAnew()
    }
    const from = top - start
    const hasMoved = Math.abs(from - text.from) > 1
    // Nobody scrolled either if something above the card became smaller.
    const placeNow = start - scroller.getBoundingClientRect().top + scroller.scrollTop
    const isJump = (hasFocused && hasMoved) || Math.abs(placeNow - place) > 1
    place = placeNow
    if (hasMoved) hasFocused = false
    // Below the text are the answers, which stay in place, and they can cover it.
    const to = Math.min(bottom, bar.getBoundingClientRect().top) - start
    text.look(from, to, isJump)
    // The text fades out above the answers for as long as more of it is under them.
    bar.classList.toggle('covers', to < length - 1)
    if (box) means.look(top - box.top, bottom - box.top, isJump)
    skipped = from > text.to + 1
    if (!seen) {
      seen = text.to >= length - 1
      // It can come into sight by itself, such as when a phone's page gets the whole screen.
      if (!seen) isLong = true
      else if (scroller.scrollTop === 0) isLong = false
    }
    if (box) seenRule ||= means.to >= box.height - 1
  }
  lookAgain = look
  /** Without Flab's line about scrolling, and without what went wrong with an answer. */
  function wordsNow() {
    const all = [...article.children].filter((one) => one !== bar)
    const beside = [...(bar?.querySelectorAll('.rule, button') ?? [])]
    return JSON.stringify([asked.changes, ...[...all, ...beside].map((one) => one.textContent)])
  }
  /** Text that has changed is shown from its start, or something new could stay above what is seen. */
  function readAnew() {
    const now = wordsNow()
    // The page draws a question again also if nothing about it is different.
    if (now === words) return
    words = now
    beginAnew()
    const above = scroller.getBoundingClientRect().top - article.getBoundingClientRect().top
    if (above > 0) scroller.scrollTop -= above
    steady.touch()
    look()
  }
  const keyOf = (event: Event) => (event instanceof KeyboardEvent ? event.code : 'pointer')
  function begin(event: PointerEvent | KeyboardEvent) {
    if (event instanceof KeyboardEvent && ![' ', 'Enter'].includes(event.key)) return
    const isHeld = event instanceof KeyboardEvent && event.repeat
    // A key that somebody holds tells of itself again and again. Its press began at the first time.
    if (isHeld && began?.by === keyOf(event)) return
    const before = { layout, seen, seenRule }
    look()
    // Held from before there was this question.
    const counts = steady.ready && !isHeld && before.layout === layout
    began = {
      by: keyOf(event),
      layout,
      seen: counts && before.seen,
      seenRule: counts && before.seenRule,
    }
  }
  /** A press that ended elsewhere says nothing about the next one. */
  function letGo(event: PointerEvent | KeyboardEvent) {
    const mine = began
    if (mine?.by !== keyOf(event)) return
    // Its click comes only after this.
    if (event.type === 'pointercancel') began = undefined
    else
      setTimeout(() => {
        if (began === mine) began = undefined
      }, 400)
  }
  function focused() {
    hasFocused = true
    clearTimeout(focusing)
    // The page tells of a scroll before it draws, which can take a while on a busy computer.
    focusing = setTimeout(() => {
      const mine = focusing
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          if (mine === focusing) hasFocused = false
        }),
      )
    }, 200)
  }
  // These come after the page has been laid out, so the changes are drawn by then.
  const resized = new ResizeObserver(look)
  resized.observe(scroller)
  resized.observe(article)
  const sighted = new IntersectionObserver(look)
  if (end) sighted.observe(end)
  const changed = new MutationObserver(readAnew)
  changed.observe(article, { childList: true, characterData: true, subtree: true })
  const offs = [
    on(window, 'scroll', look, { capture: true, passive: true }),
    on(window, 'focusin', focused, { capture: true }),
    on(article, 'pointerdown', begin, { capture: true }),
    on(article, 'keydown', begin, { capture: true }),
    on(window, 'pointerup', letGo, { capture: true }),
    on(window, 'pointercancel', letGo, { capture: true }),
    on(window, 'keyup', letGo, { capture: true }),
  ]
  visualViewport?.addEventListener('resize', look)
  visualViewport?.addEventListener('scroll', look)
  return () => {
    clearTimeout(focusing)
    changed.disconnect()
    resized.disconnect()
    sighted.disconnect()
    for (const off of offs) off()
    visualViewport?.removeEventListener('resize', look)
    visualViewport?.removeEventListener('scroll', look)
  }
}

/** Answers only if this is what the person saw when they pressed it. */
function press(event: MouseEvent, answer: Answer) {
  const from = began ?? { layout, seen, seenRule }
  began = undefined
  // The card can have changed since the page last drew. That can only take a yes away: what comes into
  // sight now, nobody has seen yet.
  lookAgain()
  if ('answer' in answer && answer.answer !== 'no') {
    const isSeen = from.seen && (from.seenRule || !hasRule || answer.answer !== 'conversation')
    if (!isSeen || from.layout !== layout) {
      // Pale for a moment also if it changed only while the button was held.
      if (seen) steady.touch()
      return
    }
  }
  if (!sent && steady.allows(event)) onAnswer(answer)
}

function show(place: HTMLElement, { path, patch }: { path: string; patch: string }) {
  const block = diff(place, { label: `Change to ${path}`, files: false, whole: true })
  block.show(patch)
  return () => block.remove()
}
</script>

{#snippet noted(notes: string[] | undefined)}
  {#each notes as note, index (index)}<p class="note">{note}</p>{/each}
{/snippet}

{#snippet part({ label, text, notes }: Part)}
  <div class={['part', isSaid(label) && 'command', label === 'In the folder' && 'beside']}>
    <p class="quiet">{label}</p>
    {#if text !== undefined}<pre>{text}</pre>{/if}
    {@render noted(notes)}
  </div>
{/snippet}

<article aria-labelledby="{id}-title" {@attach watchEnd}>
  <h3 id="{id}-title" tabindex="-1">
    <b>
      May {agentIn(agents, request.agent, engine)}
      {#if asked.single}
        {asked.single.verb} <code>{asked.single.part.text}</code>?
      {:else}
        {asked.does}?
      {/if}
    </b>
    <!-- Its own words, which can say anything. -->
    {#each asked.says as words, index (index)}
      <span class="quiet">“{words}”</span>
    {/each}
  </h3>
  {#each asked.parts as one, index (index)}
    {#if one === asked.single?.part}{@render noted(one.notes)}{:else}{@render part(one)}{/if}
  {/each}
  {#each asked.notes as note, index (index)}<p class="setting">{note}</p>{/each}
  {#each asked.changes as change, index (index)}
    <!-- Only another text is drawn anew, and not each time that the conversation is read. -->
    {const path = $derived(change.path)}
    {const patch = $derived(change.patch)}
    {#if change.file}{@render part(change.file)}{/if}
    {#if change.isSame}
      <p class="setting">The file stays as it is.</p>
    {:else}
      {#if change.isPart}
        <p class="quiet">Flab doesn’t know where in the file this is.</p>
      {/if}
      <div
        class={['change', change.isPart && 'unnumbered']}
        {@attach (place) => show(place, { path, patch })}
      ></div>
    {/if}
  {/each}
  {#if asked.hidden}
    <p>Flab can’t show all of it, so it can’t be allowed here.</p>
  {:else if !may('once')}
    <p>{engine} offers no way to allow only this.</p>
  {/if}
  <div class="end" bind:this={end}></div>
  <!-- It stays at the bottom while the text goes by above it, and “No” is first. -->
  <div class="answers" bind:this={bar}>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    <div class={['row', isShort && 'short']}>
    <!-- Flab's own words. They are where the button is, so nobody allows it without them. -->
    {#if lasts && hasRule}
      <p id="{id}-means" class="rule small quiet" bind:this={rule}>
        “{lasts.button}”: {meaning}
      </p>
    {/if}
    <div class="buttons">
      <button aria-disabled={locked} onclick={(event) => press(event, { answer: 'no' })}>No</button>
      {#if may('once')}
        <button
          class={{ main: !lasts }}
          aria-disabled={locked || !seen}
          onclick={(event) => press(event, { answer: 'once' })}
        >
          Allow once
        </button>
      {/if}
      {#if lasts}
        <button
          class="main"
          aria-disabled={locked || !seen || (hasRule && !seenRule)}
          title={hasRule ? undefined : meaning}
          aria-describedby={hasRule ? `${id}-means` : undefined}
          onclick={(event) => press(event, { answer: 'conversation' })}
        >
          {lasts.button}
        </button>
      {/if}
    </div>
    </div>
    <!-- It lies over the text and takes no room, so it moves neither the text nor the answers. -->
    {#if isLong && may('once')}
      <p class={['quiet', 'further', seen && 'seen']} role="status">
        {#if seen}That is all of it.{:else if skipped}Scroll back to what you passed to allow it{:else}Scroll to its end to allow it{/if}
      </p>
    {/if}
    {#if sent}<p class="hidden" role="status">Your answer is on its way.</p>{/if}
  </div>
</article>

<style>
  /* Not a grid, in which `sticky` wouldn't reach beyond its row. */
  article {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
    font-size: 13.5px;
  }

  /* Lines of whole pixels. With a part of one left to scroll, the wheel stays in the card at its end, and
     never gets to what is below it on the page. */
  article,
  pre {
    line-height: round(1.5em, 1px);
  }

  .end {
    height: 1px;
    flex: none;
    margin-top: -8px;
  }

  .answers {
    /* So that it covers the text when it is pinned, and takes the same room when it isn't. */
    position: relative;
    display: grid;
    gap: 6px;
    padding-block: 2px 4px;
    background: var(--flab-panel);
  }

  /* More of the text is under them. */
  .answers:global(.pinned.covers)::before {
    content: '';
    position: absolute;
    inset: auto 0 100%;
    height: 28px;
    background: linear-gradient(transparent, var(--flab-panel));
    pointer-events: none;
  }

  /* Half of the window is for what was said, so that somebody can look at both. With the keyboard of a
     phone open, half would be less than the answers and the start of the question. */
  @media (width >= 760px), (height >= 480px) {
    :global(.above):has(article) {
      max-height: 50dvh;
    }
  }

  .answers:global(.pinned) {
    position: sticky;
    bottom: 0;
    /* Its lower edge can lie within a pixel, where a line of the text would show. */
    box-shadow: 0 1px var(--flab-panel);
  }

  h3 {
    margin: 0;
    font: inherit;
    overflow-wrap: anywhere;
  }

  /* All of it is there, however long it is. */
  h3 code {
    padding: 1px 6px;
    border: 1px solid var(--flab-line);
    border-radius: 6px;
    box-decoration-break: clone;
    background: var(--flab-code);
    font-weight: 400;
    white-space: pre-wrap;
  }

  h3:focus {
    outline: none;
  }

  b {
    font-weight: 600;
  }

  /* Its name, and then what it is. */
  .part {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 4px;
  }

  /* The question says that it is a command. A screen reader still gets its name. */
  .command > .quiet,
  .hidden {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    clip-path: inset(50%);
  }

  /* As high as its text: whoever wants to allow it has gone past all of it. */
  pre {
    margin: 0;
    padding: 9px 12px;
    border: 1px solid var(--flab-line);
    border-radius: 10px;
    background: var(--flab-code);
    color: var(--flab-text);
    overflow-wrap: anywhere;
    tab-size: 4;
    white-space: pre-wrap;
  }

  p {
    overflow-wrap: anywhere;
  }

  /* Its name stands before it, so that a short question has room for its answers. */
  .beside:has(pre) {
    grid-template-columns: auto minmax(0, 1fr);
    align-items: baseline;
    column-gap: 10px;
  }

  .note {
    color: var(--flab-attention-text);
    font-weight: 600;
  }

  .beside .note {
    grid-column: 1 / -1;
  }

  /* It is there only while the end isn't in sight, so it never covers the end. */
  .further {
    position: absolute;
    inset: auto 0 100%;
    padding-top: 16px;
    background: linear-gradient(transparent, var(--flab-panel) 16px);
    pointer-events: none;
  }

  .seen {
    visibility: hidden;
  }

  h3 .quiet {
    font-weight: 400;
  }

  .change {
    min-width: 0;
  }

  /* Its file stands above it. Between two places in it is a line, and the numbers go on after it. */
  .change :global(:is(.row.file, .row.hunk)) {
    display: none;
  }

  .change :global(.row.hunk ~ .row.hunk) {
    display: block;
    height: 0;
    margin-block: 8px;
    padding: 0;
    border-top: 1px dashed var(--flab-line);
    font-size: 0;
  }

  .unnumbered :global(.flab-diff .short .row) {
    padding-left: calc(8px + 2ch);
    text-indent: -2ch;
  }

  .unnumbered :global(.flab-diff .short .flab-line-number) {
    display: none;
  }

  .row {
    display: grid;
    gap: 6px;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  /* Beside the button that it is about, where it takes no height. */
  @container strip (width >= 720px) {
    .row.short {
      display: flex;
      flex-direction: row-reverse;
      justify-content: flex-end;
      align-items: center;
      gap: 12px;
    }

    .row.short .buttons {
      flex: none;
      max-width: 65%;
    }

    .row.short .rule {
      flex: 1;
      min-width: 0;
    }
  }

  button {
    min-height: 36px;
    padding: 7px 14px;
    text-align: left;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  @container strip (width < 460px) {
    .buttons {
      display: grid;
      grid-template-columns: 1fr 1fr;
    }

    button {
      text-align: center;
    }

    button:only-child,
    button:nth-child(3) {
      grid-column: 1 / -1;
    }
  }

  @media (pointer: coarse), (width < 760px) {
    button {
      min-height: 44px;
    }
  }

  @media (width < 760px), (height < 560px) {
    article {
      gap: 6px;
    }

    pre {
      padding: 6px 10px;
    }
  }

  /* Such as with a phone's keyboard open: here the answers would cover all that there is to read. */
  @media (height < 360px) {
    .answers:global(.pinned) {
      position: relative;
      bottom: auto;
    }
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
