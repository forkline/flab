<script lang="ts">
/**
 * All that waits for the person, and what works, beside the one in the middle. Flab draws it itself,
 * as it does `Listed.svelte`, because what they did with each is no tool's business.
 */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { agoOf } from '@forkline/flab-tool/when'
import { onDestroy, type Snippet, untrack } from 'svelte'
import type { Attending, FlabApi } from '../api.ts'
import { visibly } from '../visibly.ts'
import { attending } from './attending.svelte.ts'
import { Queue, reasonWords, titleOf } from './queue.svelte.ts'
import type { TalkServices } from './services.ts'
import { settle } from './steady.svelte.ts'

interface Props {
  api: FlabApi
  attention: Attending
  services: TalkServices
  /** The address of the repository that the page is about. */
  repository: string | undefined
  /** The id of the one in the middle. */
  selected: string | undefined
  /** It is as high as what is in it, up to a limit. */
  flows: boolean
  /** What begins something new, where this is the head of the workspace. */
  head?: Snippet | undefined
  /** Where the queue stands, if nothing above says it. */
  stands?: string | undefined
  /** `null` is the form for a new one. */
  onChoose(conversation: Ref | null): void
  /** Goes to one that is shown elsewhere, beside what it makes. */
  onShow(conversation: Ref): void
  /** The first answers are there. */
  onRead(): void
  /** For the panel in the middle, which goes from one to the next. */
  onQueue?: ((queue: Queue | undefined) => void) | undefined
}

const {
  api,
  attention,
  services,
  repository,
  selected,
  flows,
  head,
  stands,
  onChoose,
  onShow,
  onRead,
  onQueue,
}: Props = $props()

const from = untrack(() => attending(api, attention, services))
const queue = new Queue({
  all: from,
  repository: () => repository,
  current: () => selected,
  choose: (ref) => onChoose(ref),
})
untrack(() => onQueue?.(queue))
onDestroy(() => onQueue?.(undefined))

$effect(() => {
  void [queue.current, queue.reason]
  untrack(() => queue.keep())
})
let hasBegun = false
$effect(() => {
  if (!queue.waiting && !from.unread) return
  untrack(() => {
    onRead()
    if (queue.waiting && !hasBegun) queue.begin()
    hasBegun = queue.waiting !== undefined
  })
})

interface Row {
  one: ConversationSummary
  words: string
  mark: string | undefined
  since: number
}

const timeOf = (text: string | undefined) => (text && Date.parse(text)) || 0
const marks = { pinned: 'new', asks: 'asks', stopped: 'stopped', back: 'back' }
const rows = $derived(
  new Map([
    ...(queue.waiting ?? []).map(({ one, reason, since }): [string, Row] => [
      one.ref.id,
      { one, words: reasonWords[reason], mark: marks[reason], since },
    ]),
    ...queue.atWork.map((one): [string, Row] => [
      one.ref.id,
      // The heading above them says that they work.
      { one, words: '', mark: 'works', since: timeOf(one.since ?? one.changed) },
    ]),
  ]),
)
const now = $derived({
  needs: (queue.waiting ?? []).map(({ one }) => one.ref.id),
  works: queue.atWork.map(({ ref }) => ref.id),
})

/** Somebody points at a row or has the keyboard there, so each stays where it is. */
let isAmong = $state(false)
let isIn = $state(false)
let held = $state.raw<{ needs: string[]; works: string[] }>()
$effect.pre(() => {
  const next = now
  if (!isAmong && !isIn) {
    held = undefined
    return
  }
  const before = untrack(() => held)
  if (!before) {
    held = next
    return
  }
  const added = next.needs.filter((id) => !before.needs.includes(id))
  const begun = next.works.filter((id) => ![...before.works, ...before.needs].includes(id))
  if (added.length + begun.length === 0) return
  held = { needs: [...before.needs, ...added], works: [...before.works, ...begun] }
})
/** What was there when it was held, for one that is gone since. */
const last = new Map<string, Row>()
function rowOf(id: string): Row[] {
  const row = rows.get(id)
  if (row) last.set(id, row)
  const old = row ?? last.get(id)
  if (!old) return []
  return [row ?? { ...old, words: 'Nothing waits in it now', mark: undefined }]
}
const shown = $derived.by(() => {
  const { needs, works } = held ?? now
  return {
    needs: needs.flatMap(rowOf),
    works: works.filter((id) => !needs.includes(id)).flatMap(rowOf),
  }
})

/** A row that came under a finger in the last moment isn't the one that it was for. */
let moved = 0
const order = $derived(JSON.stringify([shown.needs, shown.works].map((all) => all.map(({ one }) => one.ref.id))))
$effect(() => {
  void order
  moved = performance.now()
})

/** What came while the person was here. */
let said = $state('')
let known: Set<string> | undefined
$effect(() => {
  if (!queue.waiting) return
  const ids = new Set(now.needs)
  const isNew = (id: string) => known && !known.has(id) && id !== selected
  untrack(() => {
    const names = now.needs.filter(isNew).flatMap((id) => {
      const row = rows.get(id)
      return row ? [`“${titleOf(row.one)}”: ${row.words}.`] : []
    })
    if (names.length > 0) said = names.join(' ')
  })
  known = ids
})

