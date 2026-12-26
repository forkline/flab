/**
 * Does it at once, and then at most once in `pause` milliseconds: what asks for it meanwhile is one
 * more time at the end of the pause, with what asked last.
 */
export function gathered<T>(pause: number, work: (last: T) => Promise<void>) {
  let timer: ReturnType<typeof setTimeout> | undefined
  let last: T
  let done = Number.NEGATIVE_INFINITY
  return {
    ask(value: T) {
      last = value
      timer ??= setTimeout(
        () => {
          timer = undefined
          done = performance.now()
          void work(last)
        },
        Math.max(0, done + pause - performance.now()),
      )
    },
    /** What was asked for isn't wanted any more. */
    stop() {
      clearTimeout(timer)
      timer = undefined
      done = Number.NEGATIVE_INFINITY
    },
  }
}
