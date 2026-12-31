/** A tool that follows a conversation, and says what it got to whoever tests it. */
import { existsSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Entry } from '@forkline/flab-tool'
import type { Frame, Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import type { Bench } from './bench.ts'

/** What the tool puts on its window. */
export interface Follower {
  /** What a person would see, by the number of each entry. */
  main: Entry[]
  all: Entry[]
  /** How often it got something, and how many parts these had. */
  times: number
  parts: number
  /** How often `watch` ran, and the title that it read then. */
  watched: number
  title: string
  /** It follows. */
  ready: boolean
  /** Doesn't take the next parts until this is called. */
  hold(): void
  letGo(): void
  errors: string[]
  /** Reads entries with the view of the first time that `watch` ran. */
  readAgain(): Promise<number>
}

const picker = {
  'extension.yaml':
    'kind: tool\ntitle: Picker\nselects: { conversation: flab/conversation }\nreads: [flab/conversation]\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect<{ selects: { conversation: 'flab/conversation' } }>()
let shown = ''
let looks = 0
flab.watch(async (_, view) => {
  const all = await view.list('flab/conversation')
  document.body.dataset.looks = String(++looks)
  // A press on a button that is taken away before it ends is no click. A list is read again also
  // when nothing that's shown here changed, so the buttons are made anew only for another one.
  const now = JSON.stringify(all.map(({ ref, title }) => [ref, title]))
  if (now === shown) return
  shown = now
  document.body.replaceChildren(
    ...all.map(({ ref, title }) => {
      const button = document.createElement('button')
      button.textContent = title
      button.onclick = () => flab.select('conversation', ref)
      return button
    }),
  )
})
`,
}

const follower = {
  'extension.yaml': 'kind: tool\ntitle: Follower\ninputs: { conversation: flab/conversation }\n',
  'main.ts': `import { connect, type Entry, type EntryPart } from '@forkline/flab-tool'
const flab = await connect<{ inputs: { conversation: 'flab/conversation' } }>()
let held: Promise<void> | undefined
const mine = {
  main: [] as Entry[], all: [] as Entry[], times: 0, parts: 0, watched: 0, title: '', ready: false,
  errors: [] as string[],
  letGo: () => {},
  readAgain: async () => 0,
  hold: () => {
    held = new Promise((resolve) => { mine.letGo = resolve })
  },
}
Object.assign(window, { follower: mine })
const take = (to: Entry[], parts: EntryPart[]) => {
  for (const part of parts) {
    if ('add' in part) {
      const entry = to.find(({ n }) => n === part.entry)
      if (!entry || !('text' in entry)) mine.errors.push('no text to add to: ' + part.entry)
      else entry.text += part.add
    } else {
      const at = to.findIndex(({ n }) => n === part.n)
      if (at < 0) to.push(part)
      else to[at] = part
    }
  }
}
flab.watch('conversation', async (ref, view) => {
  mine.watched++
  if (ref) void view.read(ref).then(({ title }) => { mine.title = title })
  if (view.isUpdate) return
  mine.main = []
  mine.all = []
  if (ref) mine.readAgain = async () => (await view.entries(ref, { limit: 500 })).entries.length
  mine.ready = false
  if (!ref) return
  await Promise.all((['main', 'all'] as const).map(async (agent) => {
    const which = agent === 'all' ? { agent } : {}
    const { entries, end } = await view.entries(ref, { limit: 500, ...which })
    mine[agent] = entries
    void view.follow(ref, { after: end, ...which }, async (parts) => {
      mine.times++
      mine.parts += parts.length
      await held
      take(mine[agent], parts)
    })
  }))
  mine.ready = true
})
document.body.append('ready')
`,
}

/** Opens both, with what the follower says. */
export async function openFollower(page: Page, bench: Bench): Promise<Frame> {
  for (const [name, files] of Object.entries({ picker, follower })) {
    // Otherwise the tools of another tab load again.
    if (existsSync(bench.path(`flab/tools/${name}`))) continue
    for (const [file, text] of Object.entries(files))
      bench.write(`flab/tools/${name}/${file}`, text)
  }
  await command(page, 'Open Picker')
  await tool(page, 'Picker').getByRole('button').first().waitFor()
  await command(page, 'Open Follower')
  await tool(page, 'Follower').getByText('ready').waitFor()
  const frame = await (
    await page.locator('iframe[title="Follower"]').elementHandle()
  )?.contentFrame()
  if (!frame) throw new Error('The follower has no frame')
  return frame
}

export const pick = (page: Page, title: string) =>
  tool(page, 'Picker').getByRole('button', { name: title }).click()

export const followerIn = (frame: Frame) =>
  frame.evaluate(() => {
    const { hold, letGo, readAgain, ...rest } = (window as unknown as { follower: Follower })
      .follower
    return rest
  })

/** Asks the core itself. */
export async function askCore(bench: Bench, url: string, path: string, body?: object) {
  const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
  const answer = await fetch(`${url}/api/${path}`, {
    method: body ? 'POST' : 'GET',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    ...(body && { body: JSON.stringify(body) }),
  })
  if (!answer.ok) throw new Error(`${path}: ${answer.status}`)
  return answer.json()
}

export const changeTitle = (bench: Bench, url: string, id: string, title: string) =>
  askCore(bench, url, `conversations/${id}/change`, { title })
