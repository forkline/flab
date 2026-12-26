import type { Tool } from './board.svelte.ts'

/**
 * A tool of an extension that somebody else wrote, such as `acme/tasks.board`. Flab's own begin with
 * `flab/` and the person's with `local/`.
 */
export const isAdded = (name: string) => name.includes('/') && !/^(flab|local)\//.test(name)

/** Such as `acme/tasks`, of `acme/tasks.board`. */
export const extensionOf = (name: string) => name.split('.')[0] as string

/** The folder of a tool, in a word that the person knows it by. One of somebody else has no other. */
export const folderOf = (tool: Tool & { inFile?: string }) => {
  if (tool.inFile) return tool.inFile
  if (isAdded(tool.name)) return tool.name
  return tool.from === 'flab' ? `${nameIn(tool.name)}, from Flab` : `tools/${nameIn(tool.name)}`
}

/** The folder of the tool, without whose it is. */
export const nameIn = (name: string) =>
  name.slice(Math.max(name.indexOf('/'), name.lastIndexOf('.')) + 1)

/** How an address of Flab's names a tool: the folder of one of its own, and all of another one. */
export const keyOf = (tool: string) => tool.replace(/^(flab|local)\//, '')

/**
 * The address for a new frame. Never reuse a host name: the browser would put the new frame in the
 * old, possibly stuck, process.
 */
export function frameOf(tool: Tool) {
  const { name, version, key } = tool
  // A part of a host name has at most 63 characters, and the key is 32 of them.
  const random = crypto.randomUUID().replaceAll('-', '').slice(0, 20)
  const host = key ? `${random}-${key}` : random
  const path = version ? `${name}/${version}` : keyOf(name)
  return `http://${host}.localhost:${location.port}/${path}/`
}

/** The places that the stack of an error names in the files of its tool, such as `main.js:12:7`. */
export const placesIn = (stack: string) =>
  [...stack.matchAll(/\/(?:local|[a-z0-9][\w-]*)\/[\w.-]+\/[0-9a-f]{16}\/([\w./-]+:\d+:\d+)/g)]
    .map(([, place]) => place as string)
    .slice(0, 20)
