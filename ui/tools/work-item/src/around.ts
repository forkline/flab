/**
 * What is around a work item: the one that it is part of, those below it, who works on it here and
 * elsewhere. Each part is there only when there is something in it, so that somebody who has no use
 * for it sees nothing new.
 */
import {
  type ConversationSummary,
  type Link,
  list,
  type ProductNoteSummary,
  type Ref,
  type Tone,
  type Work,
} from '@forkline/flab-tool'
import { time, waiting } from './words.ts'

export interface Around {
  work: Work
  /** The one that it is part of. */
  above: Work | undefined
  below: Work[]
  /** Those that work on it or on one below it, the newest first. */
  talks: ConversationSummary[]
  /** All notes of all products. */
  productNotes: ProductNoteSummary[]
}

interface Doing {
  show(ref: Ref): void
  open(address: string): void
  addBelow(): void
  changeLinks(): void
  changeAttached(): void
  start(): void
}

interface Row {
  id: string
  title: string
  note: string
  state: string
  ref?: Ref
  url?: string
}

const states: Record<string, [string, Tone]> = {
  asking: ['Needs you', 'attention'],
  working: ['Working', 'running'],
  ready: ['Waiting for you', 'quiet'],
  interrupted: ['Interrupted', 'quiet'],
}
const tones: Record<string, Tone> = { Open: 'quiet', Closed: 'good' }
for (const [word, tone] of Object.values(states)) tones[word] = tone

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, words = '', className = '') => {
  const element = document.createElement(tag)
  element.textContent = words
  element.className = className
  return element
}
const button = (words: string, onclick: () => unknown) => {
  const element = make('button', words)
  element.type = 'button'
  element.onclick = onclick
  return element
}

export function around(doing: Doing) {
  const above = make('p', '', 'small')
  const aboveWords = make('bdi')
  let aboveRef: Ref | undefined
  above.append(
    'Part of ',
    aboveWords,
    ' ',
    button('Open it', () => aboveRef && doing.show(aboveRef)),
  )

  const part = (label: string) => {
    const element = make('section')
    const heading = make('h3')
    const rows = make('div')
    const after = make('div', '', 'buttons')
    element.append(heading, rows, after)
    const block = list<Row>(rows, {
      label,
      tones,
      first: 20,
      onSelect: ({ ref, url }) => {
        if (ref) doing.show(ref)
        else if (url) doing.open(url)
      },
    })
    return { element, heading, rows, after, block }
  }

  const below = part('Work items below this one')
  const done = make('p', 'All of them are closed. Closing this one could make sense.')
  done.className = 'notice good'
  below.element.insertBefore(done, below.after)

  const talks = part('Conversations on this work item')
  const nobody = make('p', 'No conversation here works on it yet.', 'quiet')
  talks.element.insertBefore(nobody, talks.after)
  const start = button('Start one', doing.start)

  const links = part('Links')

  const attached = part('Notes of products')
  attached.heading.textContent = 'Notes of products'
  const unattached = make(
    'p',
    'None is put on it. Its agents get those about files that it names.',
    'quiet',
  )
  attached.element.insertBefore(unattached, attached.after)
  const attach = button('', doing.changeAttached)
  attached.after.append(attach)

  const add = button('Add below', doing.addBelow)
  const change = button('Change the links', doing.changeLinks)
  const more = make('div', '', 'buttons')
  more.append(add, change)

  const element = make('div')
  element.id = 'around'
  element.append(below.element, talks.element, links.element, attached.element, more)

  const rowOfWork = (work: Work): Row => ({
    id: work.ref.id,
    ref: work.ref,
    title: work.title,
    state: work.state === 'open' ? 'Open' : 'Closed',
    note: [
      work.created_by?.who === 'agent' && 'Added by an agent',
      work.product,
      work.next_step && `Next: ${work.next_step}`,
      work.waiting_for && `Waits for ${waiting(work.waiting_for)}`,
    ]
      .filter(Boolean)
      .join(' · '),
  })

  const rowOfTalk = (work: Work, talk: ConversationSummary): Row => ({
    id: talk.ref.id,
    ref: talk.ref,
    title: talk.title,
    state: talk.state ? (states[talk.state]?.[0] ?? '') : '',
    note: [
      talk.work && talk.work.id !== work.ref.id && 'On one below this one',
      talk.engine,
      talk.changed && time(talk.changed),
    ]
      .filter(Boolean)
      .join(' · '),
  })

  const rowOfLink = ({ url, title, connection }: Link): Row => ({
    id: url,
    url,
    title,
    state: '',
    note: `${connection ? `Known to ${connection}` : 'Flab can’t see inside'} · ${url}`,
  })

  const rowsOfAttached = (put: string[], notes: ProductNoteSummary[]): Row[] =>
    put.map((id) => {
      const note = notes.find((one) => one.ref.id === id)
      return {
        id,
        ...(note && { ref: note.ref }),
        title: note?.title ?? id,
        state: '',
        note: note ? note.product : 'Gone: there is no such note any more',
      }
    })

  function draw({
    work,
    above: parent,
    below: items,
    talks: working,
    productNotes: notes,
  }: Around) {
    aboveRef = parent?.ref
    above.hidden = !parent
    aboveWords.textContent = parent ? `“${parent.title}”` : ''

    const linked = work.links ?? []
    const count = work.below
    below.element.hidden = !count
    if (count) {
      const all = count.open + count.closed
      below.heading.textContent = `Below: ${count.closed} of ${all} closed`
      done.hidden = count.open > 0 || work.state !== 'open'
      // Those that are still to do come first.
      const open = items.filter((one) => one.state === 'open')
      const closed = items.filter((one) => one.state !== 'open')
      below.block.show([...open, ...closed].map(rowOfWork))
    }

    /** Somebody who has such a thing gets the ways to add to it. */
    const isMore = Boolean(count) || linked.length > 0 || working.length > 0
    talks.element.hidden = !isMore && !parent
    talks.heading.textContent = 'Who works on it'
    talks.rows.hidden = working.length === 0
    nobody.hidden = working.length > 0
    talks.block.show(working.map((talk) => rowOfTalk(work, talk)))
    // Replacing it under somebody's finger would take the keyboard away.
    if (working.length > 0) start.remove()
    else if (!start.isConnected) talks.after.append(start)

    const put = work.product_notes ?? []
    // Somebody without notes of products sees nothing new.
    attached.element.hidden = put.length === 0 && notes.length === 0
    attached.rows.hidden = put.length === 0
    unattached.hidden = put.length > 0
    attach.textContent = put.length > 0 ? 'Change the notes on it' : 'Put notes on it'
    attached.block.show(rowsOfAttached(put, notes))

    links.element.hidden = linked.length === 0
    links.heading.textContent = 'Links'
    links.block.show(linked.map(rowOfLink))

    more.hidden = !isMore
    add.hidden = Boolean(work.part_of)
  }

  return { above, element, draw }
}
