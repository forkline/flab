<script lang="ts">
import AskCommand from './AskCommand.svelte'
import type { CommandQuestion } from './api.ts'
import type { About, Connections, Look, Looking } from './connections.ts'
import { when } from './shared.ts'
import { visibly } from './visibly.ts'

/** Below a tool that shows tickets: where they come from, how old they are, and what is wrong. */
interface Props {
  connections: Connections
  looking: Looking
  /** Only what the person has to do something about. The tool shows other things too. */
  quiet?: boolean
  /** The connections that the panel asks by name. */
  asks?: string[]
}

const { connections, looking, quiet = false, asks = [] }: Props = $props()

let look = $state.raw<Look>()
let problem = $state.raw<unknown>()
let asked = $state.raw<{ about: About; question: CommandQuestion }>()
/** Why something that the person pressed didn't happen. */
let failed = $state<string>()

const needs = ({ state }: About) => state === 'broken' || state === 'failed' || state === 'asks'
const all = $derived(look?.connections.filter((about) => !quiet || needs(about)) ?? [])
/** Those that the panel asks and that there are not. */
const missing = $derived(
  asks
    .filter((name) => look && !look.connections.some((about) => about.name === name))
    .map((name) => ({ name, off: look?.off?.find((one) => one.name === name) })),
)
const nothing = $derived(
  quiet && all.length === 0 && missing.length === 0 && !failed && (look || problem === undefined),
)
const isAsking = $derived(all.some(({ asking }) => asking))
const canAskAgain = $derived(all.some(({ state }) => state === 'ready' || state === 'failed'))

/** Flab asks the trackers only while a person sees the tickets. */
function whileSeen(place: HTMLElement) {
  let stop: (() => void) | undefined
  let isInView = false
  const check = () => {
    const isSeen = isInView && document.visibilityState === 'visible'
    if (isSeen === (stop !== undefined)) return
    stop?.()
    stop = isSeen
      ? looking.start((next, why) => {
          look = next
          problem = why
        })
      : undefined
  }
  // Another workspace, or on a phone another panel, takes this one out of the view.
  const observer = new IntersectionObserver((entries) => {
    isInView = entries.at(-1)?.isIntersecting ?? false
    check()
  })
  observer.observe(place)
  document.addEventListener('visibilitychange', check)
  return () => {
    observer.disconnect()
    document.removeEventListener('visibilitychange', check)
    stop?.()
  }
}

async function lookAt(about: About) {
  failed = undefined
  try {
    const question = await connections.question(about.name)
    if (question) asked = { about, question }
    // Somebody allowed it on another page.
    else looking.soon()
  } catch (error) {
    failed = String(error)
  }
}

async function answer(yes: 'yes' | 'no' | 'later') {
  const { about, question } = asked ?? {}
  asked = undefined
  if (yes !== 'yes' || !about || !question) return
  const done = await connections.allow(about.name, question)
  if (done.result !== 'done')
    failed = ('reason' in done && done.reason) || 'Flab doesn’t answer.'
  looking.soon()
}

const tickets = (count: number) => `${count} ${count === 1 ? 'ticket' : 'tickets'}`

function countOf({ count, more, at }: About) {
  const some = more > 0 ? `${count} of ${tickets(count + more)}` : tickets(count)
  return at ? `${some}, as of ${when(at)}` : some
}

/** What Flab couldn't read, in one sentence. */
function leftOut({ left_out, wrong = [] }: About) {
  const [first] = wrong
  if (!left_out || !first) return ''
  const what = left_out === 1 ? 'One line' : `${left_out} lines`
  return `${what} of its answer didn’t fit. In line ${first.line}${first.id ? ` (${first.id})` : ''}: ${first.message}`
}
</script>

