/** Who waits, for what and in which order. The core runs the same cases. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { type QueueDid, type QueueFacts, queue, queueWords } from '@forkline/flab-tool/queue'
import { expect } from '@playwright/test'
import { test } from './pressing.ts'

type One = QueueFacts & { id: string; did?: QueueDid; opened?: string }

const file = join(import.meta.dirname, '../../crates/flab-core/tests/queue-cases.json')
const cases: { name: string; now: string; conversations: One[]; answer: [string, string][] }[] =
  JSON.parse(readFileSync(file, 'utf8'))

for (const { name, now, conversations, answer } of cases) {
  test(`queue: ${name}`, () => {
    const found = queue(conversations, ({ did, opened }) => ({ ...did, opened }), Date.parse(now))
    expect(found.map(({ one, reason }) => [one.id, queueWords[reason]])).toEqual(answer)
  })
}
