import {
  type AgentStop,
  type Block,
  type Conversation,
  diff,
  type Entry,
  type Evidence,
  type FileChange,
  log,
  plain,
  type Ref,
  saidOfStop,
  sayOperation,
  setPrinted,
  type TextOptions,
  text,
  type View,
  visibly,
} from '@forkline/flab-tool'
import {
  type Answer,
  type Asking,
  answerCode,
  answered,
  type Lives,
} from '@forkline/flab-tool/answer'
import { actsOf, type Goes } from './acts.ts'
import type { arrivals } from './arriving.ts'
import { isCode, showCode } from './code.ts'
import { copyButton } from './copy.ts'
import type { fileLinks } from './files.ts'
import { button, make, setText } from './make.ts'
import { picturesOf } from './pictures.ts'
import { tablePiece } from './piece.ts'
import { isPerson, type replies } from './replies.ts'
import { type Did, did, type What } from './runs.ts'
import {
  agentStates,
  allowedBy,
  answersOf,
  joined,
  marks,
  nameOf,
  noteOf,
  reports,
  requestState,
  seconds,
  toolStates,
} from './words.ts'

export interface Uses {
  arrivals: ReturnType<typeof arrivals>
  replies: typeof replies
  /** How a press in an answer gets into Flab's field. Without it, there is nothing to press. */
  asking?: Asking | undefined
  /** Asks Flab for the blocks of an answer that have a query. Without it, they are only shown. */
  live?: Lives | undefined
  view: View
  /** Gives a picture of a message. */
  picture(id: string): Promise<Blob>
  /** Aborts when this conversation isn't shown any more. */
  signal: AbortSignal
  open(address: string): void
  /** Stops this one agent and those below it. Only for a conversation of this computer. */
  stop?: ((agent: string) => Promise<{ result: string; reason?: string }>) | undefined
  /** Shows what another agent said and did, until `signal` aborts. */
  agent(place: HTMLElement, id: string, signal: AbortSignal): void
  /** Calls `hear` with what the conversation says beside its entries, now and after each change. */
  head(hear: (now: Conversation) => void): void
  /** What one can do at a message of one's own. Without it, there is nothing at them. */
  goes?: Goes | undefined
  /** Leads from the names of files in an answer to what was changed in them. */
  files?: ReturnType<typeof fileLinks> | undefined
  /** It goes on elsewhere, so each answer says when it was. */
  elsewhere?: boolean
  /** Opens Flab's form for a decision of the product: a question, its options and the answer. */
  keep?: ((question: string, options: string[], answer: string) => void) | undefined
}

/** One entry on the screen. */
export interface Drawn {
  element: HTMLElement
  /** All that it says now. */
  show(entry: Entry): void
  /** More text at its end. */
  add(text: string): void
  /** Whether more of it can still come, for an answer. */
  arriving?(is: boolean): void
  /** The first message of a person after it, for an answer. */
  replied?(reply: string): void
}

/** Draws what an entry only has when somebody opens it, for who searches in it. */
export const fills = new WeakMap<Element, () => void>()

type Permission = Extract<Entry, { type: 'permission' }>

/** Says at a step that somebody allowed it, so that the request needs no line of its own. */
export const allowances = new WeakMap<Element, (permission: Permission) => void>()
/** Shortens the line of a failure that the answer before it has told already. */
export const shortens = new WeakMap<Element, () => void>()

/** Bytes of a long output that are read at once. */
const mostOutput = 2_000_000

export function draw(first: Entry, uses: Uses): Drawn {
  switch (first.type) {
    case 'message':
    case 'answer':
      return said(first, uses)
    case 'thought':
      return thought(first, uses)
    case 'tool':
      return toolCall(first, uses)
    case 'permission':
      return request(first, uses)
    case 'form':
      return form(first, uses)
    case 'agent':
      return agent(first, uses)
    case 'report':
      return report(first, uses)
    default:
      return note(first)
  }
}

function article(type: string) {
  const element = make('article', type)
  // The keys lead from one to the next. See `main.ts`.
  element.tabIndex = -1
  return element
}

const timeOf = (at: string) =>
  new Date(at).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })

