/**
 * A panel that takes room only when it has something to say: what starts by itself in Runs, and the
 * conversations, the work items and the notes of products in Work. Its workspace says so with
 * `when_empty`, and without something to say it is opened from Commands.
 */
import type { AutomationSource } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { FlabApi, Reader } from './api.ts'
import type { Board } from './board.svelte.ts'
import { watched } from './watched.svelte.ts'

const hasSomething = ({ automations, problem, notes, state }: AutomationSource) =>
  !!automations?.length ||
  !!problem ||
  !!notes?.length ||
  state === 'asks' ||
  state === 'failed' ||
  state === 'broken'

/** For each tool that can stay out while empty, whether it has something to show. */
const asks: Record<string, (reader: Reader) => Promise<boolean>> = {
  'flab/automations': (reader) =>
    reader
      .list('flab/automation', null)
      .then((sources) => (sources as AutomationSource[]).some(hasSomething)),
  'flab/conversations': (reader) =>
    reader.list('flab/conversation', null).then((talks) => talks.length > 0),
  'flab/notes': (reader) => reader.list('flab/note', null).then((notes) => notes.length > 0),
  'flab/work-list': (reader) => reader.list('flab/work', null).then((work) => work.length > 0),
}

/**
 * Nearly everybody has conversations. So their list is there from the start if it was the last time,
 * and what stands beside it doesn't move once they are read.
 */
const expected = 'flab/conversations'
const place = 'has conversations'

/**
 * Puts these panels on the board that is on the screen while they have something to show, and takes
 * them off again. Nothing is asked while no such panel is wanted there. A panel doesn't come or go
 * while a pointer is over its column, and not while that has the keyboard.
 */
export function latePanels(api: FlabApi, shown: () => Board | undefined) {
  for (const [tool, has] of Object.entries(asks)) {
    const found = watched(api, has, () => shown()?.has(tool) ?? false)
    const isExpected = tool === expected && localStorage.getItem(place) !== null
    const wanted = $derived(found.value ?? (isExpected || undefined))
    $effect(() => {
      if (tool !== expected || found.value === undefined) return
      if (found.value) localStorage.setItem(place, 'yes')
      else localStorage.removeItem(place)
    })
    let since = 0
    $effect(() => {
      shown()
      since = performance.now()
    })
    $effect(() => {
      const board = shown()
      const want = wanted
      if (!board || want === undefined || !board.has(tool)) return
      let retry: ReturnType<typeof setTimeout> | undefined
      const settle = () => {
        const there = board.lateSlot(tool)
        if (want === (there !== undefined)) return board.fill(tool, want)
        if (moves(board, tool, since)) retry = setTimeout(settle, 250)
        else board.fill(tool, want)
      }
      // It reads the panels, and runs again only when what is wanted changes.
      untrack(settle)
      return () => clearTimeout(retry)
    })
  }
}

/** Whether a person is at the column that the panel is in, or would come into. */
function moves(board: Board, tool: string, since: number) {
  if (performance.now() - since < 1_000 || !matchMedia('(hover: hover)').matches) return false
  return board.neighbours(tool).some(({ id }) => {
    const panel = document.getElementById(`slot-${id}`)
    return panel?.matches(':hover') || panel?.contains(document.activeElement)
  })
}
