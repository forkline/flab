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
/** It wasn't at first, so the card says why “Allow” waits. */
let isLong = $state(false)
let end = $state<HTMLElement>()
let bar = $state<HTMLElement>()
let lookAgain = () => {}

function watchEnd(article: HTMLElement) {
  const scroller = article.closest('.above') ?? article
  function isInSight(element: HTMLElement) {
    if (!bar) return false
    const at = element.getBoundingClientRect()
    const box = scroller.getBoundingClientRect()
    // Below the text are the answers, which stay in place, and they can cover it.
    return (
      at.height > 0 &&
      at.top >= Math.max(box.top, 0) - 1 &&
      at.bottom <= Math.min(box.bottom, bar.getBoundingClientRect().top, innerHeight) + 1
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
  /** All that decides which part of the text is in sight, apart from how far it is scrolled. */
  function layoutNow(end: HTMLElement) {
    const { top, width } = article.getBoundingClientRect()
    const box = scroller.getBoundingClientRect()
    const place = top - box.top + scroller.scrollTop
    const text = end.getBoundingClientRect().top - top
    const room = Math.min(box.bottom, innerHeight) - Math.max(box.top, 0)
    return [width, place, text, room, bar?.offsetHeight ?? 0].map(Math.round).join(' ')
  }
  /** The layout in which the end was last in sight. */
  let layout = ''
  function look() {
    pin()
    if (!end) return
    const now = layoutNow(end)
    if (isInSight(end)) {
      layout = now
      // It can come into sight by itself, such as when a phone's page gets the whole screen.
      if (!seen && scroller.scrollTop === 0) isLong = false
      seen = true
    } else if (!seen || layout !== now) {
      // What was in sight in another layout can be under the answers in this one.
      seen = false
      isLong = true
    }
  }
  lookAgain = look
  // These come after the page has been laid out, so the changes are drawn by then.
  const resized = new ResizeObserver(look)
  resized.observe(scroller)
  resized.observe(article)
  const sighted = new IntersectionObserver(look)
  if (end) sighted.observe(end)
  addEventListener('scroll', look, { capture: true, passive: true })
  return () => {
    resized.disconnect()
    sighted.disconnect()
    removeEventListener('scroll', look, { capture: true })
  }
}

/** Answers only if this is what the person saw when they pressed it. */
function press(event: MouseEvent, answer: Answer) {
  // The card can have changed since the page last drew.
  lookAgain()
  if ('answer' in answer && answer.answer !== 'no' && !seen) return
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
      <p id="{id}-means" class="small quiet">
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
          aria-disabled={locked || !seen}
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
        {seen ? 'That is all of it.' : 'Scroll to its end to allow it'}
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
