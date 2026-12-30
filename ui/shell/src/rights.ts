/** What a tool may do, in plain words. */
import type { Tool } from './board.svelte.ts'
import { type Adds, titleOfKind } from './shared.ts'
import { isAdded } from './tools.ts'
import { quoted, visibly } from './visibly.ts'

const requests: Record<string, string> = {
  'flab/branch.check': 'open the form to run a pull request’s code here',
  'flab/conversation.draft': 'put a text into the field of a conversation, which you can send',
  'flab/conversation.start': 'open the form for a conversation on a work item',
  'flab/panel.make': 'open the form for a new panel',
  'flab/factory.draft': 'keep a draft of a factory',
  'flab/factory.save': 'save a factory, which you see first',
  'flab/note.edit': 'open the form for a note of a product, which only you can commit',
  'flab/note.confirm': 'ask you whether a note of a product is still right',
  'flab/run.answer': 'answer a run',
  'flab/run.cancel': 'cancel a run',
  'flab/run.resume': 'go on with a run',
  'flab/run.start': 'start a run from a work item',
  'flab/work.attach': 'open the form for the notes of products on a work item',
  'flab/work.change': 'change a work item',
  'flab/work.close': 'close a work item',
  'flab/work.create': 'make a work item',
  'flab/work.link': 'open the form for the links of a work item',
  'flab/work.notes': 'open the form for the notes of a goal',
  'flab/work.reopen': 'open a closed work item again',
}

export const requestIn = (action: string) => requests[action] ?? visibly(action)

/** One thing that a tool may do. `exactly` is the text that counts, such as a command. */
export interface Right {
  /** Doesn't depend on what some tool calls a kind. */
  key: string
  words: string
  exactly?: string
}

/** More than the name of the kind says, so it has words of its own. */
export const seesAgentsElsewhere =
  'See the titles and questions of your agents on Forkline and other connections'

export const seesAutomations =
  'See what starts by itself: your end of the day, and what connections and products say'

const rightsOf = (tool: Tool, adds: Adds): Right[] => [
  ...tool.reads.map((kind) => ({
    key: `reads ${kind}`,
    words:
      kind === 'flab/connection'
        ? seesAgentsElsewhere
        : kind === 'flab/automation'
          ? seesAutomations
          : `Read: ${named(kind, adds)}`,
  })),
  ...tool.writes.map((kind) => ({
    key: `writes ${kind}`,
    words: `Create, change and remove: ${named(kind, adds)}`,
  })),
  ...tool.requests.map((action) => ({
    key: `requests ${action}`,
    words: `Ask for this: ${requestIn(action)}`,
  })),
  ...tool.events.map((event) => ({
    key: `events ${event}`,
    words: `Tell other tools: ${visibly(event)}`,
  })),
  ...tool.listens.map((event) => ({
    key: `listens ${event}`,
    words: `Hear from other tools: ${visibly(event)}`,
  })),
  ...Object.entries(tool.commands).map(([name, text]) => ({
    key: `commands ${name} ${text}`,
    words: isAdded(tool.name)
      ? `Run ${quoted(name)} on your computer`
      : `Run ${quoted(name)} on your computer, after you allow it`,
    exactly: visibly(text),
  })),
]

/** What this tool may do and the one before may not. */
export function newRights(tool: Tool, before: readonly Right[], adds: Adds) {
  const known = new Set(before.map(({ key }) => key))
  return rightsOf(tool, adds).filter(({ key }) => !known.has(key))
}

export const rightsNow = (tool: Tool | undefined, adds: Adds) => (tool ? rightsOf(tool, adds) : [])

/** So many are named in a sentence. The list has all. */
const mostNamed = 3
const list = new Intl.ListFormat('en', { type: 'conjunction' })

/** All of it in one sentence, for beside the button that keeps the tool. */
export function inWords({ reads, writes, requests, commands, events }: Tool, adds: Adds) {
  const kinds = (all: readonly string[]) => some(all.map((kind) => several(kind, adds)))
  const asks = requests.map((action) => requestIn(action).replace(/^ask you/, 'say'))
  const count = Object.keys(commands).length
  const parts = [
    reads.length > 0 && `reads ${kinds(reads)}`,
    writes.length > 0 && `can change ${kinds(writes)}`,
    asks.length > 0 && `may ask you to ${some(asks)}`,
    count > 0 && `wants to run ${count === 1 ? 'a command' : `${count} commands`} on your computer`,
    events.length > 0 && 'tells other tools what happens in it',
  ].filter((part) => part !== false)
  return parts.length > 0 ? `It ${list.format(parts)}.` : 'It reads nothing from Flab.'
}

const some = (all: string[]) =>
  list.format(
    all.length > mostNamed
      ? [...all.slice(0, mostNamed - 1), `${all.length - mostNamed + 1} more`]
      : all,
  )

/** `flab/run` is "runs". */
function several(kind: string, adds: Adds) {
  if (kind === 'flab/day') return 'your daily file'
  if (kind === 'flab/evidence') return 'evidence'
  if (!kind.startsWith('flab/')) return quoted(titleOfKind(kind, adds))
  return `${titleOfKind(kind, adds).toLowerCase()}s`.replace(/ys$/, 'ies')
}

/** The full name too, because a title is only what some tool says. */
function named(kind: string, adds: Adds) {
  const title = titleOfKind(kind, adds)
  return title === kind || kind.startsWith('flab/')
    ? visibly(title)
    : `${quoted(title)} (${visibly(kind)})`
}
