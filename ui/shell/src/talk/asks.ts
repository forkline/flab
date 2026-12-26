/** What an engine asks for, in Flab's words, and all of what counts, so that nobody allows more than they see. */
import type { Agent, Covers } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'

/**
 * What `visibly` leaves and a person can't tell from a space or from nothing: other spaces, which a
 * shell doesn't take for one, the blank Braille pattern, the blanks of some scripts and of music, and
 * what no font has to draw (private use, and what is no character).
 */
const looksBlank =
  /[\u00a0\u1680\u2000-\u200a\u202f\u205f\u3000\u2800\u{13441}\u{13442}\u{16fe4}\u{1d159}\p{Co}\p{Cn}]/gu

/** Every character that counts can be seen. */
export const exactly = (text: string) =>
  visibly(text).replace(
    looksBlank,
    (character) => `⟨${character.codePointAt(0)?.toString(16).toUpperCase().padStart(4, '0')}⟩`,
  )

export interface Part {
  label: string
  text: string
}

export interface Asked {
  /** Such as "wants to run this command". */
  does: string
  /** All that the engine says about it, the most important first. */
  parts: Part[]
  /** What it would write into files, as `git diff` shows it. */
  changes: { path: string; patch: string }[]
  /** How the engine calls it. A model can have written that. */
  says: string[]
  /** On the button that allows it for the whole conversation, and what that means. */
  always?: { button: string; means: string }
  /** A part of it can't be drawn, such as a picture. */
  hidden?: true
}

type Fields = Record<string, unknown>
const isObject = (value: unknown): value is Fields => typeof value === 'object' && value !== null
const fieldsOf = (value: unknown): Fields => (isObject(value) && !Array.isArray(value) ? value : {})
const listOf = (value: unknown) => (Array.isArray(value) ? value.filter(isObject) : [])
const isText = (value: unknown): value is string => typeof value === 'string' && value !== ''
const textOf = (value: unknown) =>
  exactly(typeof value === 'string' ? value : JSON.stringify(value, null, 2))

export const agentIn = (agents: readonly Agent[] | undefined, id: string) => {
  if (id === 'main') return 'The agent'
  const title = agents?.find((agent) => agent.id === id)?.title
  return title ? `The agent “${visibly(title)}”` : 'An agent that another one started'
}

const isPath = (name: string) => /path|file/i.test(name)
const folders = ['cwd', 'workdir', 'directory']

/** `folder` is where the conversation works, if that is known. */
export function askedOf(request: unknown, covers: Covers | undefined, folder?: string): Asked {
  const call = fieldsOf(fieldsOf(request).toolCall)
  const { rawInput } = call
  const input = fieldsOf(rawInput)
  const rest = { ...input }
  const parts: Part[] = []
  const { changes, shown, others, hidden } = contentOf(call.content)
  const places = listOf(call.locations).flatMap(({ path }) => (isText(path) ? path : []))
  const paths = [...new Set([...places, ...changes.map(({ path }) => path)])]
  const says = [...new Set([call.title, input.description].filter(isText).map(visibly))]
  let does: string
  if (call.kind === 'execute' && isText(input.command)) {
    does = 'wants to run this command'
    delete rest.command
    if (isText(input.description)) delete rest.description
    const named = folders.find((name) => isText(input[name]))
    parts.push({ label: 'Command', text: exactly(input.command) })
    const where = named ? String(input[named]) : undefined
    if (named) delete rest[named]
    if (where || folder)
      parts.push({ label: 'In the folder', text: exactly(where ?? folder ?? '') })
    const beside = paths.filter((path) => path !== where)
    if (beside.length) parts.push({ label: 'It also names', text: exactly(beside.join('\n')) })
  } else {
    const files = paths.length === 1 ? 'this file' : 'these files'
    const verb = { read: 'read', edit: 'change', delete: 'delete', move: 'move' }[String(call.kind)]
    does = verb && paths.length ? `wants to ${verb} ${files}` : 'wants to do this'
    if (paths.length) {
      parts.push({ label: paths.length === 1 ? 'File' : 'Files', text: exactly(paths.join('\n')) })
      // Only what is on the screen already is left out. All that says something else stays.
      for (const [name, value] of Object.entries(rest)) {
        const isKnown = isPath(name) && paths.includes(String(value))
        const isShown = texts.includes(name) && shown.some((text) => text.includes(String(value)))
        if (isKnown || isShown) delete rest[name]
      }
    }
    if (!isText(verb) || !paths.length) {
      const tool = [call.name, call.kind].filter(isText).map(exactly)
      if (tool.length)
        parts.push({ label: 'Tool of the engine', text: [...new Set(tool)].join(', ') })
    }
  }
  // Input that is no object, such as one text, has no names to leave out.
  if (input !== rawInput && rawInput !== undefined && rawInput !== null)
    parts.push({ label: 'With', text: textOf(rawInput) })
  else if (Object.keys(rest).length) parts.push({ label: 'With', text: textOf(rest) })
  parts.push(...others)
  if (parts.length === 0) {
    parts.push({ label: 'The engine doesn’t say what. This is all of it', text: textOf(call) })
  }
  return {
    does,
    parts,
    changes,
    says,
    ...(covers && { always: alwaysOf(covers, paths.length) }),
    ...(hidden && { hidden }),
  }
}

