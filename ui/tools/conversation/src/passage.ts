/**
 * Puts a passage that somebody selected at Flab's field, as a card that says which message it is from,
 * and with a word of their own if they want. See
 * `docs/decisions/0057-the-field-is-flabs.md#what-goes-along`.
 */
import { button, make, setText } from './make.ts'

/** What was selected, and where. */
interface Passage {
  /** The number of the entry. */
  at: number
  title: string
  text: string
}

/** With the words that somebody didn't put at the field yet. */
export type Written = Passage & { comment: string }

export interface Quoting {
  /** Gives back why it doesn't work. */
  put(values: Passage & { key: string; comment?: string }): Promise<string | undefined>
  /** What was written here, also before a reload. */
  written(): Promise<Written | undefined>
  /** Keeps it until it is at the field. */
  keep(written: Written | undefined): void
}

/** The same passage is the same card. */
function keyOf({ at, text }: Passage) {
  let sign = 5381
  for (let n = 0; n < text.length; n++) sign = (Math.imul(sign, 33) ^ text.charCodeAt(n)) >>> 0
  return `passage ${at} ${text.length} ${sign.toString(36)}`
}

const entryOf = (node: Node | null) =>
  (node instanceof Element ? node : node?.parentElement)?.closest<HTMLElement>(
    'main > div > .box > article[data-n]',
  )

/** What is selected, if all of it is in one entry. */
function passageNow(): Passage | undefined {
  const chosen = getSelection()
  if (!chosen || chosen.isCollapsed) return
  const entry = entryOf(chosen.anchorNode)
  const text = String(chosen).replace(/^\s*\n|\s+$/g, '')
  if (!entry || entry !== entryOf(chosen.focusNode) || !text.trim()) return
  const isStep = entry.matches('.tool, .agent, .thought')
  const title = isStep
    ? `Step: ${entry.querySelector('.step')?.textContent?.trim() ?? ''}`
    : (entry.getAttribute('aria-label') ?? '')
  return { at: Number(entry.dataset.n), title: title.slice(0, 200), text }
}

