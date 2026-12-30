<script lang="ts">
/**
 * The tools that the agent of this conversation made and that wait for the person. Nothing of them
 * runs here: this says what each may do, and leads to its preview. See decision 0015.
 */
import type { Conversation } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi, LocalTool, Preview } from '../api.ts'
import { noteSeen, type ShownTool, seenOf, waitingTools } from '../made-in-talk.ts'
import { newRights, rightsNow } from '../rights.ts'
import { visibly } from '../visibly.ts'
import type { TalkServices } from './services.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  api: FlabApi
  services: TalkServices
  talk: Conversation
  steady: Steady
}

const { api, services, talk, steady }: Props = $props()
const id = $derived(talk.ref.id)
const shown = $derived(waitingTools(talk))
const adds = $derived(services.adds)

/** By the name and the revision. Building one says what it may do. */
let built = $state.raw<Record<string, Preview | string>>({})
const keyOf = ({ name, revision }: ShownTool) => `${name} ${revision}`
$effect(() => {
  for (const tool of shown) {
    const key = keyOf(tool)
    if (untrack(() => built[key]) !== undefined || !api.edits) continue
    const from = { conversation: { id, revision: tool.revision } }
    api.edits.previewOf(tool.name, from).then(
      (answer) => say(key, answer),
      (error) => say(key, String(error)),
    )
  }
})

/**
 * The card says something else then, and can bring a button, so everything waits again. A change of
 * size alone would tell too late, or not at all.
 */
function say(key: string, answer: Preview | string) {
  steady.touch()
  built = { ...built, [key]: answer }
}

const savedOf = (name: string) =>
  services.tools.find((tool) => tool.name === `local/${name}`) as LocalTool | undefined

function rightsOf(tool: ShownTool, made: LocalTool) {
  const known = [...rightsNow(tool.new ? undefined : savedOf(tool.name), adds)]
  return newRights(made, [...known, ...seenOf(id, tool.name)], adds)
}

const cards = $derived(
  shown.map((tool) => {
    const answer = built[keyOf(tool)]
    const made = typeof answer === 'object' ? answer.tool : null
    return { tool, answer, made, rights: made ? rightsOf(tool, made) : [] }
  }),
)

function look(event: Event, tool: ShownTool, made: LocalTool | null) {
  if (!steady.allows(event)) return
  if (made) noteSeen(id, tool.name, rightsNow(made, adds))
  services.lookAtMade(id, tool.name)
}

let problem = $state('')
async function putAway(event: Event, { name, revision }: ShownTool) {
  if (!steady.allows(event)) return
  const answer = await api.talks.putAway(id, name, revision)
  problem = answer.result === 'done' ? '' : (answer.reason ?? 'Flab didn’t answer.')
}
</script>

{#each cards as { tool, answer, made, rights } (tool.name)}
  <section aria-labelledby="{id}-{tool.name}">
    <h3 id="{id}-{tool.name}">“{visibly(tool.title)}” is ready to look at</h3>
    {#if answer === undefined}
      <p class="small quiet" role="status">Flab is building it.</p>
    {:else if !made}
      <p class="small" role="alert">
        {typeof answer === 'string'
          ? visibly(answer)
          : visibly(answer.mistakes.map(({ message }) => message).join(' '))}
      </p>
    {:else if rights.length > 0}
      <p class="small">{tool.new ? 'It may:' : 'It’s a change of your tool. New is that it may:'}</p>
      <ul class="small">
        {#each rights as { key, words, exactly } (key)}
          <li>{words}{#if exactly}<pre>{exactly}</pre>{/if}</li>
        {/each}
      </ul>
    {:else}
      <p class="small">
        {tool.new ? 'It isn’t in your tools yet.' : 'It’s a change of your tool, and may do nothing new.'}
      </p>
    {/if}
    <div class="buttons">
      {#if made}
        <button class="main" aria-disabled={!steady.ready} onclick={(event) => look(event, tool, made)}>
          Show the preview
        </button>
      {/if}
      <button aria-disabled={!steady.ready} onclick={(event) => putAway(event, tool)}>
        Put it away
      </button>
    </div>
  </section>
{/each}
{#if problem}<p class="small" role="alert">{visibly(problem)}</p>{/if}

<style>
  section {
    display: grid;
    gap: 6px;
    min-width: 0;
    padding: 10px 12px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    overflow-wrap: anywhere;
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
  }

  /* Side by side, so that the button is in sight below them in a low window. */
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0 14px;
    list-style: disc inside;
  }

  pre {
    margin: 4px 0 0;
    padding: 6px 10px;
    border-radius: var(--flab-shape-item);
    background: var(--flab-code);
    font: var(--flab-type-size-code) / 1.5 var(--flab-type-code);
    white-space: pre-wrap;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>
