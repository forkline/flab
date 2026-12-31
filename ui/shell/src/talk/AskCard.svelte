<script lang="ts">
import type { Agent, OpenRequest } from '@forkline/flab-tool'
import { diff } from '@forkline/flab-tool/diff'
import { agentIn, askedOf } from './asks.ts'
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

const asked = $derived(askedOf(request.request, request.covers, folder, request.allows))
/** Nobody allows what they can't see. */
const may = (answer: 'once' | 'conversation') =>
  !asked.hidden && request.answers?.includes(answer) === true
/** The answer that counts for the rest of the conversation. It leads, if there is one. */
const lasts = $derived(may('conversation') ? asked.always : undefined)
/** The question says already what it is. */
const isSaid = (label: string) => ['Command', 'File', 'Files'].includes(label)
const locked = $derived(sent || !steady.ready)

/** Whether the end was in sight in this layout. Nobody allows what they haven't got to. */
let seen = $state(false)
/** The same for the end of the rule that “Allow … here” gives a yes to. It is beside the answers. */
let seenRule = $state(false)
/** `Tab` went past text that was never in sight, so it has to be, before “Allow” counts. */
let skipped = $state(false)
/** It wasn't at first, so the card says why “Allow” waits. */
let isLong = $state(false)
let end = $state<HTMLElement>()
let bar = $state<HTMLElement>()
let rule = $state<HTMLElement>()
let lookAgain = () => {}
/** The layout that `seen` and `seenRule` are for. */
let layout = ''
/**
 * What counted when the press began that is still going on. Without one, the press came all at once,
 * such as from a screen reader.
 */
let began: { layout: string; seen: boolean; seenRule: boolean } | undefined

function watchEnd(article: HTMLElement) {
  const scroller = article.closest('.above') ?? article
  /** What the window shows, which is less than the page has if somebody zoomed in with two fingers. */
  function windowNow() {
    const { offsetTop = 0, height = innerHeight } = visualViewport ?? {}
    return { top: offsetTop, bottom: Math.min(offsetTop + height, innerHeight), height }
  }
  /** Whether the lower edge of this is on the screen, and above what can cover it. */
  function isInSight(element: HTMLElement, cover = Number.POSITIVE_INFINITY) {
    const { height, bottom: edge } = element.getBoundingClientRect()
    const box = scroller.getBoundingClientRect()
    const { top, bottom } = windowNow()
    return (
      height > 0 &&
      edge >= Math.max(box.top, top) &&
      edge <= Math.min(box.bottom, bottom, cover) + 1
    )
  }
  /**
   * The answers stay at the bottom only below the start of their own question. Otherwise they would
   * sit under another one, and somebody would answer what they never saw. They are after the text
   * then, where nothing covers them. It changes where they are drawn, not their order.
   */
  function pin() {
    const start = article.querySelector('.part pre')
    if (!bar || !start) return
    const box = scroller.getBoundingClientRect()
    const line = start.getBoundingClientRect().top + 20
    const isBelowStart = line <= Math.min(box.bottom, innerHeight) - bar.offsetHeight
    if (bar.classList.contains('pinned') === isBelowStart) return
    bar.classList.toggle('pinned', isBelowStart)
    // Buttons that appear under a finger don't count at once.
    if (isBelowStart) steady.touch()
  }
  /** How often what is asked has changed. */
  let changes = 0
  /**
   * All that decides which part of the text is in sight, apart from how far something is scrolled.
   * Otherwise somebody could lose the end again on the way from it to the answers.
   */
  function layoutNow(end: HTMLElement) {
    const { top, width } = article.getBoundingClientRect()
    const box = scroller.getBoundingClientRect()
    const place = top - box.top + scroller.scrollTop
    const text = end.getBoundingClientRect().top - top
    const room = [box.height, innerHeight, windowNow().height]
    return [changes, width, place, text, ...room, bar?.offsetHeight ?? 0].map(Math.round).join(' ')
  }
  /** Whether the end was in sight in this layout. */
  let reached = false
  /** How far down the text has been in sight, from its start on. */
  let read = 0
  /** What has been in sight below that, after `Tab` left something out. */
  let below: { from: number; to: number } | undefined
  let last = { from: 0, to: 0 }
  /** The focus moved, and the page may not have told yet that it scrolled there. */
  let hasFocused = false
  /** Whoever scrolls has been past all that is between. Only a focus that moves leaves text out. */
  function follow(bar: HTMLElement, isNew: boolean) {
    const start = article.getBoundingClientRect().top
    const box = scroller.getBoundingClientRect()
    const { top, bottom } = windowNow()
    const from = Math.max(box.top, top) - start
    const floor = Math.min(box.bottom, bottom, bar.getBoundingClientRect().top) - start
    const now = { from, to: Math.max(from, floor) }
    const hasMoved = Math.abs(from - last.from) > 1
    const isJump = hasFocused && (hasMoved || isNew)
    if (hasMoved) hasFocused = false
    const passed =
      isJump || isNew
        ? now
        : { from: Math.min(from, last.from), to: Math.max(now.to, last.to) }
    last = now
    if (isNew) {
      // The places of the text are others now.
      const leavesOut = isJump || below !== undefined
      read = leavesOut ? 0 : now.to
      below = leavesOut ? now : undefined
    } else if (below) {
      const isApart = passed.from > below.to + 1 || passed.to < below.from - 1
      below = isApart
        ? passed
        : { from: Math.min(passed.from, below.from), to: Math.max(passed.to, below.to) }
    } else if (passed.from > read + 1) below = passed
    else read = Math.max(read, passed.to)
    if (below && below.from <= read + 1) {
      read = Math.max(read, below.to)
      below = undefined
    }
  }
  function look() {
    pin()
    if (!end || !bar) return
    const now = layoutNow(end)
    follow(bar, layout !== now)
    if (layout !== now) {
      // What was in sight in another layout can be under the answers in this one.
      layout = now
      reached = false
      seen = false
      seenRule = false
    }
    // Below the text are the answers, which stay in place, and they can cover it.
    if (isInSight(end, bar.getBoundingClientRect().top)) reached = true
    skipped = below !== undefined
    if (!seen && reached && !skipped) {
      // It can come into sight by itself, such as when a phone's page gets the whole screen.
      if (scroller.scrollTop === 0) isLong = false
      seen = true
    } else if (!seen) isLong = true
    if (rule && isInSight(rule)) seenRule = true
  }
  lookAgain = look
  /** Of what is beside the answers, only the rule and the names of the buttons say what is allowed. */
  const isAsked = (target: Node) => {
    const element = target instanceof Element ? target : target.parentElement
    return Boolean(element?.closest('.rule, .buttons'))
  }
  /** Text that has changed is shown from its start, or something new could stay above what is seen. */
  function readAnew(records: MutationRecord[]) {
    if (records.every(({ target }) => bar?.contains(target) && !isAsked(target))) return
    changes++
    below = undefined
    const above = scroller.getBoundingClientRect().top - article.getBoundingClientRect().top
    if (above > 0) scroller.scrollTop -= above
    steady.touch()
    look()
  }
  function begin(event: PointerEvent | KeyboardEvent) {
    const before = { seen, seenRule }
    look()
    // A key that somebody holds was pressed for what was there before.
    const isHeld = event instanceof KeyboardEvent && event.repeat
    const counts = steady.ready && !isHeld
    began = {
      layout,
      seen: counts && before.seen && seen,
      seenRule: counts && before.seenRule && seenRule,
    }
  }
  let focusing: ReturnType<typeof setTimeout> | undefined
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
  addEventListener('scroll', look, { capture: true, passive: true })
  addEventListener('focusin', focused, { capture: true })
  visualViewport?.addEventListener('resize', look)
  visualViewport?.addEventListener('scroll', look)
  article.addEventListener('pointerdown', begin, { capture: true })
  article.addEventListener('keydown', begin, { capture: true })
  return () => {
    clearTimeout(focusing)
    changed.disconnect()
    visualViewport?.removeEventListener('resize', look)
    visualViewport?.removeEventListener('scroll', look)
    article.removeEventListener('pointerdown', begin, { capture: true })
    article.removeEventListener('keydown', begin, { capture: true })
    resized.disconnect()
    sighted.disconnect()
    removeEventListener('scroll', look, { capture: true })
    removeEventListener('focusin', focused, { capture: true })
  }
}