function said(first: Entry, uses: Uses): Drawn {
  const { open, view, picture, signal, elsewhere, asking, live, goes, head } = uses
  const element = article(first.type)
  const words = make('div')
  const along = make('div')
  const below = make('p', 'small quiet')
  element.append(words, along, below)
  let isAlong = false
  let pictures: HTMLElement | undefined
  let source = ''
  let block: Block<string, TextOptions> | undefined
  const answer: Answer = { arriving: false, asking, live }
  answer.written = first.at
  const options: TextOptions = {
    heading: 3,
    onLink: open,
    empty: '…',
    answer: first.type === 'answer',
  }
  // Only what an agent answers is ever drawn, not what a person wrote.
  if (first.type === 'answer') {
    options.onCode = (code, shown) =>
      answerCode(code, answer, isCode(shown) ? undefined : shown) ?? showCode(code, shown)
    options.drawCode = (source, language) => showCode({ source, language })
    options.drawTable = tablePiece
    // Only the last one of a turn shows it. See `folding.ts`.
    const row = make('div', 'whole')
    row.append(
      copyButton('Copy the answer', () => ({ text: source })),
      make('time', 'quiet', timeOf(first.at)),
    )
    element.append(row)
  }

  // One that was added to a turn is a part of it, and no place to go back to.
  if (goes && first.type === 'message' && isPerson(first.by) && !first.added && !first.mark)
    head(actsOf(element, { id: first.id, at: timeOf(first.at) }, () => source, goes))

  function write() {
    block ??= text(words, options)
    block.show(source)
    if (first.type === 'answer') uses.files?.mark(words)
  }

  return {
    element,
    show(entry) {
      if (entry.type !== 'message' && entry.type !== 'answer') return
      const name = entry.type === 'message' ? nameOf(entry.by) : 'Answer'
      element.setAttribute('aria-label', `${name}, ${timeOf(entry.at)}`)
      const mark = entry.type === 'message' && entry.mark
      element.classList.toggle('unlisted', Boolean(mark))
      const notes = [
        elsewhere && timeOf(entry.at),
        mark && (marks[mark].endsWith('…') ? marks[mark] : `${marks[mark]}.`),
        // Flab only sends what the person wrote into one of its forms, at the time that they set.
        name === 'Flab' &&
          'Flab sent this at the time that you set. You wrote it earlier, for that.',
        entry.type === 'message' && name !== 'You' && name !== 'Flab' && `${name} wrote this.`,
        entry.type === 'message' && entry.added && joined[entry.added],
        entry.type === 'answer' && entry.cut && 'It was very long, and the rest isn’t here.',
      ]
      setText(below, notes.filter(Boolean).join(' '))
      // What went with a message never changes.
      if (entry.type === 'message' && entry.along && !isAlong) {
        isAlong = true
        along.append(...entry.along.map((card) => wentAlong(card, view)))
        // It can be only comments.
        if (entry.along.some(({ comment }) => comment)) words.hidden = entry.text === ''
      }
      if (entry.type === 'message' && entry.pictures?.length && !pictures) {
        pictures = picturesOf(entry.pictures, picture, signal)
        element.prepend(pictures)
        // It can be only pictures.
        words.hidden = entry.text === ''
      }
      if (entry.text === source && block) return
      source = entry.text
      write()
    },
    add(more) {
      source += more
      write()
    },
    replied(reply) {
      answer.reply = reply
      answered(words, reply)
    },
    arriving(is) {
      if (is === answer.arriving) return
      answer.arriving = is
      // Only a block that isn't drawn can look different then. Other answers aren't read again.
      if (words.querySelector('[data-state=drawing], [data-state=wrong]')) write()
    },
  }
}

/** Something that went with a message. Its text is read when somebody opens it, word for word. */
function wentAlong(
  { title, evidence, comment }: { title: string; evidence: Ref<'flab/evidence'>; comment?: string },
  view: Uses['view'],
) {
  const details = make('details', 'along small')
  const named = visibly(title)
  // A comment is what the person says, so it's in view. What it is on opens with a press.
  const summary = make('summary', 'quiet', comment ? named : `With it: ${named}`)
  details.append(summary)
  const whole = comment ? make('div', 'comment') : details
  if (comment) whole.append(details, make('p', '', visibly(comment)))
  const exact = make('pre')
  let isThere = false
  details.addEventListener('toggle', async () => {
    if (!details.open || isThere) return
    isThere = true
    details.append(exact)
    try {
      const read: Evidence = await view.read(evidence)
      if (read.type === 'log') exact.textContent = visibly(read.text)
    } catch (error) {
      isThere = false
      exact.textContent = `It can’t be read. ${(error as Error).message}`
    }
  })
  return whole
}

