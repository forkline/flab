<script lang="ts">
/**
 * How much room the private copies of what somebody is done with take, and one press that removes
 * those in which nothing is that isn't anywhere else. Nothing goes by itself, and nothing by its age.
 */
import type { ConversationSummary } from '@forkline/flab-tool'
import { onDestroy, untrack } from 'svelte'
import { SvelteMap } from 'svelte/reactivity'
import { visibly } from '../visibly.ts'
import { type CopyWords, copyWords } from './listed.ts'
import { becameOf, lookAt } from './removing.ts'
import type { Removal, Talks } from './source.ts'
import { sizeOf } from './words.ts'

const {
  of,
  isOpen,
  talks,
  titleOf,
}: {
  /** Those with a private copy. */
  of: ConversationSummary[]
  isOpen: boolean
  talks: Talks
  titleOf: (one: ConversationSummary) => string
} = $props()

interface Fact {
  /** What the conversation was when Flab looked. */
  mark: number | undefined
  /** Missing if Flab didn't say what would be lost. */
  known?: { sure: string; size: number; words: CopyWords } | undefined
}
const facts = new SvelteMap<string, Fact>()
const isSame = (one: ConversationSummary) =>
  facts.has(one.ref.id) && facts.get(one.ref.id)?.mark === one.mark
const copies = $derived(
  of.map((one) => ({ one, known: isSame(one) ? facts.get(one.ref.id)?.known : undefined })),
)
const isLookedAt = $derived(of.every(isSame))
/** Nothing is in it that isn't anywhere else. */
const free = $derived(
  copies.filter(({ known }) => known && !known.words.unsure && !known.words.kept && !known.words.lost),
)
const sum = (all: typeof copies) => all.reduce((size, { known }) => size + (known?.size ?? 0), 0)
const others = $derived(copies.length - free.length)

let isOver = false
onDestroy(() => {
  isOver = true
})

let isLooking = false
/** One after the other, because each asks Git. */
async function look() {
  if (isLooking) return
  isLooking = true
  try {
    for (;;) {
      const one = untrack(() => (isOpen && !isOver ? of.find((one) => !isSame(one)) : undefined))
      if (!one) return
      const outcome = await talks.remove(one.ref.id, 'remove-copy')
      const found = outcome.result === 'done' ? outcome.value : undefined
      facts.set(one.ref.id, { mark: one.mark, known: knownOf(found) })
    }
  } finally {
    isLooking = false
  }
}
const knownOf = (found?: Removal) =>
  found?.sure && found.loses
    ? { sure: found.sure, size: found.loses.size, words: copyWords(found.loses) }
    : undefined
$effect(() => {
  if (isOpen && !isLookedAt) void look()
})

let isFreeing = $state(false)
let freed = $state(0)
/** What isn't as somebody expects it after the press, for each. */
const told = new SvelteMap<string, string>()

async function removeThem() {
  if (isFreeing) return
  isFreeing = true
  freed = 0
  told.clear()
  try {
    for (const { one, known } of free) {
      // Somebody took it back from "Done", or something came since.
      const isStill = of.some(({ ref, mark }) => ref.id === one.ref.id && mark === one.mark)
      if (isOver) return
      if (known && isStill) await removeOne(one, known)
    }
  } finally {
    isFreeing = false
  }
}

