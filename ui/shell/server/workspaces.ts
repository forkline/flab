import { createHash } from 'node:crypto'
import { basename } from 'node:path'
import type { Plugin } from 'vite'
import { parse } from 'yaml'
import type { FileColumn, FilePanel, FileWorkspace } from '../src/api.ts'

/** Where Flab's own workspaces are, which the core reads too. */
export const own = `${import.meta.dirname}/../../../crates/flab-core/src/workspaces`

/**
 * Lets the shell import Flab's own workspaces. Only what they use is read, so that nothing in them is
 * quietly left out. The core reads every field, and tests that they have no mistake.
 */
export function workspaces(): Plugin {
  return {
    name: 'flab-workspaces',
    transform(code, id) {
      const [path = '', query] = id.split('?')
      if (query !== 'workspace') return
      try {
        const layout = read(basename(path, '.yaml'), parse(code))
        return { code: `export default ${JSON.stringify(layout)}`, map: null }
      } catch (error) {
        this.error(`${basename(path)}: ${(error as Error).message}`)
      }
    },
  }
}

function known(value: object, ...fields: string[]) {
  const other = Object.keys(value).find((field) => !fields.includes(field))
  if (other) throw new Error(`The page doesn't read \`${other}\` in one of Flab's own.`)
}

function read(name: string, file: Record<string, unknown>): FileWorkspace {
  known(file, 'title', 'flows', 'joined', 'phone', 'layout')
  const { columns } = file.layout as { columns: FileColumn[] }
  const all = columns.map((column) => {
    known(column, 'width', 'panels')
    const panels = column.panels.map((panel) => {
      known(panel, 'id', 'tool', 'height', 'when_empty', 'settings')
      const { when_empty, height, ...rest } = panel as FilePanel & { when_empty?: string }
      return {
        ...rest,
        height: height ?? 1,
        ...(when_empty === 'hidden' && { hidden_when_empty: true }),
        inputs: {},
        key: `flab:${rest.id}`,
        opened: true,
      }
    })
    return { ...column, panels }
  })
  return {
    name,
    title: file.title as string,
    ...(file.flows === true && { flows: true }),
    ...(file.joined === true && { joined: true }),
    ...(Array.isArray(file.phone) && { phone: file.phone as string[] }),
    columns: all,
    problems: [],
    // Changes when Flab's own does, which what you arranged is compared with.
    revision: createHash('sha256').update(JSON.stringify(all)).digest('hex').slice(0, 32),
    wiring: '',
  }
}