/** A picture before a line, which `style.css` draws. */
type Mark = 'read' | 'edit' | 'run' | 'find' | 'web' | 'show' | 'agent' | 'thought' | 'other'

interface Line {
  mark: Mark
  /** Its state in words. The eye only gets them if something is wrong, and a screen reader always. */
  state: string
  isBad?: boolean
  works?: boolean
  asks?: boolean
  /** What was done, such as "Read", before the name of what it was done to. */
  verb?: string | undefined
  title: string
  /** All of the title, for who can't see that it is short for something. */
  whole?: string
  /** Small things about it, at the right. */
  more?: (string | undefined | false)[]
}

/** One line that says one step, and opens. What is in it is made when somebody opens it. */
function step(element: HTMLElement) {
  const details = make('details')
  const line = make('summary')
  const state = make('span', 'state')
  const verb = make('span')
  const title = make('span', 'title')
  const others = make('span', 'others')
  const more = make('span', 'more')
  const words = make('span', 'step')
  words.append(state, ' ', verb, title, others)
  line.append(words, ' ', more)
  details.append(line)
  element.append(details)
  return {
    details,
    others,
    say({
      mark,
      state: says,
      isBad,
      works,
      asks,
      verb: did,
      title: name,
      whole,
      more: small,
    }: Line) {
      element.dataset.mark = mark
      element.classList.toggle('works', works === true)
      element.classList.toggle('bad', isBad === true)
      element.classList.toggle('asks', asks === true)
      setText(state, says)
      setText(verb, did ? `${did} ` : '')
      title.classList.toggle('name', did !== undefined)
      setText(title, plain(name))
      const text = (small ?? []).filter(Boolean).join(' · ')
      setText(more, text)
      element.setAttribute(
        'aria-label',
        [says, [did, plain(whole ?? name)].filter(Boolean).join(' '), text]
          .filter(Boolean)
          .join(', '),
      )
    },
  }
}

function thought(_: Entry, { open }: Uses): Drawn {
  const element = article('thought')
  const { details, say } = step(element)
  let source = ''
  let block: Block<string, TextOptions> | undefined
  function write() {
    const first = source.trim().split('\n', 1)[0]?.replaceAll('**', '').slice(0, 200) ?? ''
    say({ mark: 'thought', state: 'Thought', title: first })
    // While it's folded, nobody needs its drawing with each new word.
    if (details.open || block) fill()
  }
  function fill() {
    block ??= text(details, { heading: 3, onLink: open })
    block.show(source)
  }
  fills.set(element, fill)
  details.addEventListener('toggle', write)
  return {
    element,
    show(entry) {
      if (entry.type !== 'thought') return
      source = entry.text
      write()
    },
    add(more) {
      source += more
      write()
    },
  }
}

/** What an engine calls its kinds of tools, in Flab's words: while it goes on, and after. */
const verbs: Record<string, [Mark, string, string]> = {
  read: ['read', 'Reads', 'Read'],
  edit: ['edit', 'Changes', 'Changed'],
  delete: ['edit', 'Removes', 'Removed'],
  move: ['edit', 'Moves', 'Moved'],
}
const marksOf: Record<string, Mark> = { execute: 'run', search: 'find', fetch: 'web' }
const whats: Partial<Record<Mark, What>> = {
  read: 'read',
  edit: 'change',
  run: 'run',
  find: 'find',
  web: 'web',
}
const sumOf = (changes: FileChange[], which: 'added' | 'removed') =>
  changes.reduce((sum, change) => sum + change[which], 0)

