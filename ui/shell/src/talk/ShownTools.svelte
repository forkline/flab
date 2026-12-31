<script lang="ts">
/**
 * The tools that the agent of this conversation made and that wait for the person. The newest one
 * opens here by itself, as a preview, which can do nothing outside of itself. See decision 0015.
 */
import type { Conversation } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import type { FlabApi, LocalTool, Preview } from '../api.ts'
import Icon from '../Icon.svelte'
import { keepNext, type ShownTool, waitingTools } from '../made-in-talk.ts'
import { takesBack } from '../made-yes.svelte.ts'
import OpenPreview from '../OpenPreview.svelte'
import Rights from '../Rights.svelte'
import { inWords, newRights, rightsNow } from '../rights.ts'
import { quoted, visibly } from '../visibly.ts'
import type { TalkServices } from './services.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  api: FlabApi
  services: TalkServices
  talk: Conversation
  steady: Steady
  /** Flab asks with which data a preview opens. */
  onAsks(isAsking: boolean): void
}

const { api, services, talk, steady, onAsks }: Props = $props()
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

/** A question takes the place of the cards, while a tool can still be building. */
let isGone = false
onDestroy(() => {
  isGone = true
})

/**
 * The card says something else then, and can bring a button, so everything waits again. A change of
 * size alone would tell too late, or not at all. Where no card is, nothing changes.
 */
function say(key: string, answer: Preview | string) {
  if (isGone) return
  steady.touch()
  built = { ...built, [key]: answer }
}

const savedOf = (name: string) =>
  services.tools.find((tool) => tool.name === `local/${name}`) as LocalTool | undefined

const cards = $derived(
  shown.map((tool) => {
    const answer = built[keyOf(tool)]
    const made = typeof answer === 'object' ? answer.tool : null
    const saved = tool.new ? undefined : savedOf(tool.name)
    const fresh = made && !tool.new ? newRights(made, rightsNow(saved, adds), adds) : undefined
    return { tool, title: visibly(tool.title), answer, made, fresh }
  }),
)

const whyNot = (answer: Preview | string) =>
  visibly(typeof answer === 'string' ? answer : answer.mistakes.map(({ message }) => message).join(' '))

/**
 * Whether the conversation is on the screen. In a workspace that nobody looks at, and while the same
 * tool has its own page in front, no preview runs.
 */
let isSeen = $state(false)
function seen(place: HTMLElement) {
  const look = () => {
    isSeen = place.checkVisibility()
  }
  const observer = new ResizeObserver(look)
  observer.observe(place)
  look()
  return () => observer.disconnect()
}

function open(event: Event, { name }: ShownTool) {
  if (steady.allows(event)) services.lookAtMade(id, name)
}

function keep(event: Event, { name, revision }: ShownTool) {
  if (!steady.allows(event)) return
  keepNext(id, name, revision)
  services.lookAtMade(id, name)
}

let problem = $state('')
async function putAway(event: Event, { name, revision }: ShownTool) {
  if (!steady.allows(event)) return
  const answer = await api.talks.putAway(id, name, revision)
  problem = answer.result === 'done' ? '' : (answer.reason ?? 'Flab didn’t answer.')
}
</script>

{#each cards as { tool, title, answer, made, fresh }, index (tool.name)}
  <section aria-label={`Preview of ${quoted(title)}`} {@attach seen}>
    {#snippet larger()}
      <!-- Not before Flab has answered: what it says then moves this up, over the preview. -->
      <button
        class="close"
        title="Open it large"
        aria-label={`Open ${quoted(title)} large`}
        aria-disabled={!steady.ready || answer === undefined}
        onclick={(event) => answer !== undefined && open(event, tool)}
      >
        <Icon path="M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6" />
      </button>
    {/snippet}
    {#if index > 0}
      <!-- One is enough to look at in here, and to run. -->
      <h3>{title}</h3>
    {:else}
      <OpenPreview
        {...services.preview}
        {api}
        {adds}
        of={id}
        tool={isSeen ? (made ?? undefined) : undefined}
        {title}
        waits={answer === undefined || made ? 'Flab is building it.' : whyNot(answer)}
        said={`A preview of ${quoted(title)} is open below the conversation, with your real data.`}
        tag="Preview, not kept"
        small
        extra={larger}
        isNew={tool.new}
        onLarge={() => services.lookAtMade(id, tool.name)}
        {steady}
        {onAsks}
      />
    {/if}
    <div class="buttons">
      {#if index > 0}
        <button aria-disabled={!steady.ready} onclick={(event) => open(event, tool)}>
          Show the preview
        </button>
      {:else}
        <button
          class="main"
          aria-disabled={!steady.ready || !made}
          onclick={(event) => made && keep(event, tool)}
        >
          Keep it…
        </button>
      {/if}
      <button aria-disabled={!steady.ready} onclick={(event) => putAway(event, tool)}>
        Put it away
      </button>
      {#if made && index === 0}
        <div class="may small"><Rights rights={rightsNow(made, adds)} {fresh} onWithdraw={takesBack(api, made)} /></div>
      {/if}
    </div>
    {#if made && index === 0}
      <p class="small">
        <strong>{tool.new ? 'New tool.' : 'A change of your tool.'}</strong>
        {inWords(made, adds)}
      </p>
    {/if}
  </section>
{/each}
{#if problem}<p class="small" role="alert">{visibly(problem)}</p>{/if}

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  h3 {
    margin: 0;
    font-size: 1em;
    font-weight: 600;
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    align-items: start;
    gap: 8px;
  }

  .close {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    padding: 0;
    background: none;
    color: var(--flab-text-quiet);
  }

  .may {
    flex: 1 1 auto;
    min-width: 0;
    padding-left: 6px;
  }

  .main {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .buttons [aria-disabled='true'] {
    background: var(--flab-quiet);
    color: var(--flab-text-quiet);
  }
</style>
