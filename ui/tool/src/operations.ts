import type { Conversation, Entry } from './model.ts'
import { visibly } from './visibly.ts'

interface Words {
  /** Whether it looks something up, changes something, or shows it to the person. */
  kind: 'read' | 'edit' | 'show'
  /** While it goes on, and after. `title` is the name of what it is about. */
  says(title: string | undefined, works: boolean): [verb: string, title?: string]
}

const reads = (what: string): Words => ({
  kind: 'read',
  says: (_, works) => [`${works ? 'Reads' : 'Read'} ${what}`],
})

const operations: Record<string, Words> = {
  show_tool: {
    kind: 'show',
    says: (title, works) => [works ? 'Shows' : 'Showed', title ?? 'the tool'],
  },
  show_workspace: {
    kind: 'edit',
    says: (_, works) => [`${works ? 'Changes' : 'Changed'} the workspace`],
  },
  write_notes: {
    kind: 'edit',
    says: (_, works) => [`${works ? 'Writes' : 'Wrote'} the notes on the goal`],
  },
  add_below: {
    kind: 'edit',
    says: (title, works) => [works ? 'Adds' : 'Added', title ?? 'work below the goal'],
  },
  read_note: {
    kind: 'read',
    says: (title, works) =>
      title
        ? [`${works ? 'Reads' : 'Read'} the note`, title]
        : [`${works ? 'Reads' : 'Read'} which notes there are`],
  },
  look_at_page: {
    kind: 'read',
    says: (path, works) => [works ? 'Looks at' : 'Looked at', path ?? 'the page'],
  },
  read_workspace: reads('the workspace'),
  read_notes: reads('the notes on the goal'),
  read_along: reads('all of what you added'),
  tool_guide: reads('how a tool is made'),
  workspace_guide: reads('how a workspace is made'),
  definition_guide: reads('how a file of Flab is written'),
  blocks_in_answers: reads('how to draw in an answer'),
}

/**
 * What a step says that is one of Flab's own operations, or nothing for all others. The names that an
 * engine gives them are for the agent, and a person never sees them.
 */
export function sayOperation(
  { operation, about, state }: Extract<Entry, { type: 'tool' }>,
  tools?: Conversation['tools'],
):
  | { kind: 'read' | 'edit' | 'show' | 'other'; verb: string; title?: string | undefined }
  | undefined {
  if (operation === undefined) return
  const words = Object.hasOwn(operations, operation) ? operations[operation] : undefined
  if (!words) return { kind: 'other', verb: 'Used Flab:', title: operation.replaceAll('_', ' ') }
  const made = operation === 'show_tool' && tools?.find(({ name }) => name === about)
  // The path of a page stays as it is.
  const given = operation === 'look_at_page' ? about : about?.replaceAll(/[-_]/g, ' ')
  const title = made ? made.title : given
  const [verb, name] = words.says(
    title && visibly(title),
    state === 'pending' || state === 'in_progress',
  )
  return { kind: words.kind, verb, title: name }
}
