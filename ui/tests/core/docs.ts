import { readFileSync } from 'node:fs'
import { join } from 'node:path'

/** The files of "Your first tool" in `docs/extensions.md`, by the path in their first line. */
export const firstTool = () => filesIn('## Your first tool')
/** The files of "New kinds". */
export const sharingTool = () => filesIn('## New kinds')
/** The files of "A tool that runs commands". */
export const commandTool = () => filesIn('## A tool that runs commands')

/**
 * The connector in TypeScript of `docs/connectors.md`, and what it records for the one that
 * `flab new connector` writes.
 */
export const connectorInTheGuide = () => {
  const guide = readFileSync(join(import.meta.dirname, '../../../docs/connectors.md'), 'utf8')
  const [, code = ''] = guide.match(/```ts\n(.*?)```/s) ?? []
  const [, recorded = ''] = guide.match(/```json\n(.*?)```/s) ?? []
  return { code, recorded }
}

/** The three panels of "A panel". */
export const panels = () => filesIn('## A panel', 3)

function read() {
  return readFileSync(join(import.meta.dirname, '../../../docs/extensions.md'), 'utf8')
}

function filesIn(heading: string, count = 2): Record<string, string> {
  const [, text = ''] = read().split(`\n${heading}\n`)
  // Up to the next heading of the same size.
  const [part = ''] = text.split('\n## ')
  const blocks = [...part.matchAll(/```\w+\n(?:#|\/\/) (\S+)\n(.*?)```/gs)].slice(0, count)
  return Object.fromEntries(blocks.map(([, path = '', body = '']) => [path, body]))
}
