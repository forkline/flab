<script lang="ts">
/**
 * The commands that prepare a private copy, for a yes. As with a named command, it counts once the
 * end of them was in sight and the button has been there for a moment. See decision 0055.
 */
import { untrack } from 'svelte'
import ToRead from '../ToRead.svelte'
import { ToEnd } from '../to-end.svelte.ts'
import { exactly, visibly } from '../visibly.ts'
import type { Preparing } from './source.ts'
import { steadyIn } from './steady.svelte.ts'

interface Props {
  /** For the ids of elements. */
  id: string
  product: string
  question: Preparing
  /** Says what went wrong, if something did. */
  onAllow(): Promise<string | undefined>
  onRefuse(): void
}

const { id, product, question, onAllow, onRefuse }: Props = $props()

let card = $state<HTMLElement>()
const steady = steadyIn(() => card)
const read = new ToEnd()
let sending = $state(false)
let problem = $state<string>()

$effect(() => {
  void question.content
  untrack(() => steady.touch())
})

const time = (seconds: number) =>
  seconds % 60 === 0
    ? `${seconds / 60} ${seconds === 60 ? 'minute' : 'minutes'}`
    : `${seconds} seconds`

async function allow(event: Event) {
  if (sending || !read.seen || !steady.allows(event)) return
  sending = true
  problem = await onAllow()
  sending = false
}
</script>

<section class="ask" bind:this={card} aria-labelledby="{id}-title">
  <p id="{id}-title">
    <b>
      {question.before
        ? `What prepares a copy of ${visibly(product)} has changed. Allow it again?`
        : `Allow these to run in each private copy of ${visibly(product)}?`}
    </b>
  </p>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
  <section class="all" aria-label="The commands" tabindex="0">
    <ol>
      {#each question.commands as command, index (index)}
        <li><pre>{exactly(command)}</pre></li>
      {/each}
    </ol>
    {#key question.content}<div class="end" {@attach read.watch}></div>{/key}
  </section>
  {#if question.before}
    <p class="small quiet">Before, you allowed {question.before.commands.map(exactly).join(', then ')}.</p>
  {/if}
  <ToRead {read}>Scroll to the last command to allow them</ToRead>
  <p class="small quiet">
    They run as you, in this order, before the agent begins, each for {time(question.timeout_seconds)}
    at most. Your yes is for them as they are, so Flab asks again when they change.
  </p>
  {#if problem}<p class="small" role="alert">{visibly(problem)}</p>{/if}
  <div class="buttons">
    <button type="button" onclick={onRefuse}>Don’t allow</button>
    <button
      type="button"
      class="yes"
      aria-disabled={!steady.ready || !read.seen || sending}
      onclick={allow}
    >
      Allow
    </button>
  </div>
</section>

<style>
  .ask {
    display: grid;
    gap: 8px;
    padding: 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-radius, 10px);
    overflow-wrap: anywhere;
  }

  .all {
    max-height: 160px;
    overflow: auto;
  }

  ol {
    margin: 0;
    padding-left: 22px;
  }

  pre {
    margin: 2px 0;
    white-space: pre-wrap;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .end {
    height: 1px;
  }

  p {
    margin: 0;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  .yes {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>
