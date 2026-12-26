/** Panels for the tests, the screenshots and the measurements. No test uses a real `kubectl`. */
import type { Bench } from './bench.ts'

export const cost = `kind: tool
title: Cost by factory
inputs: { product: flab/product }
query:
  from: flab/run
  where: { product: "{product}" }
  group: factory
  measure: { sum: cost }
show: bars
`

export const pods = `kind: tool
title: Pods
inputs: { product: flab/product }
selects: { pod: k8s/pod }
commands:
  pods: kubectl get pods --namespace={product} -o json
  restart: kubectl delete pod {id}
kinds:
  k8s/pod: { title: Pod }
actions:
  k8s/pod.restart: { title: Restart, run: restart }
query: { from: pods, sort: metadata.name }
show:
  list:
    title: metadata.name
    note: status.startTime
    format: time
    state: status.phase
    id: metadata.name
    tones: { Pending: attention }
`

export const runs = `kind: tool
title: Latest runs
selects: { run: flab/run }
query: { from: flab/run, limit: 50 }
show: { table: { columns: [title, state, factory, started, cost, seconds] } }
`

export const perDay = `kind: tool
title: Runs per day
query: { from: flab/run, since: 7d, group: { started: day } }
show: line
`

export const total = `kind: tool
title: Cost this week
query: { from: flab/run, since: 1w, measure: { sum: cost } }
show: number
`

export const writePanel = (bench: Bench, name: string, yaml: string) =>
  bench.write(`flab/tools/${name}/extension.yaml`, yaml)

export const pod = (name: string, phase: string) => ({
  metadata: { name },
  status: { phase, startTime: '2026-12-23T09:12:00Z' },
})

/** Prints the pods of a file, and writes down what it was asked. */
export function fakeKubectl(bench: Bench) {
  bench.program(
    'kubectl',
    `echo "$*" >> "$HOME/asked"\n[ "$1" = get ] && cat "$HOME/pods.json"\nexit 0\n`,
  )
}

export const setPods = (bench: Bench, ...items: object[]) =>
  bench.write('home/pods.json', JSON.stringify({ kind: 'List', items }))
