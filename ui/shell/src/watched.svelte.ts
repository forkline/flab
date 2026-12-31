import type { Connection, FlabApi, Reader } from './api.ts'

export interface Watched<T> {
  /** What was read last. It stays when Flab doesn't answer any more. */
  readonly value: T | undefined
  /** Why there is nothing newer. */
  readonly problem: unknown
  /** For what is only on the page for a while. */
  close(): void
}

/** Something that the shell itself shows, read again whenever it changes. */
export function watched<T>(
  api: FlabApi,
  read: (reader: Reader) => Promise<T>,
  isSeen?: () => boolean,
): Watched<T> {
  let value = $state.raw<T>()
  let problem = $state.raw<unknown>()
  let turn = 0
  let reader: Reader | undefined

  function run() {
    const mine = ++turn
    reader = api.reader('flab', run, isSeen)
    read(reader).then(
      (result) => {
        if (mine !== turn) return
        value = result
        problem = undefined
      },
      (error) => {
        if (mine === turn) problem = error
      },
    )
  }
  run()

  return {
    get value() {
      return value
    },
    get problem() {
      return problem
    },
    close() {
      turn++
      reader?.close()
    },
  }
}

export function connectionOf(api: FlabApi) {
  let now = $state<Connection>('connecting')
  api.onConnection((next) => {
    now = next
  })
  return {
    get now() {
      return now
    },
  }
}
