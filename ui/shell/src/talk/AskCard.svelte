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
  /** Where the conversation works. */
  folder: string | undefined
  steady: Steady
  /** The answer is on its way, or it is there and the question will go away. */
  sent: boolean
  problem: string | undefined
  /** What to do instead, as far as it is written. */
  instead: string
  onInstead(text: string): void
  onAnswer(answer: Answer): void
}

const { id, request, agents, folder, steady, sent, problem, instead, onInstead, onAnswer }: Props =
  $props()

const asked = $derived(askedOf(request.request, request.covers, folder, request.allows))
/** Nobody allows what they can't see. */
const may = (answer: 'once' | 'conversation') =>
  !asked.hidden && request.answers?.includes(answer) === true
const locked = $derived(sent || !steady.ready)

/** Whether the end of the text was in sight. Nobody allows what they haven't got to. */
let seen = $state(false)
/** The same for what the lasting answer means, which is below that. */
let seenMeans = $state(false)
/** It wasn't at first, so the card says why “Allow” waits. */
let isLong = $state(false)
let end = $state<HTMLElement>()
let meansEnd = $state<HTMLElement>()
let bar = $state<HTMLElement>()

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
  function look() {
    pin()
    if (!seen && end) {
      if (isInSight(end)) seen = true
      else isLong = true
    }
    if (!seenMeans && meansEnd) {
      if (isInSight(meansEnd)) seenMeans = true
      else isLong = true
    }
  }
  // These come after the page has been laid out, so the changes are drawn by then.
  const resized = new ResizeObserver(look)
  resized.observe(scroller)
  resized.observe(article)
  const sighted = new IntersectionObserver(look)
  for (const mark of [end, meansEnd]) if (mark) sighted.observe(mark)
  addEventListener('scroll', look, { capture: true, passive: true })
  return () => {
    resized.disconnect()
    sighted.disconnect()
    removeEventListener('scroll', look, { capture: true })
  }
}

/** Answers only if this is what the person saw when they pressed it. */
function press(event: MouseEvent, answer: Answer) {
  if ('answer' in answer && answer.answer !== 'no' && !seen) return
  if ('answer' in answer && answer.answer === 'conversation' && !seenMeans) return
  if (!sent && steady.allows(event)) onAnswer(answer)
}

function show(place: HTMLElement, { path, patch }: { path: string; patch: string }) {
  const block = diff(place, { label: `Change to ${path}`, files: false, whole: true })
  block.show(patch)
  return () => block.remove()
}
</script>

