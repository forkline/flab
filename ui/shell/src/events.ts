import type { Ref } from '@forkline/flab-tool'
import type { Connection, Listener } from './api.ts'

/** One event of the core's stream. */
export interface CoreEvent {
  type: string
  /** Empty for one that nobody has to hear, such as that a conversation grew. */
  cursor: string
  data: string
}

/** Between two tries, in milliseconds. The last one stays, so it is what a long absence costs. */
const waits = [250, 500, 1_000, 2_000, 2_000, 2_000, 4_000, 8_000, 15_000]
/** The core says something at least every 15 seconds, so this much silence means it's gone. */
const longestSilence = 40_000

type Message =
  | { type: 'hello' }
  | { type: 'connection'; now: Connection; cursor: string | undefined }
  | { type: 'event'; event: CoreEvent }

/**
 * Follows the core's events. Browsers allow about six connections to one address, so all tabs share
 * one stream: the tab that holds a lock reads it and passes everything on. If that tab closes,
 * another one gets the lock and goes on after the last event.
 *
 * `open` asks for the events after a cursor. It gives back nothing if this page isn't signed in.
 */
export function followEvents(
  open: (after: string | undefined, signal: AbortSignal) => Promise<Response | undefined>,
  listener: Listener,
): () => void {
  const channel = new BroadcastChannel('flab-events')
  const stop = new AbortController()
  let cursor: string | undefined
  let connection: Connection = 'connecting'
  let leading = false

  const post = (message: Message) => channel.postMessage(message)

  function setConnection(now: Connection) {
    if (now === connection) return
    connection = now
    listener.connection(now)
  }

  function receive(event: CoreEvent) {
    if (event.cursor) cursor = event.cursor
    if (event.type === 'reset') return listener.reset()
    const ref = refOf(event.data)
    if (ref) listener.changed(event.type, ref)
  }

  channel.onmessage = ({ data }: MessageEvent<Message>) => {
    if (data.type === 'hello') {
      if (leading) post({ type: 'connection', now: connection, cursor })
    } else if (leading) {
      return
    } else if (data.type === 'event') {
      receive(data.event)
    } else {
      cursor ??= data.cursor
      setConnection(data.now)
    }
  }
  post({ type: 'hello' })

  async function lead() {
    leading = true
    let failures = 0
    while (!stop.signal.aborted) {
      const attempt = new AbortController()
      const signal = AbortSignal.any([stop.signal, attempt.signal])
      let failed = false
      try {
        const response = await open(cursor, signal)
        // Not signed in. That isn't the same as an answer that never comes.
        if (!response) setConnection('connecting')
        if (response?.body) {
          failures = 0
          setConnection('live')
          post({ type: 'connection', now: 'live', cursor })
          await readEvents(response.body, attempt, (event) => {
            receive(event)
            post({ type: 'event', event })
          })
        }
      } catch {
        // The connection broke or was never there.
        failed = true
      }
      if (stop.signal.aborted) return
      if (connection !== 'connecting' || failed) setConnection('gone')
      post({ type: 'connection', now: connection, cursor })
      await pause(waits[Math.min(failures++, waits.length - 1)] as number, stop.signal)
    }
  }

  navigator.locks
    .request('flab-events', { signal: stop.signal }, lead)
    // This page closed before it was its turn.
    .catch(() => {})

  return () => {
    stop.abort()
    channel.close()
  }
}

/**
 * Reads until the stream ends, and no further while `onEvent` is busy with one. `attempt` ends it
 * when the core is silent for too long.
 */
export async function readEvents(
  body: ReadableStream<Uint8Array>,
  attempt: AbortController,
  onEvent: (event: CoreEvent) => unknown,
) {
  const came: CoreEvent[] = []
  const parse = eventParser((event) => came.push(event))
  const reader = body
    .pipeThrough(new TextDecoderStream() as never)
    .getReader() as ReadableStreamDefaultReader<string>
  while (true) {
    const silence = setTimeout(() => attempt.abort(), longestSilence)
    const { done, value } = await reader.read().finally(() => clearTimeout(silence))
    if (done) return
    parse(value)
    for (const event of came.splice(0)) await onEvent(event)
  }
}

/** Reads server-sent events from pieces that can end anywhere. */
export function eventParser(onEvent: (event: CoreEvent) => void) {
  let rest = ''
  let event = { type: 'message', cursor: '', data: '' }
  return (piece: string) => {
    rest += piece
    const lines = rest.split('\n')
    rest = lines.pop() as string
    for (const line of lines.map((line) => line.replace(/\r$/, ''))) {
      if (line === '') {
        if (event.cursor || event.data) onEvent(event)
        event = { type: 'message', cursor: '', data: '' }
        continue
      }
      const [, field, value] = /^([^:]*):? ?(.*)$/.exec(line) as unknown as [string, string, string]
      if (field === 'event') event.type = value
      if (field === 'id') event.cursor = value
      if (field === 'data') event.data += event.data ? `\n${value}` : value
    }
  }
}

function refOf(data: string): Ref | undefined {
  try {
    return JSON.parse(data).ref
  } catch {
    return
  }
}

function pause(time: number, signal: AbortSignal) {
  return new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer)
      resolve()
    }
    const timer = setTimeout(done, time)
    signal.addEventListener('abort', done, { once: true })
  })
}
