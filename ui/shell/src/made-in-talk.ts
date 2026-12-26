/** A tool that the agent of a conversation made, until the person keeps it. See decision 0015. */
import type { Conversation } from '@forkline/flab-tool'
import type { Right } from './rights.ts'

export type ShownTool = NonNullable<Conversation['tools']>[number]

export const toolIn = (talk: Conversation | undefined, name: string) =>
  talk?.tools?.find((tool) => tool.name === name)

/** Those that wait for the person, the newest first. */
export const waitingTools = (talk: Conversation | undefined) =>
  (talk?.tools ?? []).filter(({ decided }) => !decided).reverse()

/** Where the person looks at it. It comes back to the workspace, and goes in there. */
export const placeOfMade = (talk: string, tool: string, workspace: string) =>
  ['tools', 'made', talk, tool, workspace].map(encodeURIComponent).join('/')

/** What the person was shown that it may do, so that nobody asks twice. Gone with the page. */
const seen = new Map<string, Right[]>()
const keyOf = (talk: string, tool: string) => `${talk} ${tool}`

export const seenOf = (talk: string, tool: string): readonly Right[] =>
  seen.get(keyOf(talk, tool)) ?? []

export function noteSeen(talk: string, tool: string, rights: readonly Right[]) {
  seen.set(keyOf(talk, tool), [...seenOf(talk, tool), ...rights])
}
