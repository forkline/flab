/** What the page finds out about a removal that goes on, or whose answer got lost. */

import { expect, test } from '@playwright/test'
import { becameOf } from '../shell/src/talk/removing.ts'
import type { Removal, Talks } from '../shell/src/talk/source.ts'

/** Lets the time pass at once, one wait after the other. */
async function atOnce<T>(does: () => Promise<T>): Promise<{ value: T; time: number }> {
  const real = { setTimeout, clearTimeout, now: performance.now }
  const waits = new Map<number, { at: number; does: () => void }>()
  let [now, count] = [0, 0]
  const fake = {
    setTimeout: (does: () => void, time = 0) => {
      waits.set(++count, { at: now + time, does })
      return count
    },
    clearTimeout: (id: number) => waits.delete(id),
  }
  Object.assign(globalThis, fake)
  performance.now = () => now
  try {
    let isOver = false
    const value = does().finally(() => {
      isOver = true
    })
    while (!isOver) {
      await new Promise((goOn) => setImmediate(goOn))
      const [next] = [...waits].sort(([, one], [, other]) => one.at - other.at)
      if (isOver || !next) continue
      waits.delete(next[0])
      now = next[1].at
      next[1].does()
    }
    return { value: await value, time: now }
  } finally {
    const { now: realNow, ...timers } = real
    Object.assign(globalThis, timers)
    performance.now = realNow
  }
}

const isGoing: Removal = { done: false, going_on: true }
const isOpen: Removal = { done: false }
const isDone: Removal = { done: true, left: [] }

/** What each look at the conversation says, and the last one from then on. */
async function follow(...says: (Removal | undefined | 'never answers')[]) {
  let looks = 0
  const talks = {
    copyRemoval: () => {
      const answer = says[Math.min(looks++, says.length - 1)]
      return answer === 'never answers' ? new Promise(() => {}) : Promise.resolve(answer)
    },
  } as unknown as Talks
  const { value, time } = await atOnce(() => becameOf(talks, 'one', 'remove-copy', () => false))
  return { value, time, looks }
}

test('a copy that is still going at the end is said to be going', async () => {
  const { value, time } = await follow(isGoing)
  expect(value).toEqual(isGoing)
  expect(time).toBe(600_000)
})

test('when Flab can’t be reached at the end, what it said before is no answer', async () => {
  const { value } = await follow(isGoing, isGoing, undefined)
  expect(value).toBeUndefined()
})

test('that nothing was decided is believed at the second look, and not at the first', async () => {
  expect(await follow(isOpen, isOpen)).toEqual({ value: isOpen, time: 4_000, looks: 2 })
  // Flab was still looking at a large copy when the connection got lost.
  expect(await follow(isOpen, isGoing, isDone)).toEqual({ value: isDone, time: 6_000, looks: 3 })
  // Two in a row, and nothing between them.
  expect((await follow(isOpen, undefined, isOpen, isDone)).value).toEqual(isDone)
})

test('a look that is never answered is given up after ten seconds', async () => {
  const found = await follow('never answers', isDone)
  expect(found).toEqual({ value: isDone, time: 14_000, looks: 2 })
})
