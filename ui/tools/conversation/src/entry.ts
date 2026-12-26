import {
  type Block,
  diff,
  type Entry,
  type Evidence,
  type FileChange,
  log,
  plain,
  type Ref,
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
import type { arrivals } from './arriving.ts'
import { button, make, setText } from './make.ts'
import type { replies } from './replies.ts'
import {
  agentStates,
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
  open(address: string): void
  /** Shows what another agent said and did, until `signal` aborts. */
  agent(place: HTMLElement, id: string, signal: AbortSignal): void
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
  /** Makes what can wait until nothing else happens, such as a short diff. */
  prepare?(): Promise<void> | undefined
}

/** A change with at most this many lines is there without a click. */
const shortChange = 40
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
    case 'form':
      return request(first, uses)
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

function said(first: Entry, { open, view, elsewhere, asking, live }: Uses): Drawn {
  const element = article(first.type)
  const words = make('div')
  const along = make('div')
  const below = make('p', 'small quiet')
  element.append(words, along, below)
  let isAlong = false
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
    options.onCode = (code, shown) => answerCode(code, answer, shown)
  }

  function write() {
    block ??= text(words, options)
    block.show(source)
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
        mark && `${marks[mark]}.`,
        // Flab only sends what the person wrote into one of its forms, at the time that they set.
        name === 'Flab' &&
          'Flab sent this at the time that you set. You wrote it earlier, for that.',
        entry.type === 'message' && name !== 'You' && name !== 'Flab' && `${name} wrote this.`,
        entry.type === 'answer' && entry.cut && 'It was very long, and the rest isn’t here.',
      ]
      setText(below, notes.filter(Boolean).join(' '))
      // What went with a message never changes.
      if (entry.type === 'message' && entry.along && !isAlong) {
        isAlong = true
        along.append(...entry.along.map((card) => wentAlong(card, view)))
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
  { title, evidence }: { title: string; evidence: Ref<'flab/evidence'> },
  view: Uses['view'],
) {
  const details = make('details', 'along small')
  details.append(make('summary', 'quiet', `With it: ${visibly(title)}`))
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
  return details
}

/** A line that opens. What is in it is made when somebody opens it, if `fill` is given. */
function fold(element: HTMLElement) {
  const details = make('details')
  const line = make('summary')
  const state = make('span', 'state')
  const title = make('span', 'title')
  const more = make('span', 'more')
  line.append(state, ' ', more, ' ', title)
  details.append(line)
  element.append(details)
  return {
    details,
    /** Its state in words, what it is, and small things about it. */
    say(words: string, name: string, others: (string | undefined | false)[], isBad = false) {
      setText(state, words)
      state.classList.toggle('bad', isBad)
      setText(title, plain(name))
      const text = others.filter(Boolean).join(', ')
      setText(more, text)
      element.setAttribute('aria-label', [words, plain(name), text].filter(Boolean).join(', '))
    },
  }
}

function thought(_: Entry, { open }: Uses): Drawn {
  const element = article('thought')
  const { details, say } = fold(element)
  let source = ''
  let block: Block<string, TextOptions> | undefined
  function write() {
    say('Thought', source.trim().split('\n', 1)[0]?.replaceAll('**', '').slice(0, 200) ?? '', [])
    // While it's folded, nobody needs its drawing with each new word.
    if (details.open) {
      block ??= text(details, { heading: 3, onLink: open })
      block.show(source)
    }
  }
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

function toolCall(first: Entry, uses: Uses): Drawn {
  const element = article('tool')
  const { details, say } = fold(element)
  // One text for all of it, so that searching finds it although it's folded.
  const output = make('pre')
  const all = make('div')
  details.append(output, all)
  const changes = changesIn(element, uses)
  let latest: Entry = first
  let whole = ''

  function show(entry: Entry) {
    if (entry.type !== 'tool') return
    latest = entry
    const { state, exit, seconds: time, title, all_output } = entry
    const isBad = state === 'failed' || state === 'unknown' || Boolean(exit)
    const code = exit === undefined ? undefined : `exit ${exit}`
    say(toolStates[state], title, [code, seconds(time)], isBad)
    const text = entry.output ? plain(entry.output) : ''
    setText(output, text)
    output.hidden = text === ''
    // Something that scrolls has to be reachable with the keyboard.
    output.tabIndex = text.split('\n', 16).length > 15 ? 0 : -1
    details.classList.toggle('empty', !text && !all_output)
    if (all_output && all_output.id !== whole) {
      whole = all_output.id
      all.replaceChildren(
        make('p', 'small quiet', 'This is the end of what it printed.'),
        button('Show all of it', () => void showAll(all_output)),
      )
    }
    changes.show(entry.changes)
  }

  async function showAll(ref: Ref<'flab/evidence'>) {
    all.replaceChildren()
    output.hidden = true
    const lines = log(all, { label: 'All that it printed' })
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
    prepare: changes.prepare,
  }
}

function request(_: Entry, uses: Uses): Drawn {
  const element = article('request')
  const line = make('p')
  const state = make('span', 'state')
  const title = make('span', 'title')
  line.append(state, ' ', title)
  element.append(line)
  const changes = changesIn(element, uses)
  const options = ['Allow', 'Don’t allow']
  const keep = make('button', 'keep', 'Keep as a decision')
  keep.type = 'button'
  let asked: Extract<Entry, { type: 'permission' }> | undefined
  keep.addEventListener('click', () => {
    const answer = options[asked?.state === 'allowed' ? 0 : 1] as string
    if (asked) uses.keep?.(`Allow this: ${plain(asked.title)}?`, options, answer)
  })
  return {
    element,
    show(entry) {
      if (entry.type !== 'permission' && entry.type !== 'form') return
      const words = requestState(entry)
      const by = entry.by && nameOf(entry.by) !== 'You' ? ` by ${nameOf(entry.by)}` : ''
      setText(state, words + by)
      state.classList.toggle('open', entry.state === 'open')
      setText(title, plain(entry.title))
      element.setAttribute('aria-label', `${words}${by}, ${plain(entry.title)}`)
      changes.show(entry.type === 'permission' ? entry.changes : undefined)
      // Only what a person decided just then.
      const isAnswered = entry.state === 'allowed' || entry.state === 'refused'
      const isTheirs = (!entry.by || entry.by.who === 'person') && !('remembered' in entry)
      asked = entry.type === 'permission' && isAnswered && isTheirs ? entry : undefined
      if (asked && uses.keep) element.append(keep)
      else keep.remove()
    },
    add() {},
    prepare: changes.prepare,
  }
}

/** The files that a tool call changed, each as one line, and the short ones open. */
function changesIn(place: HTMLElement, { view }: Uses) {
  let shown = ''
  let waiting: (() => Promise<void>)[] = []

  function one({ path, added, removed, evidence }: FileChange) {
    const details = make('details', 'change')
    const line = make('summary')
    line.append(
      make('span', 'title', plain(path)),
      ' ',
      make('span', 'added', `+${added}`),
      ' ',
      make('span', 'removed', `−${removed}`),
    )
    details.append(line)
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
    if (added + removed <= shortChange) {
      waiting.push(async () => {
        await fill()
        if (isThere) details.open = true
      })
    }
    return details
  }

  return {
    show(changes: FileChange[] = []) {
      const sign = JSON.stringify(changes)
      if (sign === shown) return
      shown = sign
      waiting = []
      for (const old of place.querySelectorAll(':scope > .change')) old.remove()
      place.append(...changes.map(one))
    },
    prepare() {
      if (waiting.length === 0) return
      const now = waiting
      waiting = []
      return Promise.all(now.map((fill) => fill())).then(() => {})
    },
  }
}

function agent(first: Entry, uses: Uses): Drawn {
  const element = article('agent')
  const { details, say } = fold(element)
  const inside = make('div', 'inside')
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
  return {
    element,
    show(entry) {
      if (entry.type !== 'agent') return
      const { state, title } = entry
      const isBad = state === 'failed' || state === 'unknown'
      say(agentStates[state], title || 'Another agent', ['agent', seconds(entry.seconds)], isBad)
    },
    add() {},
  }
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

function note(_: Entry): Drawn {
  const element = article('note')
  const line = make('p', 'small')
  element.append(line)
  return {
    element,
    show(entry) {
      if (entry.type !== 'note') return
      const words = noteOf(entry)
      setText(line, words)
      element.setAttribute('aria-label', words)
    },
    add() {},
  }
}
