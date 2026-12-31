/** What an engine asks for, in Flab's words, and all of what counts, so that nobody allows more than they see. */
import type { Agent, Allows, Covers, Named, Shows } from '@forkline/flab-tool'
import { hunksOf } from '@forkline/flab-tool/diff'
import { exactly, visibly } from '../visibly.ts'

export interface Part {
  label: string
  /** Missing if the label says it all. */
  text?: string
  /** What a person has to know about where it is. */
  notes?: string[]
}

export interface Change {
  /** Its file, if there are several. A single one is among the parts. */
  file?: Part
  /** As the engine wrote it. */
  path: string
  /** As `git diff` shows it. */
  patch: string
  /** It is only a part of the file, and nobody knows which. So its numbers say nothing. */
  isPart?: true
  /** Both texts are the same. */
  isSame?: true
}

export interface Asked {
  /** What it wants to do, such as "run this command". */
  does: string
  /** All that the engine says about it, the most important first. */
  parts: Part[]
  /** What it would write into files. */
  changes: Change[]
  /** What the settings of the tool mean. */
  notes?: string[]
  /** Fields that change nothing about what happens. Everything else is in sight. */
  more?: string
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

/** Who asks. `engine` is the name of the one that the person talks to. */
export const agentIn = (agents: readonly Agent[] | undefined, id: string, engine: string) => {
  if (id === 'main') return engine
  const title = agents?.find((agent) => agent.id === id)?.title
  return title ? `“${visibly(title)}”` : 'an agent that another one started'
}

const isPath = (name: string) => /path|file/i.test(name)
const folders = ['cwd', 'workdir', 'directory']
/**
 * The fields that Flab knows and that change nothing about what happens, so that they can stand
 * behind a press. `description` holds a model's words about its own call, for whoever reads them: no
 * tool of an engine acts on it, and what a yes counts for leaves it out too (`same.rs`). Any other
 * name can mean anything, so it stays in sight.
 */
const idle = ['description']

/** A path as a person reads it. Only what surely is in the folder of the conversation is short. */
function placeOf({ path, short, outside, leads_to, unsure }: Named) {
  // A line break in a name must not look like the end of it.
  const inOneLine = (text: string) => exactly(text).replaceAll('\n', '⟨000A⟩')
  const notes = [
    ...(short === '' ? ['It is the folder of this conversation.'] : []),
    ...(outside ? ['It is outside of the folder of this conversation.'] : []),
    ...(leads_to ? [`It leads to ${inOneLine(leads_to)}`] : []),
    ...(unsure ? ['Flab can’t tell where this leads.'] : []),
  ]
  return { text: inOneLine(short || path), ...(notes.length && { notes }) }
}

/** Whether a title says no more than the tool and a path that the card shows anyway. */
function isOnlyName(title: string, tool: string[], paths: string[]) {
  const name = tool.find((one) => title.toLowerCase().startsWith(one.toLowerCase()))
  const rest = [title, ...(name ? [title.slice(name.length).trim()] : [])]
  return rest.some(
    (one) => one === '' || paths.some((path) => path === one || path.endsWith(`/${one}`)),
  )
}

/**
 * `folder` is where the conversation works, if that is known. `shows` is what the runner wrote down
 * about where its files are.
 */
export function askedOf(
  request: unknown,
  covers: Covers | undefined,
  folder?: string,
  allows?: Allows,
  shows?: Shows,
): Asked {
  const call = fieldsOf(fieldsOf(request).toolCall)
  const { rawInput } = call
  const input = fieldsOf(rawInput)
  const rest = { ...input }
  const parts: Part[] = []
  const { changes, shown, others, hidden } = contentOf(call.content, input)
  const places = listOf(call.locations).flatMap(({ path }) => (isText(path) ? path : []))
  const paths = [...new Set([...places, ...changes.map(({ path }) => path)])]
  const titles = [...new Set([call.title, input.description].filter(isText).map(visibly))]
  const files = filesOf(paths, shows)
  const partOf = (path: string) => {
    const known = shows?.files?.find((one) => one.path === path)
    return known ? placeOf(known) : { text: exactly(path) }
  }
  let does: string
  /** The card shows what it would do, so what changes nothing about it can stand behind a press. */
  let isClear = false
  if (call.kind === 'execute' && isText(input.command)) {
    does = 'run this command'
    isClear = true
    delete rest.command
    if (isText(input.description)) delete rest.description
    const named = folders.find((name) => isText(input[name]))
    parts.push({ label: 'Command', text: exactly(input.command) })
    const where = named ? String(input[named]) : undefined
    if (named) delete rest[named]
    if (shows?.folder?.short === '') parts.push({ label: 'In the folder of this conversation' })
    else if (shows?.folder) {
      const notes = ['Flab doesn’t know in which folder it runs.']
      const place = placeOf(shows.folder)
      parts.push({ label: 'In the folder', ...place, ...(shows.folder.unsure && { notes }) })
    } else if (where || folder)
      parts.push({ label: 'In the folder', text: exactly(where ?? folder ?? '') })
    const beside = paths.filter((path) => path !== where)
    if (shows) {
      for (const one of files.filter(({ path }) => beside.includes(path)))
        parts.push({ label: 'It also names', ...placeOf(one) })
    } else if (beside.length)
      parts.push({ label: 'It also names', text: exactly(beside.join('\n')) })
  } else {
    const verb = { read: 'read', edit: 'change', delete: 'delete', move: 'move' }[String(call.kind)]
    const what = files.length === 1 ? 'this file' : 'these files'
    does = verb && files.length ? `${verb} ${what}` : 'do this'
    if (verb === 'change') isClear = changes.length > 0 && files.length === changes.length
    else isClear = (verb === 'read' || verb === 'delete') && files.length > 0
    if (files.length) {
      // With several changes, each one stands below its own file.
      const alone = files.filter(
        ({ path }) => changes.length < 2 || changes.every((change) => change.path !== path),
      )
      if (shows) for (const one of alone) parts.push({ label: 'File', ...placeOf(one) })
      else if (alone.length)
        parts.push({
          label: alone.length === 1 ? 'File' : 'Files',
          text: exactly(alone.map(({ path }) => path).join('\n')),
        })
      if (changes.length > 1)
        for (const change of changes) change.file = { label: 'File', ...partOf(change.path) }
      // Only what is on the screen already is left out. All that says something else stays.
      const isDrawn = (name: string, text: string) =>
        texts.includes(name) &&
        (shown.names.has(name) || shown.lines.some((one) => one.includes(text)))
      for (const [name, value] of Object.entries(rest)) {
        if (typeof value !== 'string') continue
        const isKnown = isPath(name) && paths.includes(value)
        if (isKnown || isDrawn(name, value)) delete rest[name]
      }
    }
    if (!isText(verb) || !files.length) {
      const tool = [call.name, call.kind].filter(isText).map(exactly)
      if (tool.length)
        parts.push({ label: 'Tool of the engine', text: [...new Set(tool)].join(', ') })
    }
  }
  for (const name of shows?.said ?? []) delete rest[name]
  // What stands below in full isn't quoted above it.
  const whole = parts.map(({ text }) => text)
  const tool = [call.name, call.kind].filter(isText).map(visibly)
  const names = files.flatMap(({ path, short }) => [path, ...(short ? [short] : [])].map(visibly))
  const says = titles.filter(
    (title) => !whole.includes(title) && !(files.length && isOnlyName(title, tool, names)),
  )
  let more: string | undefined
  // Input that is no object, such as one text, has no names to leave out.
  if (input !== rawInput && rawInput !== undefined && rawInput !== null)
    parts.push({ label: 'With', text: textOf(rawInput) })
  else {
    const isIdle = ([name, value]: [string, unknown]) =>
      shows !== undefined && isClear && idle.includes(name) && typeof value === 'string'
    const left = Object.entries(rest)
    const [behind, inSight] = [left.filter(isIdle), left.filter((one) => !isIdle(one))]
    if (inSight.length) parts.push({ label: 'With', text: textOf(Object.fromEntries(inSight)) })
    if (behind.length) more = textOf(Object.fromEntries(behind))
  }
  parts.push(...others)
  if (parts.length === 0 && changes.length === 0) {
    parts.push({ label: 'The engine doesn’t say what. This is all of it', text: textOf(call) })
  }
  return {
    does,
    parts,
    changes,
    says,
    ...(shows?.notes?.length && { notes: shows.notes.map(exactly) }),
    ...(more && { more }),
    ...(covers && { always: alwaysOf(covers, paths.length, allows) }),
    ...(hidden && { hidden }),
  }
}

/**
 * The files of a request, each once. A link and the file that it leads to are two things, for example
 * when both are deleted, so both are there.
 */
const filesOf = (paths: string[], shows: Shows | undefined): Named[] =>
  paths.map((path) => shows?.files?.find((one) => one.path === path) ?? { path })

/** What a tool call brings besides its input: changes, which are drawn, and all else. */
function contentOf(content: unknown, input: Fields) {
  const changes: Change[] = []
  /** The lines of the changes, as far as they are drawn, and the fields that say no more than them. */
  const shown = { lines: [] as string[], names: new Set<string>() }
  const others: Part[] = []
  let hidden: true | undefined
  const alone = content === undefined || content === null ? [] : [content]
  const list = Array.isArray(content) ? content : alone
  for (const item of list) {
    const { type, path, oldText, newText, content: block, _meta } = fieldsOf(item)
    if (type === 'diff' && isText(path) && typeof newText === 'string') {
      const before = typeof oldText === 'string' ? oldText : null
      const said = fieldsOf(_meta)['flab/part']
      // An adapter from before that sent what the tool was given, and didn't say so.
      const isPart = said === true || (said === undefined && isGiven(input, before))
      changes.push({
        path,
        patch: patchOf(path, before, newText, isPart),
        ...(isPart && { isPart }),
        ...(before === newText && { isSame: true }),
      })
      shown.lines.push(...drawnOf(before, newText, isPart))
      if (before !== null && list.length === 1)
        for (const name of namesOf(input, before, newText)) shown.names.add(name)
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

/** What the tools of engines call the text before and after a change. */
const pairs = [
  ['oldString', 'newString'],
  ['old_string', 'new_string'],
  ['oldText', 'newText'],
  ['old_text', 'new_text'],
] as const

/** Whether this is what the tool was given to look for, and so maybe not the whole file. */
const isGiven = (input: Fields, before: string | null) =>
  isText(before) && pairs.some(([old]) => input[old] === before)

/**
 * The fields that say the same as a whole change that is drawn, although not all of their lines are:
 * those far from the change stay the same.
 */
function namesOf(input: Fields, before: string, after: string) {
  if (before === after) return []
  const names: string[] = input.content === after ? ['content'] : []
  for (const [one, other] of pairs) {
    const [old, now] = [input[one], input[other]]
    if (!isText(old) || typeof now !== 'string') continue
    // Without a new text, an engine can take the end of the line away too.
    for (const from of now === '' ? [old, `${old}\n`] : [old])
      if (before.replace(from, () => now) === after || before.replaceAll(from, () => now) === after)
        names.push(one, other)
  }
  return names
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

/**
 * Flab decides what a yes covers when the request comes, and says it in these words: a short one for
 * the button, and the whole rule, which stands above it. See
 * `docs/decisions/0055-where-a-conversation-works.md#what-allow-here-is-for`.
 */
function alwaysOf(covers: Covers, count: number, allows: Allows | undefined) {
  if (allows) {
    // A name in it can come from an agent, and be as long as that likes.
    const short = exactly(allows.short)
    const cut = short.length > 40 ? `${short.slice(0, 39)}…` : short
    return { button: `Allow ${cut} here`, means: exactly(allows.rule) }
  }
  // A runner from before that has only these.
  const files = count === 1 ? 'this file' : 'these files'
  const means: Partial<Record<Covers, string>> = {
    command: 'Exactly this command',
    read: `Reading ${files}, and not changing`,
    change: `Any change to ${files}`,
  }
  return { button: 'Allow here', means: means[covers] ?? 'Exactly this' }
}

/** One line for a list of what is allowed. */
export function allowedOf(request: unknown, covers: Covers) {
  const { parts } = askedOf(request, covers)
  const verbs: Partial<Record<Covers, string>> = { command: 'Run', read: 'Read', change: 'Change' }
  return { verb: verbs[covers] ?? 'Do', parts }
}

/** The lines of a text. One without an end has a line break here, which no other line can have. */
function linesOf(text: string | null) {
  if (text === null || text === '') return []
  const lines = text.split('\n')
  const last = lines.pop()
  return last ? [...lines, `${last}\n`] : lines
}

/** The lines of both texts. Nobody knows what comes after a part, so nothing is said about its end. */
function sidesOf(before: string | null, after: string, isPart: boolean) {
  if (!isPart) return [linesOf(before), linesOf(after)] as const
  const [old, now] = [before, after].map((text) => (text ? text.split('\n') : []))
  if (old?.at(-1) === '' && now?.at(-1) === '') for (const lines of [old, now]) lines.pop()
  return [old ?? [], now ?? []] as const
}

/** What the two texts say in the lines that are drawn, for each place. */
function drawnOf(before: string | null, after: string, isPart: boolean) {
  const places: { old: string; now: string }[] = []
  for (const line of hunksOf(...sidesOf(before, after, isPart))) {
    const place = places.at(-1)
    if (line.startsWith('@@')) places.push({ old: '', now: '' })
    else if (place) {
      const text = line.endsWith('\n') ? line.slice(1, -1) : `${line.slice(1)}\n`
      if (line[0] !== '+') place.old += text
      if (line[0] !== '-') place.now += text
    }
  }
  return places.flatMap(({ old, now }) => [old, now])
}

/** The places where two texts differ, as `git diff` shows them. */
export function patchOf(path: string, before: string | null, after: string, isPart = false) {
  const write = (line: string) =>
    exactly(line.replace('\n', '')) + (line.endsWith('\n') ? '\n\\ No line break at the end' : '')
  const name = exactly(path.replace(/^\/+/, '').replaceAll('\n', '⟨000A⟩'))
  return [
    `diff --git a/${name} b/${name}`,
    ...(before === null ? ['new file'] : []),
    ...hunksOf(...sidesOf(before, after, isPart), write),
  ].join('\n')
}
