/**
 * A text field for a file, with line numbers and marked lines behind it. The person types into a
 * plain `textarea`, so undo, selection and screen readers work as everywhere. See decision 0004.
 */

export interface Marks {
  /** The lines of the selected stage, from 1. */
  stage?: { from: number; to: number } | undefined
  /** The lines with a mistake. */
  wrong: readonly number[]
}

export interface Editor {
  readonly element: HTMLElement
  readonly field: HTMLTextAreaElement
  /** Puts another text there, and keeps the place. */
  setText(text: string): void
  mark(marks: Marks): void
  /** Scrolls so that this line can be seen. */
  reveal(line: number): void
  /** The line that the caret is in, from 1. */
  line(): number
  /** Puts the caret at the start of a line. */
  goTo(line: number): void
}

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, id = '') =>
  Object.assign(document.createElement(tag), { id })

export function editor(place: Element): Editor {
  const element = make('div', 'editor')
  const gutter = make('div', 'gutter')
  const text = make('div', 'text')
  const numbers = make('pre', 'numbers')
  const beside = make('div')
  const behind = make('div', 'behind')
  beside.className = behind.className = 'marks'
  const field = make('textarea')
  field.wrap = 'off'
  field.spellcheck = false
  field.autocapitalize = 'off'
  field.setAttribute('autocomplete', 'off')
  field.setAttribute('autocorrect', 'off')
  gutter.setAttribute('aria-hidden', 'true')
  behind.setAttribute('aria-hidden', 'true')
  gutter.append(beside, numbers)
  text.append(behind, field)
  element.append(gutter, text)
  place.append(element)

  let lines = 0
  let marks: Marks = { wrong: [] }

  const size = () => Number.parseFloat(getComputedStyle(element).lineHeight)
  const pad = () => Number.parseFloat(getComputedStyle(field).paddingTop)

  function follow() {
    const moved = `translateY(${-field.scrollTop}px)`
    numbers.style.transform = moved
    beside.style.transform = moved
    behind.style.transform = moved
  }

  function count() {
    let now = 1
    for (let at = field.value.indexOf('\n'); at >= 0; at = field.value.indexOf('\n', at + 1)) now++
    if (now === lines) return
    lines = now
    numbers.textContent = Array.from({ length: now }, (_, n) => n + 1).join('\n')
  }

  function paint() {
    const [line, top] = [size(), pad()]
    const at = (name: string, from: number, to: number) => {
      const mark = make('div')
      mark.className = `mark ${name}`
      mark.style.top = `${top + (from - 1) * line}px`
      mark.style.height = `${(to - from + 1) * line}px`
      return mark
    }
    const all = () => [
      ...(marks.stage ? [at('stage', marks.stage.from, marks.stage.to)] : []),
      ...marks.wrong.map((line) => at('wrong', line, line)),
    ]
    beside.replaceChildren(...all())
    behind.replaceChildren(...all())
    follow()
  }

  field.addEventListener('scroll', follow)
  field.addEventListener('input', count)
  field.addEventListener('keydown', (event) => {
    const { key, shiftKey, ctrlKey, altKey, metaKey, isComposing } = event
    // Tab isn't taken, so it leaves the field.
    if (key !== 'Enter' || shiftKey || ctrlKey || altKey || metaKey || isComposing) return
    if (field.readOnly) return
    const before = field.value.slice(0, field.selectionStart)
    const indent = /^ */.exec(before.slice(before.lastIndexOf('\n') + 1))?.[0] ?? ''
    if (!indent) return
    event.preventDefault()
    // Unlike setting the value, this can be undone.
    document.execCommand('insertText', false, `\n${indent}`)
  })

  function reveal(number: number) {
    const [line, top] = [size(), pad()]
    const at = top + (number - 1) * line
    if (at < field.scrollTop || at + line > field.scrollTop + field.clientHeight) {
      field.scrollTop = Math.max(0, at - line * 2)
      follow()
    }
  }

  return {
    element,
    field,
    setText(next) {
      if (field.value === next) return
      const { selectionStart, selectionEnd, scrollTop, scrollLeft } = field
      field.value = next
      field.setSelectionRange(selectionStart, selectionEnd)
      field.scrollTop = scrollTop
      field.scrollLeft = scrollLeft
      count()
      follow()
    },
    mark(next) {
      marks = next
      paint()
    },
    reveal,
    line: () => field.value.slice(0, field.selectionStart).split('\n').length,
    goTo(line) {
      let at = 0
      for (let n = 1; n < line; n++) at = field.value.indexOf('\n', at) + 1 || at
      field.focus()
      field.setSelectionRange(at, at)
      reveal(line)
    },
  }
}
