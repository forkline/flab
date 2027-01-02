import { visibly } from '@forkline/flab-tool/visibly'
import { icon, mark } from './bar.ts'
import type { Line } from './files.ts'
import { button, make, setText } from './make.ts'
import { keyOf, lastOf, type Spot, titleOf } from './spots.ts'

/** A comment that waits at the field. */
export interface Comment {
  key: string
  comment: string
}

const bubble =
  '<svg aria-hidden="true" width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 5h14v11h-7l-4 4v-4H5z"/></svg>'

/** One that is there, below its lines. */
export function commentBox(
  { comment }: Comment,
  spot: Spot,
  { onChange, onRemove }: { onChange(): void; onRemove(): void },
) {
  const box = make('div', 'comment-box')
  const words = button('', onChange)
  words.className = 'said'
  words.title = 'Change it'
  words.innerHTML = bubble
  words.append(make('span', '', visibly(comment)))
  const remove = icon(`Remove the comment on ${titleOf(spot)}`, mark.close, onRemove)
  remove.title = 'Remove'
  box.append(words, remove)
  return box
}

/** Where somebody writes one. It stays the same element while the lines around it are drawn anew. */
export class CommentForm {
  readonly element = make('div', 'comment-form')
  spot: Spot
  readonly #before: string
  readonly #input = make('textarea')
  readonly #add: HTMLButtonElement
  readonly #problem = make('p', 'small')
  #isSending = false

  constructor(
    spot: Spot,
    before: string,
    /** What somebody wrote already, and didn't add. */
    words: string,
    hear: {
      onWrite(): void
      /** Gives back why it doesn't work. */
      onAdd(comment: string): Promise<string | undefined>
      onCancel(): void
    },
  ) {
    this.spot = spot
    this.#before = before
    const title = visibly(titleOf(spot))
    this.#input.rows = 1
    this.#input.value = words
    this.#input.placeholder = 'What should be different here?'
    this.#input.setAttribute('aria-label', `Comment on ${title}`)
    this.#problem.setAttribute('role', 'alert')
    this.#problem.hidden = true
    const add = async () => {
      const comment = this.#input.value.trim()
      if (this.#isSending) return
      // Emptied, it isn't there any more.
      if (!comment && !before) return hear.onCancel()
      this.#isSending = true
      const why = await hear.onAdd(comment)
      this.#isSending = false
      setText(this.#problem, why ?? '')
      this.#problem.hidden = why === undefined
    }
    this.#add = button(before ? 'Save' : 'Comment', () => void add())
    this.#add.className = 'primary'
    const where = title.slice(title.lastIndexOf('/') + 1)
    const row = make('div', 'row-of-form')
    row.append(make('span', 'small quiet', where), button('Cancel', hear.onCancel), this.#add)
    this.element.append(this.#input, this.#problem, row)
    const grow = () => {
      this.#input.style.height = 'auto'
      this.#input.style.height = `${this.#input.scrollHeight + 2}px`
    }
    this.#input.oninput = () => {
      grow()
      hear.onWrite()
    }
    this.element.onkeydown = (event) => {
      if (event.isComposing) return
      if (event.key === 'Escape') {
        event.preventDefault()
        event.stopPropagation()
        hear.onCancel()
      }
      if (event.key === 'Enter' && !event.shiftKey && event.target === this.#input) {
        event.preventDefault()
        void add()
      }
    }
  }

  get words() {
    return this.#input.value
  }

  get isTouched() {
    return this.#input.value.trim() !== this.#before
  }

  get hasKeyboard() {
    return this.element.contains(document.activeElement)
  }

  /** As high as its words, which it only knows when it is on the page. */
  show() {
    this.#input.style.height = `${this.#input.scrollHeight + 2}px`
    this.element.scrollIntoView({ block: 'nearest' })
  }

  focus() {
    this.#input.focus({ preventScroll: true })
    this.show()
  }
}

/** What stands below a line: the comments that end there, and the form. */
export function* belowOf(
  line: Line,
  comments: readonly { comment: Comment; spot: Spot }[],
  form: CommentForm | undefined,
  hear: { onChange(spot: Spot, comment: Comment): void; onRemove(spot: Spot): void },
) {
  for (const { comment, spot } of comments) {
    if (lastOf(spot) !== line || (form && keyOf(form.spot) === comment.key)) continue
    yield commentBox(comment, spot, {
      onChange: () => hear.onChange(spot, comment),
      onRemove: () => hear.onRemove(spot),
    })
  }
  if (form && lastOf(form.spot) === line) yield form.element
}