async function removeOne(one: ConversationSummary, { sure, size }: NonNullable<Fact['known']>) {
  const { id } = one.ref
  const say = (words: string) => told.set(id, `“${titleOf(one)}”: ${words}`)
  const ended = (removal: Removal) => {
    const problem = problemOf(removal)
    if (problem) return say(problem)
    told.delete(id)
    freed += size
  }
  const outcome = await talks.remove(id, 'remove-copy', sure)
  if (outcome.result === 'refused') return say(notRemoved(outcome.reason))
  if (outcome.result === 'done' && !outcome.value.going_on) {
    if (!outcome.value.loses) return ended(outcome.value)
    facts.set(id, { mark: one.mark, known: knownOf(outcome.value) })
    return say('Something changed in its private copy, so it wasn’t removed.')
  }
  // It can have failed after it was decided, also half way. Flab tries that again by itself, after
  // longer and longer pauses, so nobody asks for it here.
  if (outcome.result === 'unknown' && outcome.reason) {
    const now = await lookAt(talks, id)
    const why = visibly(outcome.reason)
    if (!now) return say(`It isn’t known if its private copy was removed. ${why}`)
    if (now.going_on)
      return say(`Its private copy isn’t all removed. Flab tries again later. ${why}`)
    return now.done ? ended(now) : say(notRemoved(outcome.reason))
  }
  say(
    outcome.result === 'done'
      ? 'Flab goes on removing its private copy.'
      : 'Flab didn’t answer, so it isn’t known yet if its private copy was removed.',
  )
  // The others don't wait for it, and it is never asked for again.
  void becameOf(talks, id, 'remove-copy', () => isOver).then((became) => {
    if (isOver) return
    if (!became) say('It still isn’t known if its private copy was removed. Look at it again later.')
    else if ('refused' in became) say(notRemoved(became.refused))
    else if (became.going_on) say('Its private copy still isn’t all removed. Flab goes on trying.')
    else ended(became)
  })
}

const notRemoved = (why = '') => `Its private copy wasn’t removed. ${visibly(why)}`.trimEnd()

function problemOf({ done, left = [] }: Removal) {
  if (left.length > 0) {
    const some = left.slice(0, 3).map(({ path, why }) => `${visibly(path)} (${visibly(why)})`)
    const rest = left.length > 3 ? ` and ${left.length - 3} more` : ''
    return `Not all of its private copy could be removed. Still there: ${some.join(', ')}${rest}.`
  }
  return done ? undefined : notRemoved()
}
</script>

<div class="copies" role="status">
  {#if isOpen && copies.length > 0}
    <p>
      {#if isFreeing}
        Removing private copies…
      {:else if isLookedAt}
        Private copies take {sizeOf(sum(copies))}.
        {#if others > 0 && free.length === 0}
          {others === 1 ? 'It has' : 'Each has'} something in it that is only there.
        {/if}
      {:else}
        Private copies…
      {/if}
      {#if isLookedAt && free.length > 0 && !isFreeing}
        <button
          type="button"
          title={[
            'You can still read these conversations, and not go on with them.',
            others > 0 && `${others} with something that is only there ${others === 1 ? 'stays' : 'stay'}.`,
          ]
            .filter(Boolean)
            .join('\n')}
          onclick={removeThem}>Free {sizeOf(sum(free))}</button
        >
      {/if}
    </p>
  {/if}
  {#if freed > 0 && !isFreeing}<p>{sizeOf(freed)} freed.</p>{/if}
  {#each told as [id, words] (id)}<p>{words}</p>{/each}
  {#if (freed > 0 || told.size > 0) && !isFreeing}
    <button
      type="button"
      onclick={() => {
        freed = 0
        told.clear()
      }}>Hide</button
    >
  {/if}
</div>

<style>
  .copies {
    padding: 0 6px;
    color: var(--flab-text-quiet);
    font-size: 12.5px;
    line-height: 1.5;
    overflow-wrap: anywhere;
  }

  p {
    min-height: 28px;
    margin: 0;
    align-content: center;
  }

  button {
    min-height: 28px;
    margin-left: -2px;
    padding: 0 8px;
    border: 0;
    border-radius: 7px;
    background: var(--flab-quiet);
    color: var(--flab-text);
    font: inherit;
    font-weight: 500;
    cursor: pointer;
  }

  button:hover {
    background: var(--flab-hover, var(--flab-selected-fill));
  }

  button:focus-visible {
    outline: 2px solid var(--flab-focus, currentColor);
    outline-offset: 1px;
  }

  @media (pointer: coarse) {
    button {
      min-height: 44px;
    }
  }
</style>
