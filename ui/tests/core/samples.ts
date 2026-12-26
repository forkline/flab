/** Two products and six runs of the last weeks, for tools that somebody tries. */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { Bench, write } from './bench.ts'

/** Every run also costs 0.10 for its review. */
const reviewCost = 0.1

const samples = [
  { title: 'Round the total once', factory: 'feature', build: 0.25, days: 0 },
  { title: 'Say hello in French', factory: 'feature', build: 0.5, days: 1, end: 'accept' },
  { title: 'Update the icons', factory: 'migrate', build: 1.1, days: 3, end: 'accept' },
  { title: 'Move to the new API', product: 'billing', factory: 'migrate', build: 2.4, days: 4 },
  {
    title: 'Tidy up the old reports',
    product: 'billing',
    factory: 'feature',
    build: 8.9,
    days: 20,
    end: 'accept',
  },
  {
    title: 'Drop the old login',
    product: 'billing',
    factory: 'update-dependencies',
    build: 0.05,
    days: 2,
    end: 'cancel',
  },
]

export async function createWithSamples(): Promise<Bench> {
  const bench = await Bench.create({
    products: ['shop', 'billing'],
    builder: samples.map(({ build }) => [{ cost: build }, write('right')]),
    reviewer: samples.map(() => [{ cost: reviewCost }, { say: 'Good.\n\nOutcome: approved' }]),
  })
  // One after the other, because an engine takes the next turn of its script.
  for (const { title, product = 'shop', factory, days, end } of samples) {
    const run = await bench.start(title, product)
    await bench.waitFor(run, 'waiting')
    if (end === 'accept') {
      await bench.flab('answer', run, 'accept')
      await bench.waitFor(run, 'succeeded')
    } else if (end === 'cancel') {
      await bench.flab('cancel', run)
      await bench.waitFor(run, 'cancelled')
    }
    change(bench, run, 'run.json', (request) => {
      request.factory.name = factory
    })
    change(bench, run, 'origin.json', (origin) => {
      origin.created = new Date(Date.now() - days * 86_400_000).toISOString()
    })
  }
  return bench
}

// biome-ignore lint/suspicious/noExplicitAny: whatever is in the file
function change(bench: Bench, run: string, name: string, how: (json: any) => void) {
  const file = join(bench.data, 'runs', run, name)
  const json = JSON.parse(readFileSync(file, 'utf8'))
  how(json)
  writeFileSync(file, JSON.stringify(json))
}
