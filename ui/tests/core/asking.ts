/** Agents that make tools, by a script, for the tests and the screenshots. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Bench, Step } from './bench.ts'

/** Writes the files of a tool, as an agent does. */
export const makes = (tool: string, files: Record<string, string>): Step[] =>
  Object.entries(files).map(([name, text]) => ({
    run: `mkdir -p tools/${tool} && cat > tools/${tool}/${name} <<'END'\n${text.trimEnd()}\nEND`,
  }))

/** A counter with a button, for what a person can point at. */
export const counter = {
  'extension.yaml': 'kind: tool\ntitle: Counter\nreads: [flab/run]\n',
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect, table } from '@forkline/flab-tool'

await connect()
const count = document.createElement('button')
count.textContent = 'Pressed 0 times'
let times = 0
count.onclick = () => {
  count.textContent = \`Pressed \${++times} times\`
}
document.body.append(count)
const numbers = table(document.body, { label: 'Numbers', columns: ['name', 'value'] })
numbers.show([{ name: 'one', value: 1 }, { name: 'two', value: 2 }])
`,
}

const examples = join(import.meta.dirname, '../../../examples/tools')

/** Puts the three example tools into the Flab repository, as the documents say. */
export function addExamples(bench: Bench) {
  for (const file of [
    'pods/extension.yaml',
    'pods/main.ts',
    'logs/extension.yaml',
    'logs/main.ts',
    'logs/style.css',
    'incident/extension.yaml',
    'incident/main.ts',
  ]) {
    bench.write(`flab/tools/${file}`, readFileSync(join(examples, file), 'utf8'))
  }
}

/**
 * A `kubectl` that lists the pods of `home/pods.json`, and follows a log: first a line, then whatever
 * a test writes into `home/<pod>.more`. While it runs, `home/<pod>.ticks` grows. It ends by itself
 * after half a minute.
 */
export function kubectlWithLogs(bench: Bench) {
  bench.program(
    'kubectl',
    `echo "$*" >> "$HOME/asked"
case "$1" in
  get) cat "$HOME/pods.json" ;;
  logs)
    pod="\${@: -1}"
    echo "$pod has started"
    for i in $(seq 1500); do
      if test -e "$HOME/$pod.more"; then cat "$HOME/$pod.more"; rm "$HOME/$pod.more"; fi
      echo tick >> "$HOME/$pod.ticks"
      sleep 0.02
    done ;;
esac
exit 0
`,
  )
}
