/**
 * The notes of a goal, and what is new on it since the person looked. A tool can only read them, so
 * each thing that changes them opens Flab's own form. Anybody who works on the goal may have written
 * them, so they are shown as text.
 */
import {
  type Asker,
  type ConversationSummary,
  type DiffBlock,
  diff,
  type Notes,
  patchOf,
  type Ref,
  type RunSummary,
  visibly,
  type Work,
} from '@forkline/flab-tool'
import { time } from './words.ts'

/** What the person had on the screen: the revision of the notes, and when. */
export interface Mark {
  revision: number
  at: number
}

/**
 * What is new is what came after `since`. It stays all day, also after a reload, so nobody has to say
 * that they have seen it. The next day it starts from what they saw last.
 */
export interface Looked {
  day: string
  since: Mark
  seen: Mark
}

export function look(before: Looked | undefined, revision: number, now = Date.now()): Looked {
  const day = new Date(now).toDateString()
  const seen = { revision, at: now }
  // Somebody who never looked has seen nothing.
  if (!before) return { day, since: { revision: 0, at: 0 }, seen }
  if (before.day !== day) return { day, since: before.seen, seen }
  return { ...before, seen }
}

export interface Shown {
  work: Work
  notes: Notes | undefined
  /** Versions older than those of `notes`, to reach what was seen. */
  older: NonNullable<Notes['versions']>
  looked: Looked | undefined
  /** Why the notes can't be read. They aren't empty then. */
  unread: string | undefined
  below: Work[]
  /** Those that work on it or on one below it. */
  talks: ConversationSummary[]
  /** Of it and of those below it. */
  runs: RunSummary[]
}

interface Doing {
  show(ref: Ref): void
  form(show: 'text' | 'writers' | 'versions'): void
}

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, words = '', className = '') => {
  const element = document.createElement(tag)
  element.textContent = words
  element.className = className
  return element
}

const conversation = (id: string): Ref => ({ connection: 'local', kind: 'flab/conversation', id })