/** Answers only if this is what the person saw when they pressed it. */
function press(event: MouseEvent, answer: Answer) {
  const before = { layout, seen, seenRule }
  const from = began ?? before
  began = undefined
  // The card can have changed since the page last drew. That can only take a yes away: what comes into
  // sight now, nobody has seen yet.
  lookAgain()
  if ('answer' in answer && answer.answer !== 'no') {
    const isSeen = [from, before, { seen, seenRule }].every(
      (one) => one.seen && (one.seenRule || answer.answer !== 'conversation'),
    )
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

<article aria-labelledby="{id}-title" {@attach watchEnd}>
  <h3 id="{id}-title" tabindex="-1">
    <b>May {agentIn(agents, request.agent, engine)} {asked.does}?</b>
    <!-- Its own words, which can say anything. -->
    {#each asked.says as words, index (index)}
      <span class="quiet">“{words}”</span>
    {/each}
  </h3>
  {#each asked.parts as { label, text }, index (index)}
    <div class={['part', isSaid(label) && 'command']}>
      <p class="quiet">{label}</p>
      <pre>{text}</pre>
    </div>
  {/each}
  {#each asked.changes as change, index (index)}
    <div class="change" {@attach (place) => show(place, change)}></div>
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
    <!-- Flab's own words. They are where the button is, so nobody allows it without them. -->
    {#if lasts}
      <p id="{id}-means" class="rule small quiet" bind:this={rule}>
        “{lasts.button}”: {lasts.means}, for all agents of this conversation.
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
          aria-disabled={locked || !seen || !seenRule}
          aria-describedby="{id}-means"
          onclick={(event) => press(event, { answer: 'conversation' })}
        >
          {lasts.button}
        </button>
      {/if}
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
  .command p,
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

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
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
