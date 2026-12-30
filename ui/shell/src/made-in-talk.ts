/** A tool that the agent of a conversation made, until the person keeps it. See decision 0015. */
import type { Conversation } from '@forkline/flab-tool'

export type ShownTool = NonNullable<Conversation['tools']>[number]

export const toolIn = (talk: Conversation | undefined, name: string) =>
  talk?.tools?.find((tool) => tool.name === name)

/** Those that wait for the person, the newest first. */
export const waitingTools = (talk: Conversation | undefined) =>
  (talk?.tools ?? []).filter(({ decided }) => !decided).reverse()

/** Where the person looks at it. It comes back to the workspace, and goes in there. */
export const placeOfMade = (talk: string, tool: string, workspace: string) =>
  ['tools', 'made', talk, tool, workspace].map(encodeURIComponent).join('/')

/** The person pressed "Keep it…" beside the conversation, and the page of the tool goes on with that. */
let toKeep: string | undefined
const keyOf = (talk: string, tool: string, revision: number) => `${talk} ${tool} ${revision}`

export function keepNext(talk: string, tool: string, revision: number) {
  toKeep = keyOf(talk, tool, revision)
}

/** True once, and only for the revision that they saw. */
export function takeKeep(talk: string, tool: string, revision: number) {
  const isMeant = toKeep === keyOf(talk, tool, revision)
  toKeep = undefined
  return isMeant
}
