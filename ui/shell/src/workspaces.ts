/**
 * Flab's own workspaces. Which panels they have is in their files, and here is only what a file of
 * your repository doesn't say for them.
 */
import factories from '../../../crates/flab-core/src/workspaces/factories.yaml?workspace'
import queue from '../../../crates/flab-core/src/workspaces/queue.yaml?workspace'
import runs from '../../../crates/flab-core/src/workspaces/runs.yaml?workspace'
import today from '../../../crates/flab-core/src/workspaces/today.yaml?workspace'
import work from '../../../crates/flab-core/src/workspaces/work.yaml?workspace'
import type { FileWorkspace, PanelSettings, Yours } from './api.ts'

/** The name of the file, or of one of Flab's own. It's also the address. */
export type WorkspaceId = string

export interface Workspace {
  id: WorkspaceId
  title: string
  /** One honest line under the title. */
  note: string
  icon: string
  /** It was made in the page, and has no file. */
  made?: boolean
  /** Tools to open, side by side, for a page that no file says. */
  tools: string[]
  /** Like a page: the panels are as high as what they show, in two columns, and the page scrolls. */
  flows?: boolean
  /** Which panels are where: what Flab's own file says, or the one that takes its place. */
  layout?: FileWorkspace
  /** What the layout would be without what you arranged. */
  base?: FileWorkspace
  yours?: Yours
  /** What you set for its panels. */
  settings?: PanelSettings | undefined
  /** One that is a file of the Flab repository. */
  file?: FileWorkspace
  /** One of your repository with the name of one of Flab's, which doesn't take its place yet. */
  offered?: FileWorkspace
  /** Its file was there when you looked at it, and isn't any more. */
  gone?: boolean
}

export const workspaces: Workspace[] = [
  {
    id: 'today',
    title: 'Today',
    note: 'What needs you, and what comes next.',
    icon: 'M12 8a4 4 0 100 8 4 4 0 000-8M12 2v2M12 20v2M2 12h2M20 12h2M5 5l1.5 1.5M17.5 17.5L19 19M19 5l-1.5 1.5M6.5 17.5L5 19',
    tools: [],
    layout: today,
    base: today,
  },
  {
    id: 'queue',
    title: 'Queue',
    note: 'What waits for you, one after the other.',
    icon: 'M6 4h12a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM6 15h12M8 19h8',
    tools: [],
    layout: queue,
    base: queue,
  },
  {
    id: 'work',
    title: 'Work',
    note: '',
    icon: 'M4 5h16v11H9l-5 4z',
    tools: [],
    layout: work,
    base: work,
  },
  {
    id: 'runs',
    title: 'Runs',
    note: 'What your factories are doing.',
    icon: 'M4 13h4l3-8 4 14 2-6h3',
    tools: [],
    layout: runs,
    base: runs,
  },
  {
    id: 'factories',
    title: 'Factories',
    note: 'How your work gets done: the stages, and the file that says so.',
    icon: 'M4 4h6v6H4zM14 14h6v6h-6zM10 7h4a3 3 0 013 3v4',
    tools: [],
    layout: factories,
    base: factories,
  },
  // The page of one repository. Its address says which, and it isn't in the navigation.
  {
    id: 'repository',
    title: 'Repository',
    note: '',
    icon: '',
    tools: ['flab/needs-you', 'flab/at-work', 'flab/open', 'flab/automations', 'flab/notes'],
    flows: true,
  },
  {
    id: 'tools',
    title: 'Tools',
    note: 'What comes with Flab, and what you make.',
    icon: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
    tools: [],
  },
]

/** The icons that a workspace of yours or a file can have, as paths. */
export const icons: Record<string, { words: string; path: string }> = {
  board: { words: 'Board', path: 'M4 4h4v16H4zM10 4h4v10h-4zM16 4h4v13h-4z' },
  chart: { words: 'Chart', path: 'M4 20V4M4 20h16M8 16v-5M12 16V8M16 16v-9' },
  chat: { words: 'Talk', path: 'M4 5h16v11H9l-5 4z' },
  check: { words: 'Check', path: 'M4 12l5 5L20 6' },
  flag: { words: 'Flag', path: 'M5 21V4h13l-3 4 3 4H5' },
  list: { words: 'List', path: 'M9 6h11M9 12h11M9 18h11M4 6h.01M4 12h.01M4 18h.01' },
  people: {
    words: 'People',
    path: 'M9 11a3 3 0 100-6 3 3 0 000 6M3 20c0-3.5 2.5-6 6-6s6 2.5 6 6M16 5a3 3 0 010 6M18 14c2 1 3 3 3 6',
  },
  star: {
    words: 'Star',
    path: 'M12 3l2.7 5.8 6.3.7-4.7 4.3 1.3 6.2L12 16.900 6.4 20l1.3-6.2L3 9.500l6.3-.7z',
  },
}

/** Whether this is the name of one of Flab's own, which a file can take the place of. */
export const isFlabs = (id: WorkspaceId) =>
  workspaces.some((one) => one.id === id && one.layout !== undefined)
