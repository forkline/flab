/**
 * The draft of a workspace as the core gives it, for the page alone: what the agent shows is what
 * the test says. The way through the core is in `crates/flab/tests/runs/workspace_talk.rs`.
 */
import type { Page } from '@playwright/test'

interface Panel {
  id: string
  tool: string
  height?: number
  inputs?: object
  draft?: 'new' | 'changed'
  shown?: { tool: string; revision: number }
}
export interface Column {
  width?: number
  panels: (Panel | { tabs: Panel[]; height: number })[]
}
interface Version {
  title?: string
  columns: Column[]
  phone?: string[]
}

const panelsOf = (version: Version | undefined) =>
  (version?.columns ?? []).flatMap(({ panels }) =>
    panels.flatMap((one) => ('tabs' in one ? one.tabs : [one])),
  )
/** What a step added and changed. */
function changesOf(before: Version | undefined, after: Version) {
  const old = panelsOf(before)
  return panelsOf(after).flatMap((panel) => {
    const was = old.find(({ id }) => id === panel.id)
    if (was && JSON.stringify(was) === JSON.stringify(panel)) return []
    return [{ what: was ? 'changed' : 'added', panel: panel.id, title: panel.id, tool: panel.tool }]
  })
}

export class FakeDraft {
  /** What it was after each turn. */
  versions: Version[] = []
  turn = 0
  kept: { turn: number; name: string; at: string; tools: string[] } | undefined
  /** What the page sent, with the last part of the address. */
  sent: { to: string; body: Record<string, unknown> }[] = []
  name: string | null = null

  /** The page sees it when it reads the conversation again. */
  show(version: Version) {
    this.versions.push(version)
    this.turn++
    this.kept = undefined
  }

  #answer() {
    const now = this.versions.at(-1) ?? { columns: [] }
    const at = new Date(0).toISOString()
    const panel = (one: Panel) => {
      const { draft, ...as } = { height: 1, inputs: {}, key: one.id, opened: false, ...one }
      return this.kept ? as : { ...as, ...(draft && { draft }) }
    }
    const columns = now.columns.map((column) => ({
      ...column,
      panels: column.panels.map((one) =>
        'tabs' in one ? { ...one, tabs: one.tabs.map(panel) } : panel(one),
      ),
    }))
    return {
      name: this.name,
      turn: this.turn,
      began: 0,
      seen: 0,
      changed: false,
      title: now.title ?? null,
      icon: null,
      note: null,
      phone: now.phone ?? [],
      columns,
      taken_out: [],
      steps: this.versions.map((version, turn) => ({
        turn: turn + 1,
        by: 'agent',
        did: 'change',
        at,
        after: 0,
        changes: changesOf(this.versions[turn - 1], version),
      })),
      can_undo: this.versions.length > 1,
      kept: this.kept,
    }
  }

  async on(page: Page) {
    await page.route(/\/api\/conversations\/[^/?]+$/, async (route) => {
      // The test can have ended meanwhile.
      const response = await route.fetch().catch(() => undefined)
      if (!response) return route.abort().catch(() => {})
      const talk = await response.json()
      const { name, turn, kept } = this
      if (this.versions.length > 0) {
        talk.workspace = { name, turn, set_by: 'agent', ...(kept && { kept: kept.turn }) }
      }
      await route.fulfill({ response, json: talk })
    })
    await page.route(/\/api\/conversations\/[^/]+\/workspace(\/[a-z-]+)?$/, async (route) => {
      const request = route.request()
      const to = new URL(request.url()).pathname.split('/')[5] ?? ''
      if (request.method() === 'GET') return route.fulfill({ json: this.#answer() })
      const body = request.postDataJSON()
      this.sent.push({ to, body })
      if (body.turn !== this.turn) {
        return route.fulfill({ status: 409, json: { error: 'The draft has changed meanwhile.' } })
      }
      if (to === 'keep') {
        this.name = 'costs'
        this.turn++
        this.kept = {
          turn: this.turn,
          name: 'costs',
          at: new Date(0).toISOString(),
          tools: ['counter'],
        }
        return route.fulfill({ json: { name: 'costs', tools: ['counter'], turn: this.turn } })
      }
      this.turn++
      if (to === 'take-back') [this.kept, this.name] = [undefined, null]
      else if (body.do === 'undo') this.versions.pop()
      else {
        // The page sends no more than it arranges, and the core knows the rest.
        const old = panelsOf(this.versions.at(-1))
        const known = (panel: Panel) => ({ ...old.find(({ id }) => id === panel.id), ...panel })
        const columns = (body.to.columns as Column[]).map((column) => ({
          ...column,
          panels: column.panels.map((one) =>
            'tabs' in one ? { ...one, tabs: one.tabs.map(known) } : known(one),
          ),
        }))
        this.versions.push({ ...this.versions.at(-1), columns, phone: body.to.phone })
      }
      await route.fulfill({ json: this.#answer() })
    })
  }
}
