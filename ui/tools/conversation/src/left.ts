/**
 * The turns that somebody went back before. The engine doesn't know them any more, so they are one
 * line, "3 turns left behind", which opens to all of them. Each stays an entry at its place. Undoing
 * it brings them back.
 */
import type { ActionResult, Conversation, Entry, LeftFile, WentBack } from '@forkline/flab-tool'
import { plain } from '@forkline/flab-tool'
import { wrongWith } from './acts.ts'
import { type Folding, measure, type Reading } from './folding.ts'
import { button, make, setText } from './make.ts'

type Note = Extract<Entry, { type: 'note' }>

interface Back {
  note: Note
  element: HTMLElement
  isOpen: boolean
  hear(now: { went: WentBack | undefined; limits: string[]; turns: number }): void
}

const named = (paths: string[]) =>
  paths.length > 3
    ? `${paths.slice(0, 2).map(plain).join(', ')} and ${paths.length - 2} more`
    : paths.map(plain).join(', ')

/** Files that stay as they are, each with its reason, in one line for each reason. */
export function leftWords(left: LeftFile[] = []) {
  const by = new Map<string, string[]>()
  for (const { path, why } of left) by.set(why, [...(by.get(why) ?? []), path])
  return [...by].map(([why, paths]) => `${named(paths)}: ${plain(why)}`)
}

const turnsOf = (count: number) => `${count} turn${count === 1 ? '' : 's'} left behind`

export function withLeftBehind(
  folding: Folding,
  { hold }: Reading,
  undo: (back: string) => Promise<ActionResult>,
) {
  /** In their order. Older ones can still come before them. */
  const items: { entry: Entry; element: HTMLElement }[] = []
  const backs = new Map<string, Back>()
  /** Those that failed on the way. They may have changed files already, so they can be undone too. */
  const failed = new Map<string, HTMLElement>()
  const undone = new Set<string>()
  let now: Conversation | undefined
  let hasNews = false

  function takesBack(id: string) {
    const wrong = make('p', 'wrong small')
    wrong.setAttribute('role', 'status')
    const takeBack = button('Undo', async () => {
      if (takeBack.ariaBusy) return
      takeBack.ariaBusy = 'true'
      setText(wrong, '')
      setText(wrong, wrongWith(await undo(id)))
      takeBack.ariaBusy = null
    })
    takeBack.className = 'undo'
    takeBack.hidden = true
    return { takeBack, wrong }
  }

  function lineOf(note: Note, element: HTMLElement): Back {
    const words = make('span')
    const open = button('', () => {
      back.isOpen = !back.isOpen
      hold(show, { place: element })
      // What it says below the line is what it was opened for.
      if (back.isOpen) element.scrollIntoView({ block: 'nearest' })
    })
    open.append(words)
    const { takeBack, wrong } = takesBack(note.back ?? '')
    const row = make('div')
    row.append(open, takeBack)
    const files = make('p', 'small quiet')
    const limits = make('ul', 'small quiet')
    element.replaceChildren(row, files, limits, wrong)
    const back: Back = {
      note,
      element,
      isOpen: false,
      hear({ went, limits: all, turns }) {
        const says = turnsOf(turns)
        setText(words, says)
        open.setAttribute('aria-expanded', String(back.isOpen))
        element.setAttribute('aria-label', says)
        takeBack.hidden = !went?.can_undo
        const also = went?.also ?? []
        const kept = leftWords(went?.left)
        setText(
          files,
          [
            also.length > 0 &&
              `${named(also)} had changed outside of these turns, and went back too.`,
            kept.length > 0 && `Not put back: ${kept.join('; ')}.`,
          ]
            .filter(Boolean)
            .join(' '),
        )
        limits.hidden = !back.isOpen || all.length === 0
        if (!limits.hidden) limits.replaceChildren(...all.map((one) => make('li', '', one)))
      },
    }
    return back
  }

  /** Puts on the page which entries are left behind, and what each line says. */
  function show() {
    hasNews = false
    for (const [id, takeBack] of failed)
      takeBack.hidden = !now?.backs?.find((went) => went.id === id)?.can_undo
    const behind = new Map<HTMLElement, Back>()
    // The latest counts: an earlier one can be among what it left behind.
    for (const back of [...backs.values()].reverse()) {
      const { note, element } = back
      const isGone = behind.has(element) || undone.has(note.back ?? '') || note.since === undefined
      element.classList.toggle('over', isGone)
      if (isGone) continue
      let turns = 0
      for (const { entry, element: one } of items) {
        if (entry.n < (note.since ?? 0) || entry.n >= note.n) continue
        if (!behind.has(one) && entry.type === 'message' && !entry.added) turns += 1
        behind.set(one, back)
      }
      const went = now?.backs?.find(({ id }) => id === note.back)
      back.hear({ went, limits: now?.limits ?? [], turns })
    }
    const boxes = new Set<HTMLElement>()
    for (const { element } of items) {
      const back = behind.get(element)
      const line = element.previousElementSibling
      // The line of the steps of a turn goes with the first of them.
      for (const one of line?.matches('.fold') ? [line, element] : [element]) {
        const isGone = back !== undefined && !back.isOpen
        if (one.classList.contains('behind') !== (back !== undefined))
          one.classList.toggle('behind', back !== undefined)
        if (one.classList.contains('gone') === isGone) continue
        one.classList.toggle('gone', isGone)
        if (one.parentElement) boxes.add(one.parentElement)
      }
    }
    for (const box of boxes) measure(box)
  }

  function note(entry: Entry, element: HTMLElement) {
    if (entry.type !== 'note') return
    if (entry.what === 'undone' && entry.undoes) undone.add(entry.undoes)
    if (entry.what === 'back_failed' && entry.back) {
      const { takeBack, wrong } = takesBack(entry.back)
      element.querySelector('p')?.append(' ', takeBack)
      element.append(wrong)
      failed.set(entry.back, takeBack)
      return true
    }
    if (entry.what === 'went_back' && entry.back && entry.since !== undefined)
      backs.set(entry.back, lineOf(entry, element))
    else return entry.what === 'undone'
    return true
  }

  return {
    ...folding,
    add(entry, element, where) {
      folding.add(entry, element, where)
      if (where === 'after') items.push({ entry, element })
      else items.unshift({ entry, element })
      const isNews = note(entry, element)
      if (isNews || (where === 'before' && backs.size > 0)) hasNews = true
    },
    settle(isQuiet) {
      folding.settle(isQuiet)
      if (!hasNews) return
      // Those that came first have to be in their order, and older ones are read from the end.
      const inOrder = [...backs].sort(([, a], [, b]) => a.note.n - b.note.n)
      backs.clear()
      for (const [id, back] of inOrder) backs.set(id, back)
      if (isQuiet) show()
      else hold(show, {})
    },
    tell(conversation) {
      now = conversation
      if (backs.size > 0 || failed.size > 0) show()
    },
    reveal(element) {
      const fold = () => folding.reveal(element)
      if (!element.classList.contains('gone')) return fold()
      const back = [...backs.values()].find(
        ({ note: { n, since }, element: line }) =>
          !line.classList.contains('over') &&
          items.some(
            (one) => one.element === element && one.entry.n < n && one.entry.n >= (since ?? n),
          ),
      )
      if (!back) return fold()
      back.isOpen = true
      show()
      const close = fold()
      return () => {
        close?.()
        back.isOpen = false
        show()
      }
    },
  } satisfies Folding & { tell(now: Conversation): void }
}
