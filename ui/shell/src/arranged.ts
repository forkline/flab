/**
 * What you arranged in a workspace counts before its file, or before Flab's own. See
 * `docs/decisions/0099-a-workspace-is-a-file.md`.
 */
import type { FileColumn, FilePanel, FilePlace, FileWorkspace, Yours } from './api.ts'
import { visibly } from './visibly.ts'

/** The workspace with your panels. The rest, such as its title, stays what the file says. */
export function arrangedLayout(base: FileWorkspace, yours: Yours | undefined): FileWorkspace {
  if (!yours?.columns) return base
  const revision = `yours ${yours.turn}`
  const { columns, phone } = yours
  return { ...base, columns, phone: phone ?? [], revision, wiring: revision }
}

/** As the core keeps it: what a panel without code is, the file says. */
export function forCore(columns: readonly FileColumn[]): FileColumn[] {
  const panel = ({ own: _, ...rest }: FilePanel): FilePanel => rest
  const place = (at: FilePlace): FilePlace => {
    if ('columns' in at) return { ...at, columns: forCore(at.columns) }
    return 'tabs' in at ? { ...at, tabs: at.tabs.map(panel) } : panel(at)
  }
  return columns.map((column) => ({ ...column, panels: column.panels.map(place) }))
}

/** A layout in words, a line for each column, with the panels from top to bottom. */
export function inWords(columns: FileColumn[], titleOf: (tool: string) => string): string {
  const name = ({ title, tool, id }: { title?: string; tool?: string; id: string }) =>
    visibly(title ?? (tool ? titleOf(tool) : id))
  const place = (at: FilePlace): string => {
    if ('columns' in at) return `[${at.columns.map(column).join(' | ')}]`
    return 'tabs' in at ? `${at.tabs.map(name).join(' / ')} (tabs)` : name(at)
  }
  const column = ({ panels }: FileColumn) => panels.map(place).join(', ')
  return columns.map((one, at) => `${at + 1}: ${column(one)}`).join('\n')
}