/** What a step did, for the line that says several of them. */
function didOf(entry: Extract<Entry, { type: 'tool' }>, mark: Mark): Did {
  const { changes = [], path, picture, operation } = entry
  const files = changes.map(({ path }) => path)
  // The same page as wide as a phone and as a desktop is one page.
  if (picture) return { what: 'look', paths: [picture.name || picture.id], joins: false }
  // It wanted to look, and there was nothing to see.
  if (operation === 'look_at_page') return { what: 'use', joins: false }
  return {
    what: files.length > 0 ? 'change' : (whats[mark] ?? 'use'),
    paths: files.length > 0 ? files : path ? [path] : [],
    added: sumOf(changes, 'added'),
    removed: sumOf(changes, 'removed'),
    joins: false,
  }
}

/** The button for what the person decided about a request. */
function keepButton(asked: () => Permission | undefined, uses: Uses) {
  const options = ['Allow', 'Don’t allow']
  const keep = button('Keep as a decision', () => {
    const now = asked()
    if (!now) return
    const answer = options[now.state === 'allowed' ? 0 : 1] as string
    uses.keep?.(`Allow this: ${plain(now.title)}?`, options, answer)
  })
  keep.className = 'keep'
  return keep
}

/** Whether the person decided it just then, and not another one or a rule from before. */
const isTheirs = ({ by, remembered }: Permission) => (!by || by.who === 'person') && !remembered

const size = (bytes: number) =>
  bytes < 1_024 ? `${bytes} bytes` : `${Math.round(bytes / 1_024)} KB`
const fileOf = (path: string) => path.split('/').findLast(Boolean) ?? path

function toolCall(first: Entry, uses: Uses): Drawn {
  const element = article('tool')
  const { details, say } = step(element)
  /** What it did exactly, where the line only has the engine's words for it, or a part of them. */
  const exact = make('pre', 'exact')
  // One text for all of it, so that searching finds it although it's folded.
  const output = make('pre')
  const all = make('div')
  details.append(exact, output, all)
  const changes = changesIn(element, uses)
  let allowed: Permission | undefined
  allowances.set(element, (permission) => {
    if (JSON.stringify(permission) === JSON.stringify(allowed)) return
    allowed = permission
    show(latest)
  })
  const keep = keepButton(() => allowed, uses)
  let latest: Entry = first
  /** The page that the agent looked at. */
  let looked: HTMLElement | undefined
  let whole = ''
  let tools: Conversation['tools']
  let listens = false
  /** The title of a tool is only in the conversation, and can come after the step. */
  function listen() {
    listens = true
    uses.head((now) => {
      if (JSON.stringify(tools) === JSON.stringify(now.tools)) return
      tools = now.tools
      show(latest)
    })
  }

  function show(entry: Entry) {
    if (entry.type !== 'tool') return
    latest = entry
    const { state, exit, seconds: time, title, kind = '', command, path, all_output } = entry
    const isBad = state === 'failed' || state === 'unknown' || Boolean(exit)
    const works = state === 'pending' || state === 'in_progress'
    if (entry.operation && entry.about !== undefined && !listens) listen()
    const own = sayOperation(entry, tools)
    const [mark, does, done]: [Mark, string?, string?] = own
      ? [own.kind, own.verb, own.verb]
      : (path && verbs[kind]) || [marksOf[kind] ?? 'other']
    // A file that is done with says less than the time that it took, which is next to nothing.
    const isLong = time !== undefined && time >= 1
    say({
      mark,
      state: toolStates[state],
      isBad,
      works,
      verb: works ? does : done,
      title: own ? (own.title ?? '') : done && path ? fileOf(path) : title,
      whole: own ? (own.title ?? '') : done && path ? path : title,
      more: [
        allowed && allowedBy(allowed),
        exit ? `exit ${exit}` : (state === 'unknown' || state === 'stopped') && toolStates[state],
        isLong && seconds(time),
        own?.kind === 'read' &&
          state === 'completed' &&
          !entry.picture &&
          entry.bytes !== undefined &&
          size(entry.bytes),
      ],
    })
    const whatExactly = command ?? (done ? path : undefined) ?? title
    setText(exact, plain(whatExactly))
    // The engine's name for an operation of Flab is for the agent.
    exact.hidden =
      own !== undefined ||
      (plain(whatExactly) === plain(title) && !title.includes('\n') && title.length < 60)
    const text = entry.output ? plain(entry.output) : ''
    // Where only the end of it is here, or more may come, an address there may be a part of one.
    setPrinted(output, text, uses.open, { start: Boolean(all_output), end: works })
    output.hidden = text === ''
    if (entry.picture && !looked) {
      looked = picturesOf([entry.picture], uses.picture, uses.signal)
      details.prepend(looked)
    }
    // Something that scrolls has to be reachable with the keyboard.
    output.tabIndex = text.split('\n', 16).length > 15 ? 0 : -1
    // Its files say all of it, each in a line of its own.
    details.hidden = done !== undefined && state === 'completed' && (entry.changes?.length ?? 0) > 0
    if (works) did.delete(element)
    else did.set(element, { ...didOf(entry, mark), joins: state === 'completed' && !isBad && !own })
    const canKeep = allowed !== undefined && isTheirs(allowed) && uses.keep !== undefined
    if (canKeep && !details.hidden) details.append(keep)
    else keep.remove()
    if (all_output && all_output.id !== whole) {
      whole = all_output.id
      all.replaceChildren(
        make('p', 'small quiet', 'This is the end of what it printed.'),
        button('Show all of it', () => void showAll(all_output)),
      )
    }
    changes.show(entry.changes, allowed && [allowedBy(allowed), canKeep ? keep : undefined])
  }

  async function showAll(ref: Ref<'flab/evidence'>) {
    all.replaceChildren()
    output.hidden = true
    const lines = log(all, { label: 'All that it printed', onLink: uses.open })
    try {
      let next: number | undefined = 0
      while (next !== undefined && next < mostOutput) {
        const part: Evidence = await uses.view.read(ref, next)
        const text = part.type === 'log' ? part.text : part.type === 'check' ? part.log : part.patch
        if (next === 0) lines.show(text)
        else lines.add(text)
        next = part.next
      }
      if (next !== undefined) all.append(make('p', 'small quiet', 'The rest is too long for here.'))
      else if (latest.type === 'tool') {
        lines.change({ ended: latest.state !== 'pending' && latest.state !== 'in_progress' })
      }
    } catch (error) {
      lines.fail(`It can’t be read. ${(error as Error).message}`, '', () => void showAll(ref))
    }
  }

  return {
    element,
    show,
    add(more) {
      if (latest.type === 'tool') show({ ...latest, output: (latest.output ?? '') + more })
    },
  }
}

