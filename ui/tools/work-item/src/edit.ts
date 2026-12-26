import {
  type ActionResult,
  type Field,
  form,
  type Product,
  type Values,
  type Work,
  type WorkValues,
} from '@forkline/flab-tool'
import type { Drafts } from './drafts.ts'
import { valuesOf } from './values.ts'
import { names, value } from './words.ts'

const kinds = [
  { value: 'person', label: 'A person' },
  { value: 'deployment', label: 'A deployment' },
  { value: 'date', label: 'A date' },
  { value: 'text', label: 'Something else' },
]

interface Options {
  work: Work
  products: Product[]
  drafts: Drafts
  /** The items that this one can be below: those that have others below them already. */
  above: Work[]
  save(values: WorkValues): Promise<ActionResult>
  /**
   * Which of these fields changed after `revision`, as soon as the item is at `refusedAt` or later.
   */
  after(revision: number, fields: string[], refusedAt: number): Promise<News>
  onDone(): void
}

export interface News {
  /** The item as it is now. */
  work: Work
  /** Those of the fields that somebody changed, also if one is back to what it was. */
  changed: string[]
}

/** A form for every field of an item. Only what the person changed is sent. */
export function edit(place: Element, options: Options) {
  const { work, products, above, drafts, save, after, onDone } = options
  const { id } = work.ref
  const draft = drafts.get(id)
  /** The item that the person started from. */
  let base = draft?.base ?? work
  drafts.set(id, { base, values: draft?.values ?? valuesOf(base) })
  // Before the form writes into it what it shows.
  const theirs = draft?.values

  const note = document.createElement('div')
  note.className = 'notice'
  note.setAttribute('role', 'alert')
  note.hidden = true
  place.append(note)

  const block = form(place, {
    label: 'Change the work item',
    submit: 'Save',
    fields: fieldsFor(products, above),
    onChange: (values) => drafts.set(id, { base, values }),
    onSubmit: send,
  })
  // First what it said, and then what they wrote. So the form knows which fields are theirs.
  block.show(valuesOf(base))
  if (theirs) write(theirs)
  const cancel = document.createElement('button')
  cancel.type = 'button'
  cancel.textContent = 'Don’t save'
  cancel.onclick = () => {
    drafts.putAway(id)
    onDone()
  }
  place.append(cancel)

  function leave() {
    drafts.done(id)
    onDone()
  }

  /** Puts these in as if somebody typed them. */
  function write(values: Values) {
    const before = valuesOf(base)
    const controls = block.element.querySelectorAll<HTMLInputElement>('input, textarea, select')
    fieldsFor(products, above).forEach(({ name }, at) => {
      const control = controls[at]
      if (!control || values[name] === before[name]) return
      control.value = String(values[name] ?? '')
      control.dispatchEvent(new Event('input', { bubbles: true }))
    })
  }

  async function send(values: Values): Promise<Record<string, string> | undefined> {
    const changed = changesIn(values, valuesOf(base))
    if (Object.keys(changed).length === 0) {
      leave()
      return
    }
    if (changed.waiting_type && !changed.waiting_for && !base.waiting_for) {
      return { waiting_for: 'Say what it waits for.' }
    }
    const answer = await save({ revision: base.revision, ...changed })
    if (answer.result === 'done') {
      leave()
      return
    }
    // Without a revision in the answer, at least one more than the person started from.
    if (answer.result === 'outdated') return showBoth(changed, answer.revision ?? base.revision + 1)
    if (answer.result === 'declined') return { '': 'Nothing was saved.' }
    return { '': answer.reason ?? 'Flab didn’t answer. Look at the history before you try again.' }
  }

  /** Someone else changed the same field. Nothing was saved, and the person sees both. */
  async function showBoth(mine: Partial<WorkValues>, refusedAt: number) {
    const fields = Object.keys(mine).map((name) => (name === 'waiting_type' ? 'waiting_for' : name))
    const { work: now, changed } = await after(base.revision, [...new Set(fields)], refusedAt)
    const words = document.createElement('p')
    const said = changed
      .map((name) => `${names[name]} is now ${value(name, now[name as keyof Work])}.`)
      .join(' ')
    words.textContent = `Someone changed this at the same time, so nothing was saved yet. ${said} What you wrote is below. Save again to put it in its place.`
    note.replaceChildren(words)
    note.hidden = false
    base = now
    drafts.set(id, { base, values: drafts.get(id)?.values ?? valuesOf(now) })
    // Fields that the person left alone show what the others wrote.
    block.show(valuesOf(now))
    note.scrollIntoView({ block: 'nearest' })
    // One that isn't a field, so the form keeps what is theirs.
    return { '': ' ' }
  }

  const text = block.element.querySelector('textarea')
  // At the start, where the title is. A browser would go to the end.
  text?.setSelectionRange(0, 0)
  text?.focus()
}

const fieldsFor = (products: Product[], above: Work[]): Field[] => [
  {
    name: 'text',
    label: 'What is to be done',
    type: 'long text',
    required: true,
    hint: 'The first line is its title.',
  },
  { name: 'next_step', label: 'Next step' },
  { name: 'waiting_type', label: 'Waits for', type: 'choice', options: kinds },
  { name: 'waiting_for', label: 'Who or what', hint: 'Leave it empty if it waits for nothing.' },
  {
    name: 'look_again',
    label: 'Look at it again',
    hint: 'Such as “tomorrow at 10” or 2026-12-24. Empty if there is no date.',
  },
  {
    name: 'product',
    label: 'Product',
    type: 'choice',
    options: products.map(({ name }) => name),
  },
  // Somebody without such an item sees nothing of this.
  ...(above.length === 0
    ? []
    : [
        {
          name: 'part_of',
          label: 'Part of',
          type: 'choice' as const,
          options: above.map(({ ref, title }) => ({ value: ref.id, label: title })),
        },
      ]),
]

function changesIn(values: Values, before: Values): Omit<WorkValues, 'revision'> {
  const changed = Object.entries(values).filter(([name, value]) => value !== before[name])
  const mine = Object.fromEntries(changed) as Omit<WorkValues, 'revision'>
  // One field for Flab, and two on the screen.
  if ('waiting_for' in mine || 'waiting_type' in mine) {
    mine.waiting_for = String(values.waiting_for ?? '')
    mine.waiting_type = (values.waiting_type || 'text') as WorkValues['waiting_type']
  }
  return mine
}
