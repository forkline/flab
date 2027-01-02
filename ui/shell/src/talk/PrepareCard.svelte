<script lang="ts">
/**
 * A private copy that isn't prepared, in the place of what an agent asks: which command failed and
 * its last lines, to try again or to go on. No agent begins before a person chose.
 */
import type { Conversation } from '@forkline/flab-tool'
import { exactly, visibly } from '../visibly.ts'
import PrepareAllow from './PrepareAllow.svelte'
import type { Preparing, Talks } from './source.ts'
import { steadyIn } from './steady.svelte.ts'

interface Props {
  id: string
  talks: Talks
  conversation: string
  product: string
  unprepared: NonNullable<Conversation['unprepared']>
}

const { id, talks, conversation, product, unprepared }: Props = $props()

/** As many of the last lines are shown. */
const lines = 12

let card = $state<HTMLElement>()
const steady = steadyIn(() => card)
let sending = $state(false)
let problem = $state<string>()
/** The commands changed, or a person took their yes back, so it has to be given first. */
let question = $state.raw<Preparing>()

const last = $derived(
  (unprepared.output ?? '').trimEnd().split('\n').slice(-lines).join('\n'),
)
const failed = $derived(unprepared.command !== undefined)

async function choose(without: boolean): Promise<string | undefined> {
  sending = true
  problem = undefined
  const done = await talks.prepare(conversation, without)
  sending = false
  if (done.result !== 'done') {
    problem = done.reason ?? 'Flab didn’t answer. Press it again.'
    return problem
  }
  question = done.value.result === 'asks' ? done.value.prepare : undefined
}

function press(event: Event, without: boolean) {
  if (!sending && steady.allows(event)) void choose(without)
}

async function allow() {
  if (!question) return
  const { repository, content } = question
  const done = await talks.allowPreparing(product, repository, content)
  if (done.result !== 'done') return done.reason ?? 'Flab didn’t answer. Press it again.'
  return choose(false)
}
</script>

<section class="failed" bind:this={card} aria-label="The copy isn’t prepared">
  <p>
    <b>{failed ? 'A command that prepares the copy failed' : 'Before the agent begins'}</b>
  </p>
  <p class="reason">{visibly(unprepared.reason)}</p>
  {#if last}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (it scrolls, so the keyboard has to reach it) -->
    <section class="output" aria-label="Its last lines" tabindex="0">
      <pre>{visibly(last)}</pre>
    </section>
  {:else if !failed}
    <ol>
      {#each unprepared.commands ?? [] as command, index (index)}
        <li><pre>{exactly(command)}</pre></li>
      {/each}
    </ol>
  {/if}
  {#if problem}<p class="small" role="alert">{visibly(problem)}</p>{/if}
  {#if question}
    {#key question.content}
      <PrepareAllow
        id="{id}-allow"
        {product}
        {question}
        onAllow={allow}
        onRefuse={() => (question = undefined)}
      />
    {/key}
  {:else}
    <div class="buttons">
      <button type="button" aria-disabled={!steady.ready || sending} onclick={(event) => press(event, true)}>
        {failed ? 'Go on anyway' : 'Go on without them'}
      </button>
      <button type="button" aria-disabled={!steady.ready || sending} onclick={(event) => press(event, false)}>
        {failed ? 'Try again' : 'Run them'}
      </button>
    </div>
  {/if}
</section>

<style>
  .failed {
    display: grid;
    gap: 8px;
    min-width: 0;
    padding: 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-radius, 10px);
    overflow-wrap: anywhere;
  }

  p,
  ol {
    margin: 0;
  }

  ol {
    padding-left: 22px;
  }

  pre {
    margin: 0;
    white-space: pre-wrap;
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  .output {
    max-height: 180px;
    overflow: auto;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 10px;
  }

  [aria-disabled='true'] {
    color: var(--flab-text-quiet);
  }
</style>
