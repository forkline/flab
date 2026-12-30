/**
 * Somebody else's extension for the tests of adding. "Elsewhere" is a repository in the folder of
 * the test, found by a program in the place of SSH, as in `crates/flab/tests/runs/added.rs`.
 */
import { spawn } from 'node:child_process'
import { join } from 'node:path'
import type { Bench } from './bench.ts'

export const url = 'git@code.example:acme/tasks.git'
const theirs = 'theirs/acme/tasks.git'
const program = join(
  process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'),
  'debug/flab',
)

const pods = `kind: tool
title: Pods
requests: [flab/work.create]
commands:
  list: ./pods.sh {name}
`

/** What it shows is what its command printed. The buttons ask Flab, go wrong and get stuck. */
const code = `import { connect } from '@forkline/flab-tool'

const flab = await connect()
const answer = await flab.run('list', { name: 'web' })
const said = document.createElement('p')
said.textContent = answer.result === 'done' ? answer.output : answer.result
const button = (words: string, press: () => void) => {
  const made = document.createElement('button')
  made.textContent = words
  made.onclick = press
  return made
}
document.body.append(
  said,
  button('Keep it', () => {
    void flab.request('flab/work.create', { connection: 'local', kind: 'flab/work', id: 'web' }, { text: 'Look at web' })
  }),
  button('Break', () => {
    throw new Error('broken on purpose')
  }),
  button('Hang', () => {
    for (;;);
  }),
)
`

const files: Record<string, string> = {
  'README.md': '# Tasks\n',
  'tools/pods/extension.yaml': pods,
  'tools/pods/main.ts': code,
  'tools/pods/pods.sh': '#!/bin/sh\necho "pod $1"\n',
}

/** Writes their repository, with more or other files, and commits it. */
export function push(bench: Bench, more: Record<string, string>, at = theirs) {
  for (const [name, text] of Object.entries(more)) bench.write(`${at}/${name}`, text)
  return bench.commit(at)
}

/** Has Git find "code.example" in a folder of this bench, and writes a repository there. */
export function elsewhere(bench: Bench, more: Record<string, string> = {}) {
  bench.write(
    'fake-ssh',
    '#!/bin/sh\nfor last; do :; done\neval "set -- $last"\n' +
      `while test -e "\${0%/*}/hold"; do sleep 0.1; done\n` +
      `cd "\${0%/*}/theirs" && unset GIT_ALLOC_LIMIT\nexec "$1" "$2"\n`,
  )
  bench.executable('fake-ssh')
  bench.write('home/gitconfig', `[core]\n\tsshCommand = ${bench.path('fake-ssh')}\n`)
  bench.variables.GIT_CONFIG_GLOBAL = bench.path('home/gitconfig')
  bench.write(`${theirs}/README.md`, files['README.md'] as string)
  bench.git(theirs, 'init', '--quiet', '--initial-branch=main')
  return push(bench, { ...files, ...more })
}

/** Adds it as somebody does who types in a terminal. */
export async function addByTerminal(bench: Bench, what = url) {
  const child = spawn('script', ['-qec', `'${program}' add '${what}'`, '/dev/null'], {
    env: bench.env,
    cwd: bench.path('home'),
    stdio: ['pipe', 'pipe', 'inherit'],
  })
  let said = ''
  let typed = false
  child.stdout.on('data', (data: Buffer) => {
    said += data
    if (!typed && said.includes('[y/N]')) {
      typed = true
      child.stdin.write('y\n')
    }
  })
  const code = await new Promise((resolve) => child.once('close', resolve))
  if (code !== 0) throw new Error(`flab add ended with ${code}: ${said}`)
}