/** What a tool call brings besides its input: changes, which are drawn, and all else. */
function contentOf(content: unknown) {
  const changes: Asked['changes'] = []
  /** The lines of the changes, as far as they are drawn. */
  const shown: string[] = []
  const others: Part[] = []
  let hidden: true | undefined
  const alone = content === undefined || content === null ? [] : [content]
  const list = Array.isArray(content) ? content : alone
  for (const item of list) {
    const { type, path, oldText, newText, content: block } = fieldsOf(item)
    if (type === 'diff' && isText(path) && typeof newText === 'string') {
      const before = typeof oldText === 'string' ? oldText : null
      changes.push({ path, patch: patchOf(path, before, newText) })
      shown.push(...drawnOf(before, newText))
      continue
    }
    const { type: kind, text, data, resource } = fieldsOf(block)
    const inner = fieldsOf(resource)
    if (kind === 'image' || kind === 'audio' || data !== undefined || inner.blob !== undefined)
      hidden = true
    else if (type === 'content' && kind === 'text' && typeof text === 'string') {
      if (text) others.push({ label: 'The engine also writes', text: exactly(text) })
    } else others.push({ label: 'The engine also sends', text: textOf(item) })
  }
  return { changes, shown, others, hidden }
}

/** What the tools of engines call the text of a change. The same ones as in `same.rs`. */
const texts = [
  'content',
  'oldString',
  'newString',
  'old_string',
  'new_string',
  'oldText',
  'newText',
  'old_text',
  'new_text',
]

/** See `docs/decisions/0055-where-a-conversation-works.md#three-answers-to-a-request`. */
function alwaysOf(covers: Covers, count: number) {
  const files = count === 1 ? 'this file' : 'these files'
  // Short, so that the answers are one row on a phone. What it means is in the text above.
  const button = 'Allow here'
  switch (covers) {
    case 'command':
      return {
        button,
        means:
          'then Flab allows exactly this command in this conversation by itself, for all agents here, as long as each character, the folder and the rest are the same.',
      }
    case 'read':
      return {
        button,
        means: `then Flab allows reading ${files} in this conversation by itself, for all agents here. Not changing.`,
      }
    case 'change':
      return {
        button,
        means: `then Flab allows any other change to ${files} in this conversation by itself, for all agents here.`,
      }
    default:
      return {
        button,
        means:
          'then Flab allows exactly this in this conversation by itself, for all agents here, as long as all of it is the same.',
      }
  }
}

/** One line for a list of what is allowed. */
export function allowedOf(request: unknown, covers: Covers) {
  const { parts } = askedOf(request, covers)
  const verb = { command: 'Run', read: 'Read', change: 'Change', exactly: 'Do' }[covers]
  return { verb, parts }
}

const around = 3

/** The lines of a text. One without an end has a line break here, which no other line can have. */
function linesOf(text: string | null) {
  if (text === null || text === '') return []
  const lines = text.split('\n')
  const last = lines.pop()
  return last ? [...lines, `${last}\n`] : lines
}

/** The one place where two texts differ, with a few lines around it. */
function cut(before: string | null, after: string) {
  const [old, now] = [linesOf(before), linesOf(after)]
  const shortest = Math.min(old.length, now.length)
  let start = 0
  while (start < shortest && old[start] === now[start]) start++
  let end = 0
  while (end < shortest - start && old.at(-1 - end) === now.at(-1 - end)) end++
  const from = Math.max(0, start - around)
  const until = (lines: string[]) => lines.length - Math.max(0, end - around)
  return { old, now, start, end, from, until }
}

/** What the two texts say in the lines that are drawn. */
function drawnOf(before: string | null, after: string) {
  const { old, now, from, until } = cut(before, after)
  return [old, now].map((lines) =>
    lines
      .slice(from, until(lines))
      .map((line) => (line.endsWith('\n') ? line.slice(0, -1) : `${line}\n`))
      .join(''),
  )
}

/** The one place where two texts differ, as `git diff` shows it. */
export function patchOf(path: string, before: string | null, after: string) {
  const { old, now, start, end, from, until } = cut(before, after)
  const write = (mark: string) => (line: string) =>
    mark +
    exactly(line.replace('\n', '')) +
    (line.endsWith('\n') ? '\n\\ No line break at the end' : '')
  const range = (lines: string[]) => {
    const count = until(lines) - from
    return `${count === 0 ? 0 : from + 1},${count}`
  }
  const name = exactly(path.replace(/^\/+/, '').replaceAll('\n', '⟨000A⟩'))
  return [
    `diff --git a/${name} b/${name}`,
    ...(before === null ? ['new file'] : []),
    `@@ -${range(old)} +${range(now)} @@`,
    ...old.slice(from, start).map(write(' ')),
    ...old.slice(start, old.length - end).map(write('-')),
    ...now.slice(start, now.length - end).map(write('+')),
    ...old.slice(old.length - end, until(old)).map(write(' ')),
  ].join('\n')
}