function request(_: Entry, uses: Uses): Drawn {
  const element = article('request')
  const line = make('p')
  const state = make('span', 'state')
  const title = make('span', 'title')
  line.append(state, ' ', title)
  element.append(line)
  // Of what was refused, no other line says what it would have been.
  const changes = changesIn(element, uses)
  let asked: Permission | undefined
  const keep = keepButton(() => asked, uses)
  return {
    element,
    show(entry) {
      if (entry.type !== 'permission' && entry.type !== 'form') return
      const words = requestState(entry)
      setText(state, words)
      // Flab asks it below, and only there.
      element.classList.toggle('open', entry.state === 'open' && !uses.elsewhere)
      element.classList.toggle('before', 'remembered' in entry && entry.remembered === true)
      setText(title, plain(entry.title))
      element.setAttribute('aria-label', `${words}, ${plain(entry.title)}`)
      const isRefused = entry.type === 'permission' && entry.state === 'refused'
      changes.show(isRefused ? entry.changes : undefined)
      // Only what a person decided just then.
      const isAnswered = entry.state === 'allowed' || entry.state === 'refused'
      asked = entry.type === 'permission' && isAnswered && isTheirs(entry) ? entry : undefined
      if (asked && uses.keep) element.append(keep)
      else keep.remove()
    },
    add() {},
  }
}

/**
 * What an agent asked with its own words, and the answer behind it. One line for each question, at
 * the place where it was asked. While it is open, Flab asks it below.
 */
