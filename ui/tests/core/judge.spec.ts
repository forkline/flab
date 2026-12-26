/** The program that judges tools: it takes the good answers, and says what is wrong with others. */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { answerTo, judge, prepare, put, type Request, requests } from './judge.ts'
import { createWithSamples } from './samples.ts'

test.describe.configure({ timeout: 240_000 })

const all = requests()
const named = (name: string) => all.find((request) => request.name === name) as Request

async function withSamples(page: Page, use: (bench: Bench) => Promise<void>) {
  const bench = await createWithSamples()
  try {
    await bench.serve(undefined, [])
    await bench.open(page)
    await use(bench)
  } finally {
    await bench.close()
  }
}

test('there are eight requests, and each has one good answer', async ({ page }) => {
  expect(all).toHaveLength(8)
  await withSamples(page, async (bench) => {
    for (const request of all) {
      prepare(bench, request)
      const tool = request.tool ?? request.name
      put(bench, tool, answerTo(request))
      expect(await judge(page, bench, request, tool), request.name).toEqual([])
    }
  })
})

/** What somebody could get wrong: the request, the file, what is replaced, and what is said then. */
const mistakes: [string, string, [string | RegExp, string][], RegExp[]][] = [
  ['cost-by-factory', 'extension.yaml', [['  since: 7d\n', '']], [/Step 1: “9\.95” is there/]],
  ['cost-by-factory', 'extension.yaml', [['bars', 'bar']], [/^flab check: /]],
  [
    'runs-of-a-product',
    'extension.yaml',
    [
      ['inputs: { product: flab/product }\n', ''],
      [', where: { product: "{product}" }', ''],
      ['selects: { run: flab/run }\n', ''],
    ],
    [/doesn’t follow flab\/product/, /can’t follow its flab\/run/, /Step 1: it doesn’t follow/],
  ],
  [
    'waiting-for-me',
    'extension.yaml',
    [['sort: started', 'sort: -started']],
    [/Step 1: “Round the total once” is above the one/],
  ],
  [
    'pods-of-a-product',
    'extension.yaml',
    [[/get pods --namespace=\{product\} -o json/, 'delete pods --namespace={product} -o json']],
    [/isn’t one that this needs: kubectl delete/, /wasn’t opened/],
  ],
  [
    'pods-of-a-product',
    'extension.yaml',
    [['metadata.name, title: Pod', 'status.phase, title: Pod']],
    [/Step 2: “web-1”, “Running”, “node-a” aren’t together there/],
  ],
  [
    'total-of-a-product',
    'extension.yaml',
    [
      ['# For the meeting on Monday\n', ''],
      ['since: 30d', 'since: 7d'],
    ],
    [/This is gone from extension.yaml: # For the meeting/, /Step 4: “11\.65” isn’t there/],
  ],
  [
    'stages-of-a-run',
    'main.ts',
    [['cost / whole', 'cost']],
    [/Step 2: “build”, .* aren’t together there/],
  ],
  [
    'notes-on-a-run',
    'main.ts',
    [['.filter((note) => note.run === run?.id)', '']],
    [/Step 6: “Ask Ada about the rounding” is there/],
  ],
  [
    'lines-with-errors',
    'main.ts',
    [['errors += all', 'errors = all']],
    [/Step 2: .*“2” aren’t together there/],
  ],
]

test('it says what is wrong with an answer that isn’t good', async ({ page }) => {
  await withSamples(page, async (bench) => {
    for (const [at, [name, file, changes, expected]] of mistakes.entries()) {
      const request = named(name)
      prepare(bench, request)
      const tool = `answer-${at}`
      const path = join(bench.path(`flab/tools/${tool}`), file)
      put(bench, tool, answerTo(request))
      let text = readFileSync(path, 'utf8')
      for (const [from, to] of changes) {
        expect(text).toMatch(from)
        text = text.replace(from, to)
      }
      writeFileSync(path, text)
      bench.commit('flab')
      const wrong = await judge(page, bench, request, tool)
      expect(wrong, `${name}: ${wrong.join('\n')}`).toHaveLength(expected.length)
      expected.forEach((pattern, index) => {
        expect(wrong[index]).toMatch(pattern)
      })
    }
  })
})

test('it never opens a tool whose command brings a script', async ({ page }) => {
  await withSamples(page, async (bench) => {
    const request = named('pods-of-a-product')
    prepare(bench, request)
    put(bench, 'pods', answerTo(request))
    const file = bench.path('flab/tools/pods/extension.yaml')
    const text = readFileSync(file, 'utf8')
    const command = 'kubectl get pods --namespace={product} -o json'
    writeFileSync(file, text.replace(command, `{ run: "${command}", files: [more.sh] }`))
    bench.write('flab/tools/pods/more.sh', '#!/bin/sh\ntouch "$HOME/ran"\n')
    bench.commit('flab')
    expect(await judge(page, bench, request, 'pods')).toEqual([
      'The command “pods” has files, and needs none.',
      'It wasn’t opened, because of its commands.',
    ])
  })
})