export function notesParts(doing: Doing) {
  const news = make('section')
  news.id = 'news'
  news.setAttribute('aria-label', 'What is new')
  const notes = make('section')
  notes.id = 'notes'

  /** Keyed, so that what the keyboard is on can be found again after it was made anew. */
  const button = (key: string, words: string, onclick: () => unknown, className = '') => {
    const element = make('button', words, className)
    element.type = 'button'
    element.dataset.key = key
    element.onclick = onclick
    return element
  }

  /** Makes a part anew only if it says something else, so nothing moves under a finger. */
  function swap(part: HTMLElement, sign: unknown, build: () => Node[]) {
    const now = JSON.stringify(sign)
    if (part.dataset.sign === now) {
      part.hidden = !part.firstChild
      return
    }
    part.dataset.sign = now
    const at = document.activeElement
    const key = part.contains(at) ? (at as HTMLElement).dataset.key : undefined
    const nodes = build()
    part.replaceChildren(...nodes)
    part.hidden = nodes.length === 0
    if (key) part.querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)?.focus()
  }

  const titleOf = (talks: ConversationSummary[], id: string) =>
    talks.find(({ ref }) => ref.id === id)?.title

  /** Who did it, with the way to the conversation. */
  function who(key: string, by: Asker | undefined, talks: ConversationSummary[]): Node[] {
    if (by?.who === 'person') return [document.createTextNode('you')]
    if (by?.who !== 'agent' || !('conversation' in by))
      return [document.createTextNode('someone Flab doesn’t know')]
    const title = titleOf(talks, by.conversation)
    const words = title ? `“${visibly(title)}”` : 'a conversation'
    const link = button(key, words, () => doing.show(conversation(by.conversation)), 'link')
    link.setAttribute('aria-label', `Open the conversation ${title ? words : ''}`.trim())
    return [document.createTextNode('an agent in '), link]
  }

  let difference: DiffBlock | undefined

  /** The notes as they were at `since`, or the oldest that is known if that is further back. */
  function textAt(all: NonNullable<Notes['versions']>, revision: number, isAll: boolean) {
    const known = all.find((one) => one.revision <= revision)
    if (known) return { text: known.text, isAll: true }
    return isAll ? { text: '', isAll: true } : { text: all.at(-1)?.text ?? '', isAll: false }
  }

  function drawNews({ work, notes: now, older, looked, below, talks, runs }: Shown) {
    const since = looked?.since
    const all = [...(now?.versions ?? []), ...older]
    const isAll = !now?.more
    // Whoever wrote a version themselves has seen all that was before it.
    const mine = all.find((one) => one.by?.who === 'person')?.revision ?? 0
    const from = since ? Math.max(since.revision, mine) : 0
    const byOthers = since ? all.filter((one) => one.revision > from) : []
    const then = since && now ? textAt(all, from, isAll) : undefined
    const patch = byOthers.length && then ? patchOf(then.text, now?.text ?? '', 'notes') : ''
    const added = since
      ? below.filter(
          (one) => one.created_by?.who === 'agent' && Date.parse(one.created ?? '') > since.at,
        )
      : []
    const asking = talks.filter((talk) => talk.state === 'asking')
    const waiting = runs.filter((run) => run.state === 'waiting')
    const isGoal = Boolean(work.below || work.notes)
    const sign = [
      work.ref.id,
      isGoal,
      since,
      patch,
      byOthers.map(({ revision }) => revision),
      added.map(({ ref, title }) => [ref.id, title]),
      asking.map(({ ref, title }) => [ref.id, title]),
      waiting.map(({ ref, title }) => [ref.id, title]),
      talks.map(({ ref, title }) => [ref.id, title]),
    ]
    swap(news, sign, () => {
      difference?.remove()
      difference = undefined
      if (!isGoal) return []
      const nodes: Node[] = []
      if (asking.length + waiting.length > 0) {
        const list = make('ul')
        for (const talk of asking) {
          const line = make('li', 'A conversation asks you: ')
          line.append(
            button(`ask ${talk.ref.id}`, visibly(talk.title), () => doing.show(talk.ref), 'link'),
          )
          list.append(line)
        }
        for (const run of waiting) {
          const line = make('li', 'A run waits for your answer: ')
          line.append(
            button(`run ${run.ref.id}`, visibly(run.title), () => doing.show(run.ref), 'link'),
          )
          list.append(line)
        }
        nodes.push(make('h3', 'Waits for you'), list)
      }
      if (!since || (!patch && added.length === 0)) return nodes
      nodes.push(
        make(
          'h3',
          since.at ? `Since you looked, ${time(new Date(since.at).toISOString())}` : 'New to you',
        ),
      )
      if (patch) {
        const count = byOthers.length
        const line = make('p', `The notes changed ${count === 1 ? 'once' : `${count} times`}, by `)
        const authors = new Map(
          byOthers.map(({ by }) => [by && 'conversation' in by ? by.conversation : by?.who, by]),
        )
        let at = 0
        for (const [key, by] of authors) {
          if (at++ > 0) line.append(', ')
          line.append(...who(`by ${key}`, by, talks))
        }
        line.append('.')
        const details = make('details')
        details.open = true
        const summary = make('summary', 'What is different')
        summary.dataset.key = 'difference'
        const scroll = make('div', '', 'difference')
        scroll.tabIndex = 0
        scroll.dataset.key = 'difference text'
        scroll.setAttribute('role', 'region')
        scroll.setAttribute('aria-label', 'What is different in the notes')
        details.append(summary, scroll)
        difference = diff(scroll, { label: 'Changes to the notes', files: false, whole: true })
        difference.show(patch)
        nodes.push(line)
        if (!then?.isAll)
          nodes.push(make('p', 'There were more changes before these.', 'small quiet'))
        nodes.push(details)
      }
      if (added.length > 0) {
        const line = make(
          'p',
          added.length === 1
            ? 'An agent added a work item:'
            : `Agents added ${added.length} work items:`,
        )
        const list = make('ul')
        for (const item of added) {
          const row = make('li')
          row.append(
            button(`added ${item.ref.id}`, visibly(item.title), () => doing.show(item.ref), 'link'),
          )
          list.append(row)
        }
        nodes.push(line, list)
      }
      return nodes
    })
  }

  function drawNotes({ work, notes: now, talks, unread }: Shown) {
    const isGoal = !work.part_of && Boolean(work.below || work.notes)
    // One below a goal shows the notes that it still has from before.
    const has = Boolean(now && (isGoal || now.revision > 0 || now.allowed))
    const sign = [
      work.ref.id,
      has || Boolean(unread),
      isGoal,
      work.state,
      unread,
      now && [
        now.text,
        now.revision,
        now.changed,
        now.changed_by,
        Boolean(now.allowed),
        now.problems,
      ],
      talks.map(({ ref, title }) => [ref.id, title]),
    ]
    swap(notes, sign, () => {
      if (unread) {
        const words = make('p', `The notes can’t be read. ${unread}`, 'notice')
        words.setAttribute('role', 'alert')
        return [make('h3', 'Notes'), words]
      }
      if (!has || !now) return []
      const nodes: Node[] = [make('h3', 'Notes')]
      if (now.changed) {
        const line = make('p', `Last changed ${time(now.changed)}, by `, 'small quiet')
        line.append(...who('last', now.changed_by, talks), '.')
        nodes.push(line)
      }
      if (now.problems.length > 0) {
        nodes.push(
          make(
            'p',
            `${now.problems.join('. ')}. It counted as a change, and conversations can’t write until you allow it again.`,
            'notice',
          ),
        )
      }
      if (now.text) {
        const text = make('div', visibly(now.text), 'text')
        text.tabIndex = 0
        text.dataset.key = 'text'
        text.setAttribute('role', 'region')
        text.setAttribute('aria-label', 'Notes of the goal')
        nodes.push(text)
      } else nodes.push(make('p', 'Nothing is written down yet.', 'quiet'))
      if (!isGoal) {
        nodes.push(
          make(
            'p',
            'These are from before it went below another one. Nobody can change them now.',
            'small quiet',
          ),
        )
      }
      const state = now.allowed
        ? 'Conversations on this goal may write these notes and add work items below it. Closing the goal ends that.'
        : 'Only you write these notes.'
      nodes.push(make('p', state, 'small'))
      const buttons = make('div', '', 'buttons')
      if (isGoal) buttons.append(button('write', 'Write notes', () => doing.form('text')))
      if (now.revision > 0)
        buttons.append(button('versions', 'Versions', () => doing.form('versions')))
      if (now.allowed || (isGoal && work.state === 'open'))
        buttons.append(
          button('writers', now.allowed ? 'Take back the yes' : 'Let conversations write', () =>
            doing.form('writers'),
          ),
        )
      nodes.push(buttons)
      return nodes
    })
  }

  return {
    news,
    notes,
    draw(shown: Shown) {
      drawNews(shown)
      drawNotes(shown)
    },
  }
}