<section aria-label="Where the tickets come from" class={{ nothing }} {@attach whileSeen}>
  {#if problem !== undefined && !look}
    <p role="status">{String(problem)}</p>
  {:else if nothing}
    <!-- The place stays, because Flab asks the trackers while it's in view. -->
  {:else if look && all.length === 0 && missing.length === 0}
    <div class="line needs">
      <p>
        This tool shows tickets, and Flab isn’t connected to a tracker yet, such as GitHub or a
        Forgejo server.
      </p>
      <a class="button" href="#settings/connections">Set up a connection</a>
    </div>
  {:else if look}
    <ul class="flab-aligned">
      {#each missing as { name, off } (name)}
        <li class="line needs">
          <p>
            This asks the connection <code>{visibly(name)}</code>,
            {off ? 'which you turned off on this computer.' : 'and there is none.'}
          </p>
          <a class="button flab-act" href={off ? '#settings/connections' : `#settings/connections/${encodeURIComponent(name)}`}>
            {off ? 'Connections' : 'Set it up'}
          </a>
        </li>
      {/each}
      {#each all as about (about.name)}
        <li class={['line', needs(about) && 'needs']}>
          <div>
            <p>
              <strong>{visibly(about.title)}</strong>
              {#if about.state === 'asks'}
                has to be allowed before Flab asks it for tickets.
              {:else if about.state === 'broken' || about.state === 'failed'}
                {visibly([about.problem, about.todo].filter(Boolean).join(' '))}
                {#if about.count > 0}<span>You see {countOf(about)}.</span>{/if}
              {:else if about.state === 'asking'}
                {about.count > 0 ? `${tickets(about.count)} so far.` : 'Flab is asking for its tickets.'}
              {:else}
                {countOf(about)}
              {/if}
            </p>
            {#each [...(about.notes ?? []), leftOut(about)].filter(Boolean) as note (note)}<p>{visibly(note)}</p>{/each}
          </div>
          {#if about.state === 'asks'}
            <button class="flab-act" aria-label="Look at the command of {visibly(about.title)}" onclick={() => lookAt(about)}>
              Look at it
            </button>
          {:else if about.set_up}
            <a
              class="button flab-act"
              href="#settings/connections/{encodeURIComponent(about.name)}/set-up"
              aria-label="Set up {visibly(about.title)}">Set it up</a
            >
          {:else if about.state === 'broken'}
            <a class="button flab-act" href="#settings/connections/{encodeURIComponent(about.name)}">Repair it</a>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="actions">
      {#if canAskAgain}
        <button aria-disabled={isAsking} onclick={() => isAsking || looking.again()}>
          {isAsking ? 'Asking…' : 'Look again'}
        </button>
      {/if}
      <a class="button" href="#settings/connections">Connections</a>
    </div>
  {/if}
  {#if failed}<p class="line needs" role="alert">{visibly(failed)}</p>{/if}
</section>

{#if asked}
  <AskCommand title={asked.about.title} question={asked.question} values={{}} isConnection {answer} />
{/if}

<style>
  section {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 20px;
    min-height: 44px;
    max-height: 40%;
    padding: 2px var(--flab-space-frame);
    overflow: auto;
    border-top: 1px solid var(--flab-line);
    color: var(--flab-text-quiet);
    font-size: var(--flab-type-size-small);
    overflow-wrap: anywhere;
  }

  .nothing {
    min-height: 1px;
    padding: 0;
    border: 0;
  }

  ul {
    display: grid;
    flex: 0 1 auto;
    row-gap: 4px;
    min-width: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .button {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 19px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-quiet);
    color: var(--flab-text);
    font-weight: 600;
    text-decoration: none;
  }

  button,
  .button {
    flex: none;
  }

  .line {
    display: flex;
    align-items: center;
    gap: 20px;
    min-width: 0;
  }

  div.line > p {
    max-width: var(--flab-reading-width);
  }

  /* The rows of the list share the column of their buttons. */
  li.line {
    display: grid;
  }

  .needs {
    flex: 1 1 100%;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
  }

  .needs button,
  .needs .button {
    background: var(--flab-panel);
    color: var(--flab-text);
  }

  /* Titles in another direction don’t turn the words around them. */
  strong,
  p span {
    unicode-bidi: isolate;
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }

  .actions button,
  .actions .button {
    background: none;
    color: inherit;
  }

  .actions .button:hover {
    text-decoration: underline;
  }
</style>