function form(first: Entry, uses: Uses): Drawn {
  const asked = request(first, uses)
  const { element } = asked
  const centred = [...element.childNodes]
  return {
    ...asked,
    show(entry) {
      if (entry.type !== 'form') return
      const lines = answersOf(entry)
      element.classList.toggle('answered', lines.length > 0)
      if (lines.length === 0) {
        element.replaceChildren(...centred)
        asked.show(entry)
        return
      }
      const by = nameOf(entry.by)
      const state = `${requestState(entry)}:`
      element.classList.remove('open')
      element.setAttribute(
        'aria-label',
        [state, ...lines.map(({ question, answer }) => `${question} ${answer}`)].join(' '),
      )
      element.replaceChildren(
        ...lines.map(({ question, answer, isNone }) => {
          const line = make('p')
          line.append(
            make('span', 'quiet', question),
            ' ',
            make('bdi', isNone ? 'quiet' : 'reply', answer),
          )
          return line
        }),
      )
      // Somebody else than the person can answer in their place.
      if (by !== 'You') element.append(make('p', 'small quiet', `${by} answered this.`))
    },
  }
}

/** The files that a tool call changed, each as one line that opens to the change. */
function changesIn(place: HTMLElement, { view }: Uses) {
  let shown = ''

  function one(
    { path, new: isNew, added, removed, evidence }: FileChange,
    [allowed, keep]: [string?, HTMLElement?],
  ) {
    const details = make('details', 'change')
    const line = make('summary')
    const words = make('span', 'step', isNew ? 'Wrote ' : 'Changed ')
    const name = make('b', 'title name', plain(fileOf(path)))
    name.title = plain(path)
    words.append(name)
    const count = [added > 0 && `+${added}`, removed > 0 && `−${removed}`].filter(Boolean)
    const more = [allowed, count.join(' ')].filter(Boolean).join(' · ')
    line.append(words, ' ', make('span', 'more', more))
    line.setAttribute('aria-label', `${isNew ? 'Wrote' : 'Changed'} ${plain(path)}, ${more}`)
    details.append(line)
    if (keep) details.append(keep)
    let isThere = false
    async function fill() {
      if (isThere) return
      isThere = true
      const block = diff(details, { label: plain(path), files: false, short: true })
      try {
        const read = await view.read(evidence)
        if (read.type !== 'diff') return
        block.show(read.patch)
        // Only the first part of a very long one is here.
        if (read.next !== undefined)
          details.append(make('p', 'small quiet', 'The rest is too long for here.'))
      } catch (error) {
        isThere = false
        block.remove()
        details.append(make('p', 'small', `It can’t be read. ${(error as Error).message}`))
      }
    }
    details.addEventListener('toggle', () => {
      if (details.open) void fill()
    })
    return details
  }

  return {
    /** `said`: that it was allowed, and what one can do about that. */
    show(changes: FileChange[] = [], said: [string?, HTMLElement?] = []) {
      const sign = JSON.stringify([changes, said[0], said[1] !== undefined])
      if (sign === shown) return
      shown = sign
      for (const old of place.querySelectorAll(':scope > .change')) old.remove()
      // The last file has what is about all of them.
      const last = changes.length - 1
      place.append(
        ...changes.map((change, at) =>
          one(change, [at === last ? said[0] : '', at === last ? said[1] : undefined]),
        ),
      )
    },
  }
}