<article aria-labelledby="{id}-title" {@attach watchEnd}>
  <h3 id="{id}-title" tabindex="-1">{agentIn(agents, request.agent)} {asked.does}</h3>
  {#each asked.parts as { label, text }, index (index)}
    <div class={['part', label === 'Command' && 'command']}>
      <p class="small quiet">{label}</p>
      <pre>{text}</pre>
    </div>
  {/each}
  {#each asked.changes as change, index (index)}
    <div class="change" {@attach (place) => show(place, change)}></div>
  {/each}
  {#each asked.says as words, index (index)}
    <p class="small quiet">The engine says: “{words}”</p>
  {/each}
  {#if asked.hidden}
    <p class="small">
      Flab can’t show all of it, such as a picture or a sound, so it doesn’t offer to allow it.
    </p>
  {:else if !may('once')}
    <p class="small">The engine offers no way to allow only this, so you can only say no.</p>
  {/if}
  <div class="end" bind:this={end}></div>
  <!-- Flab's own words about one button, which nothing that is asked can change. -->
  {#if may('conversation') && asked.always}
    <p id="{id}-means" class="small quiet">
      “{asked.always.button}”: {asked.always.means}, for all agents of this conversation.
    </p>
    <div class="end" bind:this={meansEnd}></div>
    <!-- Nobody has to have read this one. -->
    <p class="small quiet">You can take it back under “Place and permissions”.</p>
  {/if}
  <!-- It stays at the bottom while the text goes by above it, and “No” is first. -->
  <div class="answers" bind:this={bar}>
    {#if problem}<p class="problem" role="alert">{problem}</p>{/if}
    <div class="buttons">
      <button aria-disabled={locked} onclick={(event) => press(event, { answer: 'no' })}>No</button>
      {#if may('once')}
        <button
          aria-disabled={locked || !seen}
          onclick={(event) => press(event, { answer: 'once' })}
        >
          Allow once
        </button>
      {/if}
      {#if may('conversation') && asked.always}
        <button
          aria-disabled={locked || !seen || !seenMeans}
          aria-describedby="{id}-means"
          onclick={(event) => press(event, { answer: 'conversation' })}
        >
          {asked.always.button}
        </button>
      {/if}
    </div>
    <!-- It keeps its place, so that nothing moves under a finger. -->
    {#if isLong && may('once')}
      <p class="small" role="status">
        {#if !seen}
          More to read before you can allow it.
        {:else if may('conversation') && asked.always && !seenMeans}
          Read on to see what “{asked.always.button}” means.
        {:else}
          That is all of it.
        {/if}
      </p>
    {/if}
  </div>
  <details open={instead !== ''}>
    <summary>Say what to do instead</summary>
    <label class="small quiet" for="{id}-instead">
      It becomes your next message, after your “No”.
    </label>
    <textarea
      id="{id}-instead"
      rows="2"
      value={instead}
      oninput={(event) => onInstead(event.currentTarget.value)}
    ></textarea>
    <button
      aria-disabled={locked || !instead.trim()}
      onclick={(event) => {
        if (instead.trim()) press(event, { answer: 'no', message: instead })
      }}
    >
      Say no, and send this
    </button>
  </details>
  {#if sent}<p class="small" role="status">Your answer is on its way.</p>{/if}
</article>

<style>
  /* Not a grid, in which `sticky` wouldn't reach beyond its row. */
  article {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  .end {
    height: 1px;
    flex: none;
  }

  .answers {
    /* So that it covers the text when it is pinned, and takes the same room when it isn't. */
    position: relative;
    display: grid;
    gap: 6px;
    padding-block: 6px;
    border-top: 1px solid var(--flab-line);
    background: var(--flab-panel);
  }

  .answers:global(.pinned) {
    position: sticky;
    bottom: 0;
  }

  h3 {
    margin: 0;
    font: inherit;
    font-weight: 650;
    overflow-wrap: anywhere;
  }

  h3:focus {
    outline: none;
  }

  .part {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }

  /* As high as its text: whoever wants to allow it has gone past all of it. */
  pre {
    margin: 0;
    padding: 8px 12px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    color: var(--flab-text);
    overflow-wrap: anywhere;
    tab-size: 4;
    white-space: pre-wrap;
  }

  p {
    overflow-wrap: anywhere;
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
    height: auto;
    padding-block: 8px;
    text-align: left;
  }

  /* One row on a phone, and little of its height. */
  @media (width < 760px), (height < 560px) {
    article {
      gap: 4px;
    }

    /* A short text goes beside its name, which saves a line. */
    .part {
      flex-direction: row;
      flex-wrap: wrap;
      align-items: baseline;
      column-gap: 8px;
    }

    /* The title says that it is a command. Screen readers still get its name. */
    .command p {
      position: absolute;
      overflow: hidden;
      width: 1px;
      height: 1px;
      clip-path: inset(50%);
    }

    pre {
      flex: 1 1 auto;
      min-width: 0;
      padding: 3px 8px;
    }

    .answers {
      padding-block: 3px;
    }

    .buttons {
      gap: 6px;
    }

    .buttons button {
      padding-inline: 11px;
    }
  }

  /* Such as with a phone's keyboard open: here the answers would cover all that there is to read. */
  @media (height < 360px) {
    .answers:global(.pinned) {
      position: static;
    }
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  details[open] {
    display: grid;
    gap: 6px;
  }

  summary {
    display: flex;
    align-items: center;
    min-height: 44px;
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  textarea {
    width: 100%;
    padding: 9px 12px;
    border: 1px solid var(--flab-text-quiet);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
    font-size: max(16px, var(--flab-type-size));
    resize: vertical;
  }

  .problem {
    padding: 8px 14px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }
</style>
