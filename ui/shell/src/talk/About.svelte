<script lang="ts">
import type { Conversation, Ref, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { modal } from '../hands.ts'
import { when } from '../shared.ts'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import { allowedOf } from './asks.ts'
import type { Talks } from './source.ts'
import type { Steady } from './steady.svelte.ts'
import { trustWords } from './your-editor.svelte.ts'

interface Props {
  api: FlabApi
  id: string
  talk: Conversation
  talks: Talks
  steady: Steady
  onForget(event: MouseEvent, answer: string): void
  onShow(thing: Ref): void
  onClose(): void
}

const { api, id, talk, talks, steady, onForget, onShow, onClose }: Props = $props()
let dialog = $state<HTMLDialogElement>()

let notLeft = $state<string>()
async function leave(event: MouseEvent) {
  if (!steady.allows(event)) return
  notLeft = undefined
  const result = await talks.change(talk.ref.id, { works_on: null })
  if (result.result !== 'done') notLeft = result.reason ?? 'Flab didn’t answer.'
}

/** The one that it works on, for its title. */
let item = $state.raw<Watched<Work>>()
const works = $derived(talk.work?.id)
$effect(() => {
  item = undefined
  const ref = works && untrack(() => talk.work)
  if (!ref) return
  const mine = untrack(() => watched(api, (reader) => reader.read(ref) as Promise<Work>))
  item = mine
  return () => mine.close()
})

/** What the copy had changed when it was removed. */
let kept = $state.raw<Watched<{ patch?: string }>>()
const diff = $derived(talk.kept_diff?.id)
$effect(() => {
  const ref = diff && untrack(() => talk.kept_diff)
  if (!ref) return
  const mine = untrack(() =>
    watched(api, (reader) => reader.read(ref) as Promise<{ patch?: string }>),
  )
  kept = mine
  return () => mine.close()
})

const place = $derived(talk.place)
const allowed = $derived(
  (talk.allowed ?? []).map((one) => ({ ...one, ...allowedOf(one.request, one.covers) })),
)
/** The titles of others in the same folder, which Flab can't keep apart. */
let others = $state.raw<string[]>([])
$effect(() => {
  others = []
  if (place?.type !== 'folder') return
  const { product, ref } = talk
  const where = place.flab ? talks.flabPlace() : product ? talks.where(product) : undefined
  if (!where) return
  const { id } = ref
  let isOver = false
  void where.then(
    ({ in_folder }) => {
      if (isOver) return
      others = in_folder.filter(({ ref }) => ref.id !== id).map(({ title }) => visibly(title))
    },
    () => {},
  )
  return () => {
    isOver = true
  }
})
</script>

<dialog
  bind:this={dialog}
  {@attach modal}
  aria-labelledby="{id}-title"
  onclose={onClose}
>
  <header>
    <h2 id="{id}-title" class="panel-title">About this conversation</h2>
    <button type="button" onclick={() => dialog?.close()}>Close</button>
  </header>
  <h4>Where it works</h4>
  {#if talk.copy_removed}
    <p>
      Its private copy was removed on {when(talk.copy_removed.at)}.
      {#if talk.copy_removed.files}
        What was changed in {talk.copy_removed.files}
        {talk.copy_removed.files === 1 ? 'file' : 'files'} is kept as a patch.
      {/if}
    </p>
    {#if kept?.value?.patch}
      <details>
        <summary>The patch</summary>
        <pre >{visibly(kept.value.patch)}</pre>
      </details>
    {/if}
  {:else if place?.type === 'copy'}
    <p>
      A private copy of {visibly(place.repository)}, from the commit
      {place.commit.slice(0, 7)}.
    </p>
    <p class="small quiet">{trustWords('copy')}</p>
    {#if place.taken?.length}
      <p>Not committed, and went along: {place.taken.map(visibly).join(', ')}.</p>
    {/if}
    {#if place.included?.length}
      <p>Ignored, and went along: {place.included.map(visibly).join(', ')}.</p>
    {/if}
    {#each talk.elsewhere ?? [] as other (other.folder)}
      <p>
        The engine also works in <code>{visibly(other.folder)}</code>. A branch that you leave doesn’t
        have what is there.
        {#if other.get}To get its commits: <code>{visibly(other.get)}</code>.{/if} Commit the rest
        there first.
      </p>
    {/each}
  {:else if place?.type === 'folder'}
    <p>
      {place.flab ? 'Your Flab repository' : 'Your own folder'}, {visibly(place.path)}.
      {#if place.changed?.length}
        When this began, {place.changed.length}
        {place.changed.length === 1 ? 'file wasn’t' : 'files weren’t'} committed.
      {/if}
    </p>
    {#if others.length > 0}
      <p>
        {others.length === 1 ? 'Another conversation works' : 'Other conversations work'} there too:
        {others.map((title) => `“${title}”`).join(', ')}.
      </p>
    {/if}
  {:else}
    <p>An empty folder that belongs to this conversation.</p>
    <p class="small quiet">{trustWords('empty')}</p>
  {/if}
  {#if allowed.length > 0}
    <h4 id="{id}-allowed">What you allowed for this conversation</h4>
    <ul aria-labelledby="{id}-allowed">
      {#each allowed as one (one.answer)}
        <li>
          <div>
            {#if one.allows}
              <p>{visibly(one.allows.rule)}</p>
              <p class="small quiet">First asked for:</p>
            {/if}
            {#each one.parts as { label, text }, index (index)}
              <span class="small quiet">{index === 0 ? one.verb : label}</span>
              <pre>{text}</pre>
            {/each}
            <p class="small quiet">
              Allowed {when(one.at)}.
              {one.uses === 1 ? 'Used once.' : `Used ${one.uses} times.`}
            </p>
          </div>
          <!-- It only takes a right away, so it never waits. -->
          <button onclick={(event) => onForget(event, one.answer)}>
            Ask me again
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if talk.work}
    {const work = $derived(talk.work as Ref)}
    <h4>What it works on</h4>
    <button type="button" class="pop-row" onclick={() => {
        dialog?.close()
        onShow(work)
      }}>
      <span>{item?.value ? visibly(item.value.title) : 'A work item'}<small>Open the work item</small></span>
    </button>
    <button type="button" class="pop-row" aria-disabled={!steady.ready} onclick={leave}>
      Not any more
    </button>
    {#if notLeft}<p class="attention" role="status">{visibly(notLeft)}</p>{/if}
  {/if}
</dialog>

<style>
  li > div {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
  }

  dialog {
    width: min(520px, 100vw - 24px);
    max-height: calc(100dvh - 24px);
    padding: 20px;
    overflow: auto;
    font-size: 13.5px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }

  h4 {
    margin: 14px 0 2px;
    color: var(--flab-text-quiet);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
  }

  p {
    overflow-wrap: anywhere;
  }

  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 0;
  }

  li > div {
    flex: 1;
  }

  li p {
    padding: 0;
  }

  li button {
    flex: none;
    min-height: 34px;
    padding: 0 12px;
    font-size: 13px;
  }

  pre {
    margin: 0;
    max-height: 30vh;
    overflow: auto;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  summary {
    min-height: 34px;
    line-height: 34px;
  }

  .pop-row {
    display: block;
    margin-top: 4px;
    padding: 8px 14px;
    text-align: left;
  }

  small {
    display: block;
    color: var(--flab-text-quiet);
    font-weight: 400;
  }

  code {
    font: var(--flab-type-size-code) var(--flab-type-code);
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }

  @media (pointer: coarse) {
    li button,
    summary {
      min-height: 44px;
      line-height: 44px;
    }
  }
</style>
