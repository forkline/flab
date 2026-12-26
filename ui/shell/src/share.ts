/** Giving away your own tools and connectors. See `crates/flab-core/src/tools/share.rs`. */
import type { Problem } from './api.ts'

export interface Shareable {
  /** Such as `tools/board`. */
  what: string
  kind: 'tool' | 'panel' | 'connector' | 'workspace'
  title: string
  /** What else of the repository belongs with it, and what others miss without it. */
  goes_with: { what: string; without: string }[]
}

export interface Author {
  name: string
  email: string
}

export interface ShareList {
  can: Shareable[]
  author?: Author
  not_yet: string
}

export interface ShareWish {
  what: string[]
  to?: string
  licence?: { name: string; text?: string }
  author?: Author
  agree?: string
}

export interface Place {
  file: string
  line?: number
  why: string
  /** The parts of the line to hide until the person asks, from and to, counted in characters. */
  hide?: [number, number][]
}

export interface SharedFile {
  path: string
  size: number
  text?: string
}

export interface ShareQuestion {
  files: SharedFile[]
  places: Place[]
  search: string
  author: Author
  licence?: string
  to: string
  message: string
  left_out: [string, string][]
  says: string[]
  agree: string
  again: ShareWish
}

export type ShareAnswer =
  | { result: 'asks'; question: ShareQuestion }
  | { result: 'broken'; problems: Problem[] }
  | { result: 'done'; folder: string; commit: string; push: string[] }

export interface Sharing {
  list(): Promise<ShareList>
  /** Writes nothing unless `agree` names what the person saw. */
  give(wish: ShareWish): Promise<ShareAnswer>
}
