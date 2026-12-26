/**
 * The engine of the measurement, over ACP. It answers at once, except to a message with `stream` in
 * it. Then the turn stays, and it writes pieces as fast as the file that it was given says, in
 * pieces a second, until that file says `end`.
 */
import { readFileSync } from 'node:fs'
import { createInterface } from 'node:readline'
import { chunk, pieces, session, stamp } from './messages.ts'

const control = process.argv[2] as string
/** A piece with this number in the row says when it was sent. */
const stamped = 25

const send = (message: object) =>
  process.stdout.write(`${JSON.stringify({ jsonrpc: '2.0', ...message })}\n`)
const update = (more: object) =>
  send({ method: 'session/update', params: { sessionId: session, update: more } })

const source = pieces()
let count = 0

function stream(id: number) {
  let speed = 0
  let since = performance.now()
  let due = 0
  const timer = setInterval(() => {
    const said = readFileSync(control, 'utf8')
    if (said === 'end') {
      clearInterval(timer)
      send({ id, result: { stopReason: 'end_turn' } })
      return
    }
    const now = performance.now()
    due += ((now - since) / 1_000) * speed
    since = now
    speed = Number(said)
    for (; due >= 1; due--) {
      const { text, message } = source.next().value as { text: string; message: string }
      update(chunk(text, message))
      if (++count >= stamped && text.endsWith(' ')) {
        count = 0
        update(chunk(stamp(Date.now()), message))
      }
    }
  }, 4)
}

for await (const line of createInterface({ input: process.stdin })) {
  const { id, method, params } = JSON.parse(line)
  if (method === 'initialize') {
    send({ id, result: { protocolVersion: 1, agentCapabilities: { loadSession: true } } })
  } else if (method === 'session/new') {
    send({ id, result: { sessionId: session } })
  } else if (method === 'session/load') {
    send({ id, result: {} })
  } else if (method === 'session/prompt') {
    if (params.prompt[0].text.includes('stream-now')) stream(id)
    else {
      update(chunk('Done.', `d${id}`))
      send({ id, result: { stopReason: 'end_turn' } })
    }
  }
}
process.exit(0)
