<script lang="ts">
import { type EvidenceRef, log, status, type View } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { Attachment } from 'svelte/attachments'
import { block } from './block.svelte.ts'
import { Live, Text } from './evidence.svelte.ts'
import { duration } from './format.ts'

/** The output of a check, or what an engine wrote. Read only once somebody opens it. */
interface Props {
  item: Extract<EvidenceRef, { type: 'check' | 'log' }>
  view: View
  /** Whether more may still arrive. */
  growing: boolean
  /** Where a press on an address in it leads. */
  onOpen: (address: string) => void
}

const { item, view, growing, onOpen }: Props = $props()

// What is going on now, and what went wrong, is open.
let open = $state(untrack(() => growing || (item.type === 'check' && item.status === 'failed')))
let text = $state.raw<Text>()
/** For what was growing when you looked. It stays, so that you keep your place. */
let live = $state.raw<Live>()

$effect(() => {
  // Again with each view, because there may be more by now.
  if (!open) return
  if (growing || untrack(() => live)) {
    const followed = untrack(() => live) ?? new Live(item)
    live = followed
    // The view is read here, so that each new one reads what is new.
    void followed.read(view)
    return
  }
  if (untrack(() => text?.isFor(item))) return
  let outdated = false
  void new Text(item).read(view).then((read) => {
    if (!outdated) text = read
  })
  return () => {
    outdated = true
  }
})

/** A log that only gets what is new, so that it keeps your place. */
function followed(from: Live): Attachment {
  return (place) => {
    // Nothing here may be read by the attachment itself. It would be made again when that changes,
    // and you would lose your place.
    const made = untrack(() => log(place, { label: `Output of ${item.name}`, onLink: onOpen }))
    let added = 0
    let restarts = 0
    $effect(() => made.change({ empty: growing ? 'Nothing so far.' : 'It wrote nothing.', ended: !growing }))
    $effect(() => {
      if (from.parts === 0) return
      const { pieces, dropped } = from.newest
      if (restarts !== from.newest.restarts) {
        restarts = from.newest.restarts
        added = 0
      }
      if (added === 0) {
        made.change({ startsInside: from.newest.isCut || dropped > 0 })
        made.show('')
      }
      for (let at = Math.max(added, dropped); at < dropped + pieces.length; at++) {
        made.add(pieces[at - dropped] as string)
      }
      added = dropped + pieces.length
    })
    return () => made.remove()
  }
}

/** A log of what was there when it was read. */
function read(from: Text): Attachment {
  return (place) => {
    const made = untrack(() =>
      log(place, { label: `Output of ${item.name}`, empty: 'It wrote nothing.', onLink: onOpen }),
    )
    $effect(() => {
      made.change({ ended: from.next === undefined })
      made.show(from.pieces.join(''))
    })
    return () => made.remove()
  }
}
</script>

<details bind:open>
  <summary>
    {item.type === 'check' ? item.name : 'What the engine reported'}
    {#if item.type === 'check'}
      <span {@attach block(status, () => (growing && item.status === 'unknown' ? 'running' : item.status))}></span>
      {#if item.seconds !== undefined}
        <span class="small quiet">{duration(item.seconds)}</span>
      {/if}
    {/if}
  </summary>
  {#if live}
    {#if live.problem}
      <p class="small" role="alert">This can’t be read. {live.problem}</p>
    {/if}
    {#if live.parts > 0 && live.newest.isCut}
      <p class="small quiet">It is very long, so only the newest part is here.</p>
    {/if}
    <div class="log" {@attach followed(live)}></div>
  {:else if text?.problem}
    <p class="small" role="alert">This can’t be read. {text.problem}</p>
  {:else if text}
    <div class="log" {@attach read(text)}></div>
    {#if text.next !== undefined}
      <button onclick={() => text?.read(view)}>Read more</button>
    {/if}
  {/if}
</details>

<style>
  summary {
    min-height: 44px;
    line-height: 44px;
  }

  details[open] {
    width: 100%;
  }

  .log {
    display: flex;
    flex-direction: column;
    max-height: 220px;
    margin-bottom: 10px;
  }
</style>
