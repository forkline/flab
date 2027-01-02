import '@forkline/flab-tool/base.css'
import type { Flab, Ref, View } from '@forkline/flab-tool'
import type { Manifest } from '@forkline/flab-tool/protocol'
import { applyTheme } from '@forkline/flab-tool/theme'
import { mount, unmount } from 'svelte'
import { createData } from '../shell/src/data.ts'
import { sampleSource } from '../shell/src/fixtures.ts'
import { hostTool } from '../shell/src/host.ts'
import { loadTheme } from '../shell/src/themes.ts'
import RunViewer, { type RunViewerContract } from '../tools/run-viewer/src/RunViewer.svelte'

export interface Opened {
  show(run: string): void
  close(): void
}

const theme = await loadTheme('paper')
applyTheme(theme)

const manifests: Manifest[] = await (await fetch('/tools.json')).json()
const ref = (kind: 'flab/run' | 'flab/evidence', id: string) => ({ connection: 'local', kind, id })

// Keeps records, so making up a large diff isn't part of any measurement.
const sample = sampleSource()
const records = new Map<string, Promise<unknown>>()
const api = createData({
  ...sample,
  read(target) {
    const known = records.get(target.id) ?? sample.read(target)
    records.set(target.id, known)
    return known
  },
})
const reader = api.reader('flab', () => {})
await reader.read(ref('flab/evidence', 'large-diff'))

const bench = {
  /** The way the shell opens a tool. A shared host is only for comparing memory. */
  framed(run: string, tool = 'run-viewer', host: string = crypto.randomUUID()): Opened {
    const manifest = manifests.find(({ name }) => name.endsWith(`/${tool}`)) as Manifest
    const frame = document.createElement('iframe')
    frame.className = 'box'
    frame.sandbox.add('allow-scripts')
    frame.src = `http://${host}.localhost:${location.port}/${tool}/`
    const connection = hostTool(frame, {
      manifest,
      api,
      theme,
      inputs: { run: ref('flab/run', run) },
      onStatus: () => {},
      onSelect: () => {},
      onCommands: () => {},
      onNewWork: () => {},
      onShow: async () => false,
      onConfirm: async () => ({ result: 'declined' }),
      onAllow: async () => false,
      describe: () => undefined,
      onFailed: (message) => console.error(message),
      onRun: async () => ({ result: 'declined', reason: 'Not here.' }),
      onOpen: async () => false,
    })
    document.body.append(frame)
    return {
      show: (next) => connection.setInput('run', ref('flab/run', next)),
      close() {
        connection.close()
        frame.remove()
      },
    }
  },

  /** The same viewer in this page, calling the API without any messages. */
  direct(run: string): Opened {
    let show = (_: string) => {}
    const runCommand: Flab<RunViewerContract>['run'] = async () => ({
      result: 'declined',
      reason: 'Not here.',
    })
    const flab = {
      watch(_: string, update: (run: Ref<'flab/run'>, view: View) => void) {
        show = (id) =>
          update(
            { connection: 'local', kind: 'flab/run', id },
            {
              isUpdate: false,
              read: (target) => reader.read(target) as Promise<never>,
              entries: (target, which = {}) => api.entries(target, which),
              follow: (target, { signal, ...from }, show) =>
                api.follow(target, from, signal ?? new AbortController().signal, async (parts) =>
                  show(parts),
                ),
              changes: (target, which) => api.changes(target, which?.turn),
              picture: async (target, id) => {
                const { mime, data } = await api.picture(target, id)
                return new Blob([data], { type: mime })
              },
              list: (kind, of) => reader.list(kind, of ?? null) as Promise<never>,
              query: (query) => reader.query(query),
              history: (work) => reader.history(work),
              notes: (work, before) => reader.notes(work, before),
              run: runCommand,
            },
          )
        show(run)
      },
      select: async () => {},
      onSelected: () => {},
      request: (action: string, target: Ref) => api.act('bench', action, target),
      run: runCommand,
      open: async () => false,
      store: { get: async () => undefined, set: async () => {} },
      // Only what the viewer uses.
    } as unknown as Flab<RunViewerContract>
    const target = document.createElement('div')
    target.className = 'box'
    document.body.append(target)
    const viewer = mount(RunViewer, { target, props: { flab } })
    return {
      show: (next) => show(next),
      close() {
        void unmount(viewer)
        target.remove()
      },
    }
  },

  async readDirect(id: string, times: number) {
    const took: number[] = []
    for (let n = 0; n < times; n++) {
      const start = performance.now()
      await reader.read(ref('flab/evidence', id))
      took.push(performance.now() - start)
    }
    return took
  },
}

declare global {
  interface Window {
    bench: typeof bench
    opened: Opened[]
  }
}

window.bench = bench
window.opened = []
