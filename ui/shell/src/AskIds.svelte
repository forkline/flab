<!--
  Before a connection without a token gets the ids of tasks that a conversation started there. It is
  Flab's own, below the tool that would show them, so that no tool can press it. See "Before an id goes
  out" in `docs/decisions/0084-forkline-on-the-map.md`.
-->
<script lang="ts" module>
/** The panels that would ask about a conversation. One question shows, however many there are. */
const places = $state<{ of: string; rank: number; seen: boolean }[]>([])
</script>

<script lang="ts">
import type { Conversation, Ref } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import { MediaQuery } from 'svelte/reactivity'
import type { FlabApi } from './api.ts'
import type { IdsAsk } from './connections.ts'
import { Steady } from './talk/steady.svelte.ts'
import { visibly } from './visibly.ts'
import { watched } from './watched.svelte.ts'

interface Props {
  api: FlabApi
  conversation: Ref
  /** The lowest one that is on the screen asks. */
  rank: number
  /** It was answered, and the buttons are gone. */
  onAnswered(): void
  /** Whether a question is shown here, so that what is around can make room. */
  onShows(isShown: boolean): void
}

const { api, conversation, rank, onAnswered, onShows }: Props = $props()

interface Asked {
  ref: Ref<'flab/connection'>
  title: string
  ids?: IdsAsk
}

const found = untrack(() =>
  watched(api, async (reader) => {
    const { started_elsewhere } = (await reader.read(conversation)) as Conversation
    // Without a start call, nothing is asked of anybody.
    if (!started_elsewhere?.length) return []
    return (await reader.list('flab/connection', conversation)) as Asked[]
  }),
)
onDestroy(() => found.close())
const questions = $derived(
  (found.value ?? []).flatMap(({ ref, title, ids }) =>
    ids ? [{ name: ref.id, title: visibly(title), ...ids }] : [],
  ),
)

const place = untrack(() => ({ of: conversation.id, rank, seen: false }))
places.push(place)
const mine = places.at(-1) as typeof place
onDestroy(() => places.splice(places.indexOf(mine), 1))
const isFirst = $derived.by(() => {
  const all = places.filter((one) => one.of === mine.of && one.seen)
  return mine.seen && all.every((one) => one === mine || one.rank > mine.rank)
})

let box = $state<HTMLElement>()
function seen(element: HTMLElement) {
  const observer = new IntersectionObserver((entries) => {
    mine.seen = entries.at(-1)?.isIntersecting ?? false
  })
  observer.observe(element)
  return () => observer.disconnect()
}

/** It can appear under a finger that was about to press something in the tool. */
const steady = new Steady(
  () => String(Math.round(box?.getBoundingClientRect().bottom ?? 0)),
  () => false,
)
$effect(() => {
  // Also for another question, or the same one after the connection changed.
  const what = questions.map(({ content }) => content).join()
  if (what && isFirst) untrack(() => steady.touch())
})

$effect(() => {
  const isShown = isFirst && questions.length > 0
  untrack(() => onShows(isShown))
})
onDestroy(() => onShows(false))

/** Where there is little room, only the question and the buttons show, until it's pressed. */
const little = new MediaQuery('(width < 760px), (height < 560px)')
let unfolded = $state(false)

let busy = $state(false)
let problem = $state<string>()

async function allow(event: Event, name: string, content: string, always: boolean) {
  if (busy || !steady.allows(event)) return
  busy = true
  const done = await api.connections?.allowIds(name, content, always ? undefined : conversation.id)
  busy = false
  if (done?.result === 'done') {
    problem = undefined
    onAnswered()
  } else {
    problem = `That didn’t work. ${(done && 'reason' in done && done.reason) || 'Flab doesn’t answer.'}`
  }
}
</script>

<div bind:this={box} class="place" {@attach seen}>
  {#if isFirst}
    {#each questions as { name, title, content, count, servers, program } (name)}
      <section aria-label="Send ids to {title}?">
        <div role="status">
          {#if little.current}
            <button class="line" aria-expanded={unfolded} onclick={() => (unfolded = !unfolded)}>
              <strong>Show what this conversation started on {title}?</strong>
              <span class="quiet">{unfolded ? 'Less' : 'What goes there?'}</span>
            </button>
          {:else}
            <p><strong>Show what this conversation started on {title}?</strong></p>
          {/if}
          {#if !little.current || unfolded}
            <p>
              Flab then sends it the {count === 1 ? 'id of 1 task' : `ids of ${count} tasks`} started
              from here, and of later ones. Nothing else goes.
            </p>
            <p class="quiet">
              Its connector talks to {visibly(servers.join(', '))}.
              {#if program}It runs as a program, so it can pass them on elsewhere too.{/if}
              Until then the map leaves them out.
            </p>
          {/if}
        </div>
        <div class="buttons">
          <button
            class="main"
            aria-disabled={!steady.ready || busy}
            onclick={(event) => allow(event, name, content, false)}
          >
            Allow in this conversation
          </button>
          <button
            aria-disabled={!steady.ready || busy}
            onclick={(event) => allow(event, name, content, true)}
          >
            Always allow
          </button>
        </div>
      </section>
    {/each}
    {#if problem}<p class="problem" role="alert">{visibly(problem)}</p>{/if}
  {/if}
</div>

<style>
  .place {
    flex: none;
    max-height: 50%;
    overflow: auto;
  }

  section {
    display: grid;
    gap: 6px;
    padding: 8px var(--flab-space-frame);
    border-top: 1px solid var(--flab-line);
    font-size: var(--flab-type-size-small);
    overflow-wrap: anywhere;
  }

  p {
    margin: 0;
  }

  .quiet {
    color: var(--flab-text-quiet);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  button {
    min-height: 44px;
  }

  .line {
    width: 100%;
    padding: 0;
    background: none;
    text-align: start;
  }

  @media (width < 760px), (height < 560px) {
    section {
      gap: 2px;
      padding-block: 4px;
    }

    .buttons button {
      padding-inline: 12px;
    }
  }

  .problem {
    padding: 0 var(--flab-space-frame) 8px;
  }
</style>