export function quotes(talk: HTMLElement, main: HTMLElement) {
  let on: Quoting | undefined

  // Beside what was selected

  const beside = make('div')
  beside.id = 'quote'
  beside.hidden = true
  beside.setAttribute('role', 'group')
  beside.setAttribute('aria-label', 'What you selected')
  const why = make('p', 'small')
  why.setAttribute('role', 'alert')
  beside.append(
    button('Quote', () => void quote()),
    button('Comment', () => comment()),
    why,
  )
  // Otherwise the press would end the selection.
  beside.onpointerdown = (event) => event.preventDefault()
  talk.append(beside)

  function place() {
    const chosen = getSelection()
    const passage = on && passageNow()
    if (!passage || !chosen?.rangeCount) {
      beside.hidden = true
      return
    }
    const all = [...chosen.getRangeAt(0).getClientRects()].filter(({ width }) => width > 0)
    const room = main.getBoundingClientRect()
    const last = all.at(-1)
    const first = all[0]
    if (!last || !first || last.bottom < room.top || first.top > room.bottom) {
      beside.hidden = true
      return
    }
    if (beside.hidden) setText(why, '')
    beside.hidden = false
    const { width, height } = beside.getBoundingClientRect()
    // Below the last line, or above the first one, or over what fills the page.
    let top = last.bottom + 6
    if (top + height > room.bottom - 4) top = first.top - height - 6
    if (top < room.top + 4) top = room.bottom - height - 8
    const left = Math.min(Math.max(last.right - width / 2, room.left + 8), room.right - width - 8)
    beside.style.top = `${top}px`
    beside.style.left = `${left}px`
  }
  let isPressed = false
  addEventListener('pointerdown', () => {
    isPressed = true
  })
  for (const type of ['pointerup', 'pointercancel'])
    addEventListener(type, () => {
      isPressed = false
      // The browser ends an old selection only after this.
      setTimeout(place)
    })
  document.addEventListener('selectionchange', () => {
    // Not under the pointer while somebody still selects. A finger has no such end.
    if (!isPressed) place()
  })
  main.addEventListener('scroll', () => beside.hidden || place(), { passive: true })
  addEventListener('resize', place)

  async function quote() {
    const passage = passageNow()
    if (!on || !passage) return
    const problem = await on.put({ ...passage, key: keyOf(passage) })
    if (problem) {
      setText(why, problem)
      return place()
    }
    getSelection()?.removeAllRanges()
    beside.hidden = true
  }

  // A word of one's own

  const form = make('section')
  form.id = 'comment'
  form.hidden = true
  form.setAttribute('aria-label', 'Comment on a passage')
  const from = button('', () => go())
  from.className = 'from small quiet'
  from.title = 'Go there'
  const said = make('blockquote', 'small')
  const input = make('textarea')
  input.rows = 1
  input.placeholder = 'What about it?'
  input.setAttribute('aria-label', 'Your comment on the passage')
  const problem = make('p', 'small')
  problem.setAttribute('role', 'alert')
  const add = button('Comment', () => void addComment())
  add.className = 'primary'
  const row = make('div', 'row')
  row.append(
    from,
    button('Cancel', () => done()),
    add,
  )
  form.append(said, input, problem, row)
  talk.append(form)
  let about: Passage | undefined
  let goes: ((at: number) => void) | undefined
  const go = () => about && goes?.(about.at)

  function grow() {
    input.style.height = 'auto'
    input.style.height = `${input.scrollHeight + 2}px`
  }
  function openWith(passage: Passage, words: string) {
    about = passage
    setText(said, passage.text)
    setText(from, passage.title)
    setText(problem, '')
    input.value = words
    form.hidden = false
    grow()
  }
  function comment() {
    const passage = passageNow()
    if (!passage) return
    // The words that are there already stay, on the passage that was chosen now.
    openWith(passage, form.hidden ? '' : input.value)
    keep()
    beside.hidden = true
    getSelection()?.removeAllRanges()
    input.focus()
  }
  const keep = () =>
    on?.keep(about && input.value.trim() ? { ...about, comment: input.value } : undefined)
  input.oninput = () => {
    grow()
    keep()
  }
  async function addComment() {
    const words = input.value.trim()
    if (!on || !about) return
    const given = { ...about, key: keyOf(about), ...(words && { comment: words }) }
    const there = on
    const why = await there.put(given)
    if (why === undefined && on !== there) there.keep(undefined)
    if (on !== there) return
    setText(problem, why ?? '')
    if (why === undefined) done()
  }
  function done() {
    const entry = about && main.querySelector<HTMLElement>(`article[data-n="${about.at}"]`)
    const hadKeyboard = form.contains(document.activeElement) && document.hasFocus()
    about = undefined
    input.value = ''
    keep()
    form.hidden = true
    if (hadKeyboard) (entry ?? main).focus({ preventScroll: true })
  }
  form.onkeydown = (event) => {
    if (event.isComposing) return
    if (event.key === 'Escape') {
      event.preventDefault()
      done()
    }
    if (event.key === 'Enter' && !event.shiftKey && event.target === input) {
      event.preventDefault()
      void addComment()
    }
  }

  // With the keyboard

  /** Selects the first part of an answer. With Shift and the arrows, it gets larger or smaller. */
  function choose() {
    const entry = entryOf(document.activeElement)
    const words = [...(entry?.querySelectorAll('p, li, pre, h1, h2, h3, h4, h5, h6') ?? [])].find(
      (part) => part.textContent?.trim() && part.checkVisibility(),
    )
    if (!words) return false
    getSelection()?.selectAllChildren(words)
    return true
  }
  main.addEventListener('keydown', (event) => {
    if (!on || event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey) return
    if (document.activeElement?.matches('input, textarea, select')) return
    if (event.key === 'q') {
      if (passageNow()) void quote()
      else if (!choose()) return
      event.preventDefault()
    }
    if (event.key === 'c' && passageNow()) {
      comment()
      event.preventDefault()
    }
    if (event.key === 'Escape' && !beside.hidden) {
      getSelection()?.removeAllRanges()
      event.preventDefault()
    }
  })

  return {
    /** Another conversation. Without `next`, nothing can be put at its field. */
    show(next: Quoting | undefined, goTo: (at: number) => void) {
      // The one before has been told of each word already.
      about = undefined
      input.value = ''
      form.hidden = true
      beside.hidden = true
      on = next
      goes = goTo
      next?.written().then(
        (written) => {
          if (on === next && written && form.hidden) openWith(written, written.comment)
        },
        () => {},
      )
    },
  }
}