function open(event: MouseEvent, { one }: Row) {
  if (event.detail > 0 && event.timeStamp < moved + settle) return
  if (one.makes) return onShow(one.ref)
  queue.show(one.ref)
}
</script>

{#snippet list(title: string, all: Row[])}
  <section>
    <h3>{title} <span>{all.length}</span></h3>
    {#if all.length > 0}
      <ul aria-label={title}>
        {#each all as row (row.one.ref.id)}
          {const isHere = $derived(row.one.ref.id === selected)}
          <li class={{ on: isHere }} data-mark={row.mark}>
            <button
              type="button"
              aria-current={isHere ? 'true' : undefined}
              title={titleOf(row.one)}
              onclick={(event) => open(event, row)}
            >
              <i></i>
              <strong>{titleOf(row.one)}</strong>
              <span class="about">
                {#if row.words}<small>{row.words}</small>{/if}
                <time>{agoOf(row.since, from.now)}</time>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['queued', { flows }]}
  onpointerenter={() => (isAmong = true)}
  onpointerleave={() => (isAmong = false)}
  onfocusin={() => (isIn = true)}
  onfocusout={({ currentTarget, relatedTarget }) => {
    isIn = relatedTarget instanceof Node && currentTarget.contains(relatedTarget)
  }}
>
  {#if stands !== undefined || head}
    <div class="top">
      <!-- The heading of the panel says it to a screen reader. -->
      <span class="name" aria-hidden="true">Queue</span>
      {#if stands}<span class="stands">{stands}</span>{/if}
      {@render head?.()}
    </div>
  {/if}
  {#if from.unread && !from.read}
    <p role="alert">The conversations can’t be read. {visibly(String(from.unread))}</p>
  {:else if from.problem}
    <p role="alert">
      Flab can’t read what you pinned, put off or were done with. {visibly(from.problem)}
    </p>
  {/if}
  {#if queue.waiting}
    {@render list('Needs you', shown.needs)}
    {#if shown.needs.length === 0}<p>Nothing right now.</p>{/if}
    {#if shown.works.length > 0}{@render list('At work', shown.works)}{/if}
  {/if}
  <p class="words" role="status">{said}</p>
</div>

<style>
  .queued {
    flex: 1;
    min-height: 0;
    padding: 12px 6px;
    overflow-x: hidden;
    overflow-y: auto;
    border-radius: var(--flab-shape-panel);
    color: var(--flab-text);
  }

  .flows {
    flex: none;
    max-height: 560px;
  }

  section + section,
  p + section {
    margin-top: 16px;
  }

  h3 {
    margin: 0;
    padding: 0 10px 4px;
    color: var(--flab-text-quiet);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.5;
  }

  h3 span {
    font-weight: 400;
    font-variant-numeric: tabular-nums;
  }

  p {
    margin: 0;
    padding: 2px 10px;
    color: var(--flab-text-quiet);
    font-size: 13px;
  }

  /* As high as the head of the conversation beside it, and it stays while the rows move. */
  .top {
    position: sticky;
    z-index: 1;
    top: -12px;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    margin: -12px -6px 10px;
    padding: 0 8px 0 16px;
    background: var(--flab-panel);
  }

  .name {
    flex: 1;
    font-size: 14px;
    font-weight: 600;
  }

  .stands {
    padding-right: 8px;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
  }

  .words {
    position: absolute;
    overflow: hidden;
    width: 1px;
    height: 1px;
    padding: 0;
    clip-path: inset(50%);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    border: 1px solid transparent;
    border-radius: var(--flab-shape-item);
  }

  li + li {
    margin-top: 2px;
  }

  li:hover {
    background: var(--flab-quiet);
  }

  .on,
  .on:hover {
    border-color: var(--flab-selected-text);
    background: var(--flab-selected-fill);
  }

  button {
    display: grid;
    grid-template-columns: 12px minmax(0, 1fr);
    align-items: start;
    gap: 0 8px;
    width: 100%;
    min-height: 44px;
    padding: 7px 9px;
    border: 0;
    border-radius: inherit;
    background: none;
    color: inherit;
    font-weight: 400;
    line-height: 1.5;
    text-align: left;
  }

  button:hover {
    box-shadow: none;
  }

  strong,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    unicode-bidi: isolate;
  }

  strong {
    font-weight: 450;
  }

  /* It can't go on without the person. */
  [data-mark='asks'] strong {
    font-weight: 600;
  }

  .about {
    display: flex;
    grid-column: 2;
    gap: 4px;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    line-height: 1.4;
  }

  small {
    font-size: inherit;
  }

  small + time::before {
    content: '·';
    margin-right: 4px;
  }

  time {
    font-variant-numeric: tabular-nums;
  }

  /* The words of the second line say the same. */
  i {
    width: 10px;
    height: 10px;
    margin-top: 6px;
    border-radius: 50%;
  }

  [data-mark='asks'] i {
    background: var(--flab-attention-text);
  }

  [data-mark='back'] i {
    background: var(--flab-good-text);
  }

  [data-mark='new'] i {
    background: var(--flab-selected-text);
  }

  [data-mark='stopped'] i {
    border-radius: 2px;
    background: var(--flab-bad-text);
  }

  [data-mark='works'] i {
    border: 2px solid var(--flab-line);
    border-top-color: var(--flab-selected-text);
    animation: turn 1s linear infinite;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    [data-mark='works'] i {
      animation: none;
    }
  }
</style>