function agent(first: Entry, uses: Uses): Drawn {
  const element = article('agent')
  const { details, say } = step(element)
  let latest = first
  const inside = make('div', 'inside')
  if (first.type === 'agent') element.dataset.agent = first.id
  details.append(inside)
  let following: AbortController | undefined
  // Only while somebody looks at it, so that a busy one in the background costs nothing.
  details.addEventListener('toggle', () => {
    following?.abort()
    following = undefined
    if (!details.open || first.type !== 'agent') return
    following = new AbortController()
    inside.replaceChildren()
    uses.agent(inside, first.id, following.signal)
  })
  /** What asks is open in the conversation, and its own state doesn’t have to say it. */
  let asksNow = false
  /** "Stop" for this one alone, and what came of it. It stays in sight while the entry is closed. */
  const control = make('div', 'stop-one')
  const button = make('button', '', 'Stop')
  button.type = 'button'
  const came = make('span', 'small')
  came.setAttribute('role', 'status')
  control.append(button, came)
  element.append(control)
  button.hidden = control.hidden = true
  /** Why the latest press came to nothing. */
  let failed = ''
  let stop: AgentStop | undefined
  let mayStop = false
  function paintStop() {
    button.hidden = !mayStop
    setText(came, stop ? saidOfStop(stop) : failed)
    control.hidden = !mayStop && !came.textContent
  }
  button.onclick = async () => {
    if (first.type !== 'agent' || button.disabled) return
    button.disabled = true
    failed = ''
    paintStop()
    const answer = await uses.stop?.(first.id)
    button.disabled = false
    if (answer?.result === 'refused' || answer?.result === 'unknown')
      failed = answer.reason ?? 'It didn’t work.'
    paintStop()
  }
  uses.head(({ open = [], agents = [] }) => {
    const now = first.type === 'agent' ? agents.find(({ id }) => id === first.id) : undefined
    // The keyboard stays in the entry.
    const had = button.matches(':focus')
    mayStop = !!uses.stop && now?.can.includes('stop') === true
    stop = now?.stop
    paintStop()
    if (had && button.hidden) element.focus()
    const asks = first.type === 'agent' && open.some(({ agent }) => agent === first.id)
    if (asks === asksNow) return
    asksNow = asks
    show(latest)
  })
  function show(entry: Entry) {
    latest = entry
    if (entry.type !== 'agent') return
    const { title } = entry
    button.setAttribute('aria-label', `Stop ${plain(title || 'Another agent')}`)
    const state = asksNow ? 'asking' : entry.state
    const isBad = state === 'failed' || state === 'unknown'
    say({
      mark: 'agent',
      state: agentStates[state],
      isBad,
      works: ['queued', 'starting', 'working', 'waiting'].includes(state),
      asks: state === 'asking',
      title: title || 'Another agent',
      more: [
        (isBad || state === 'asking' || state === 'waiting' || state === 'stopped') &&
          agentStates[state],
        entry.seconds !== undefined && entry.seconds >= 1 && seconds(entry.seconds),
      ],
    })
  }
  return { element, show, add() {} }
}

/** What the service says about some work. It is never a check that Flab has seen pass. */
function report(_: Entry, { open }: Uses): Drawn {
  const element = article('report')
  const line = make('p', 'small')
  const said = make('div')
  element.append(line, said)
  let block: Block<string, TextOptions> | undefined
  return {
    element,
    show(entry) {
      if (entry.type !== 'report') return
      const { what, title, state, url, by, text: words } = entry
      const head = [
        `${plain(by)} says: ${reports[what]}`,
        state && plain(state),
        title && plain(title),
      ]
        .filter(Boolean)
        .join(' · ')
      setText(line, head)
      if (url) {
        const link = make('button', 'link', 'Open it')
        link.type = 'button'
        link.onclick = () => open(url)
        line.append(' ', link)
      }
      element.setAttribute('aria-label', head)
      if (!words) return
      block ??= text(said, { heading: 3, onLink: open })
      block.show(words)
    },
    add() {},
  }
}

function note(first: Entry): Drawn {
  // What was left behind is a line that opens. See `left.ts`.
  const isBack = first.type === 'note' && first.what === 'went_back' && first.since !== undefined
  const element = article(isBack ? 'back' : 'note')
  const place = make('p', 'small')
  const line = make('span')
  place.append(line)
  element.append(place)
  let isTold = false
  let latest = first
  shortens.set(element, () => {
    if (isTold) return
    isTold = true
    drawn.show(latest)
  })
  const drawn: Drawn = {
    element,
    show(entry) {
      latest = entry
      if (entry.type !== 'note') return
      const words = noteOf(isTold ? { ...entry, text: '' } : entry)
      // What went wrong is a line that one looks for, and not one between two parts.
      element.classList.toggle(
        'wrong',
        [
          'turn_failed',
          'interrupted',
          'session_lost',
          'branch_failed',
          'no_tools',
          'back_failed',
          'aside_failed',
        ].includes(entry.what),
      )
      // The line above the first message says it. See `begun.ts`.
      element.hidden = entry.what === 'aside'
      setText(line, words)
      element.setAttribute('aria-label', words)
    },
    add() {},
  }
  return drawn
}
