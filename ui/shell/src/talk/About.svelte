<script lang="ts">
import type { Conversation, Ref, Work } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi } from '../api.ts'
import { when } from '../shared.ts'
import { visibly } from '../visibly.ts'
import { type Watched, watched } from '../watched.svelte.ts'
import { allowedOf } from './asks.ts'
import type { How, Talks } from './source.ts'
import type { Steady } from './steady.svelte.ts'

interface Props {
  api: FlabApi
  id: string
  talk: Conversation
  talks: Talks
  steady: Steady
  onForget(event: MouseEvent, answer: string): void
  onShow(thing: Ref): void
  /** Opens the form that puts it on a work item. */
  onWorkOn(): void
  /** Opens all conversations, with what would be lost of this one if `how` is given. */
  onFind(how?: How): void
}

const { api, id, talk, talks, steady, onForget, onShow, onWorkOn, onFind }: Props = $props()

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

<section aria-labelledby="{id}-title">
  <h3 id="{id}-title">Place and permissions</h3>
  <p>
    {#if !talk.work}
      It works on no work item.
    {:else if item?.value}
      It works on “{visibly(item.value.title)}”.
    {:else}
      It works on a work item.
    {/if}
  </p>
  <!-- The first one stays in its place, whatever the press before it did. -->
  <p class="ways">
    {#if !talk.closing}
      <button type="button" class="small" onclick={onWorkOn}>
        {talk.work ? 'Another work item…' : 'Put it on a work item…'}
      </button>
    {/if}
    {#if talk.work}
      {const work = $derived(talk.work as Ref)}
      <button type="button" class="small" onclick={() => onShow(work)}>Open the work item</button>
      <button type="button" class="small" aria-disabled={!steady.ready} onclick={leave}>
        Not any more
      </button>
    {/if}
  </p>
  {#if notLeft}<p class="attention" role="status">{visibly(notLeft)}</p>{/if}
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
        <pre class="patch">{visibly(kept.value.patch)}</pre>
      </details>
    {/if}
  {:else if place?.type === 'copy'}
    <p>
      A private copy of {visibly(place.repository)}, from the commit
      {place.commit.slice(0, 7)}. Your own files stay as they are.
    </p>
    {#if place.taken?.length}
      <p>These went along although they weren’t committed: {place.taken.map(visibly).join(', ')}.</p>
    {/if}
    {#if place.included?.length}
      <p>These ignored files went along: {place.included.map(visibly).join(', ')}.</p>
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
      {place.flab ? 'Your Flab repository' : 'Your own folder'}, {visibly(place.path)}. Flab made no
      copy and can’t take anything back. It can’t tell your changes from those of the engine.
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
  {/if}
  {#if !talk.closing}
    <p class="quiet">
      The engine decides what it asks you before it does something. OpenCode asks about very little
      unless you set it up.
    </p>
  {/if}
  <h4 id="{id}-allowed">What may happen again without a question</h4>
  {#if allowed.length === 0}
    <p class="quiet">Nothing. What you allow in this conversation is listed here.</p>
  {:else}
    <ul class="flab-aligned" aria-labelledby="{id}-allowed">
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
          <button class="flab-act" onclick={(event) => onForget(event, one.answer)}>
            Ask me again
          </button>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="ways">
    <button class="small" onclick={() => onFind()}>Search all</button>
    {#if talk.copy}
      <button class="small" onclick={() => onFind('remove-copy')}>Remove the copy…</button>
    {/if}
    <button class="small" onclick={() => onFind('delete')}>Delete…</button>
  </p>
</section>

<style>
  section,
  ul,
  li > div {
    display: grid;
    gap: 6px;
    min-width: 0;
  }

  h3,
  h4 {
    margin: 0;
    font: inherit;
    font-weight: 650;
  }

  h4 {
    margin-top: 6px;
  }

  p {
    overflow-wrap: anywhere;
  }

  li {
    padding: 8px 10px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
  }

  li button {
    flex: none;
  }

  pre {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .ways {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 6px;
  }

  summary {
    min-height: 44px;
    line-height: 44px;
  }

  .patch {
    max-height: 30vh;
    overflow: auto;
  }

  [aria-disabled='true'] {
    opacity: 0.6;
  }
</style>
