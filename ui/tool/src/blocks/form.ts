import { type Block, type BlockOptions, createBlock } from './block.ts'
import { make, newId, setAttribute, setText } from './dom.ts'
import { titleOf } from './names.ts'

export interface Field {
  /** Its name in the values. */
  name: string
  /** The words above it. Made from the name if you leave it out. */
  label?: string
  /** `text` if you leave it out. */
  type?: 'text' | 'long text' | 'number' | 'choice' | 'yes or no'
  /** For a choice. */
  options?: readonly (string | { value: string; label: string })[]
  required?: boolean
  /** A short explanation below the label. */
  hint?: string
  /** For a number. */
  min?: number
  max?: number
}

export type Values = Record<string, string | number | boolean | null>
/** What is wrong, by the name of the field. */
export type Problems = Record<string, string>

export interface FormOptions extends BlockOptions {
  fields: readonly Field[]
  /** The words on the button. */
  submit?: string
  /** Runs on every change, for a preview. */
  onChange?(values: Values): void
  /**
   * Runs when every field is right. Give back what is still wrong, by field. The form waits for a
   * promise, and shows its error.
   */
  onSubmit?(values: Values): unknown
}

type Control = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement
interface Line {
  field: Field
  element: HTMLElement
  control: Control
  problem: HTMLElement
}

/** Labelled fields, with what is wrong next to each. The data are the values to start with. */
export function form(place: Element, options: FormOptions): Block<Values, FormOptions> {
  const body = make('form')
  const fields = make('div', 'flab-fields')
  const failure = make('p', 'flab-wrong')
  const submit = make('button', 'flab-button flab-main')
  failure.setAttribute('role', 'alert')
  submit.type = 'button'
  body.append(fields, failure, submit)
  body.noValidate = true

  let now = options
  let lines: Line[] = []
  let drawnFields: FormOptions['fields'] | undefined
  /** Fields that somebody changed. New data leaves these alone. */
  let touched = new Set<string>()
  let busy = false

  function values(): Values {
    return Object.fromEntries(lines.map((line) => [line.field.name, readValue(line)]))
  }

  function drawFields() {
    lines = now.fields.map((field) => {
      const id = newId()
      const element = make('div', 'flab-field')
      const label = make('label', '', field.label ?? titleOf(field.name))
      const hint = make('small', 'flab-quiet', field.hint ?? '')
      const problem = make('small', 'flab-wrong')
      const control = makeControl(field)
      label.htmlFor = control.id = id
      hint.id = `${id}-hint`
      hint.hidden = !field.hint
      problem.id = `${id}-problem`
      problem.hidden = true
      if (field.required) label.append(make('span', 'flab-quiet', ' (needed)'))
      control.setAttribute('aria-describedby', `${id}-hint ${id}-problem`)
      if (field.required) control.setAttribute('aria-required', 'true')
      const line: Line = { field, element, control, problem }
      control.addEventListener('input', () => {
        touched.add(field.name)
        // Take the complaint back as soon as it's fixed, but don't complain while somebody types.
        if (!problem.hidden && !check(line)) setProblem(line, undefined)
        now.onChange?.(values())
      })
      if (field.type === 'yes or no') {
        element.classList.add('flab-tick')
        element.append(control, label, hint, problem)
      } else element.append(label, hint, control, problem)
      return line
    })
    fields.replaceChildren(...lines.map(({ element }) => element))
  }

  function setProblem({ control, problem }: Line, words: string | undefined) {
    setText(problem, words ?? '')
    problem.hidden = !words
    setAttribute(control, 'aria-invalid', words ? 'true' : undefined)
  }

  /** Shows what is wrong and goes to the first of it. Says whether there was anything. */
  function complain(problems: Problems) {
    let first: Line | undefined
    for (const line of lines) {
      const words = Object.hasOwn(problems, line.field.name) ? problems[line.field.name] : undefined
      setProblem(line, words)
      if (words) first ??= line
    }
    first?.control.focus()
    const others = Object.entries(problems).filter(
      ([name, words]) => words && !lines.some(({ field }) => field.name === name),
    )
    setText(failure, others.map(([, words]) => words).join(' '))
    return first !== undefined || others.length > 0
  }

  async function send() {
    if (busy) return
    const wrong = lines.flatMap((line) => {
      const words = check(line)
      return words ? [[line.field.name, words]] : []
    })
    if (complain(Object.fromEntries(wrong))) return
    const setBusy = (is: boolean) => {
      busy = is
      setAttribute(submit, 'aria-disabled', is ? 'true' : undefined)
    }
    setBusy(true)
    try {
      const answer = await now.onSubmit?.(values())
      const isProblems = typeof answer === 'object' && answer !== null
      if (!isProblems || !complain(answer as Problems)) touched = new Set()
    } catch (error) {
      setText(
        failure,
        `${error instanceof Error ? error.message : String(error)} What you wrote is still here. Try again.`,
      )
    } finally {
      setBusy(false)
    }
  }

  // Tools run in a sandbox where a form can't be sent, so the browser never says that it was.
  submit.onclick = () => void send()
  body.addEventListener('keydown', (event) => {
    if (event.key !== 'Enter' || event.isComposing) return
    const { target } = event
    const sends = event.ctrlKey || event.metaKey || target instanceof HTMLInputElement
    if (!sends || target === submit) return
    event.preventDefault()
    void send()
  })
  body.addEventListener('submit', (event) => event.preventDefault())

  return createBlock<Values, FormOptions>(
    place,
    'form',
    style,
    { empty: 'This form has no fields.', ...options },
    {
      body,
      isEmpty: () => now.fields.length === 0,
      changed(changes) {
        now = { ...now, ...changes }
      },
      draw(data, options) {
        now = options
        setAttribute(body, 'aria-label', options.label)
        setText(submit, options.submit ?? 'Save')
        if (drawnFields !== options.fields) {
          const before = values()
          drawFields()
          drawnFields = options.fields
          for (const line of lines) {
            if (touched.has(line.field.name)) setValue(line, before[line.field.name])
          }
        }
        for (const line of lines) {
          if (!touched.has(line.field.name)) setValue(line, data?.[line.field.name])
        }
      },
    },
  )
}

function makeControl(field: Field): Control {
  if (field.type === 'long text') {
    const control = make('textarea')
    control.rows = 4
    return control
  }
  if (field.type === 'choice') {
    const control = make('select')
    const choices = (field.options ?? []).map((option) => {
      const { value, label } =
        typeof option === 'string' ? { value: option, label: option } : option
      const element = make('option', '', label)
      element.value = value
      return element
    })
    const none = make('option', '', 'Choose one')
    none.value = ''
    control.append(none, ...choices)
    return control
  }
  const control = make('input')
  control.type = field.type === 'yes or no' ? 'checkbox' : 'text'
  // A number is a text field too, because the browser's own hides what it can't read.
  if (field.type === 'number') control.inputMode = 'decimal'
  control.autocomplete = 'off'
  return control
}

function setValue({ field, control }: Line, value: unknown) {
  if (control instanceof HTMLInputElement && control.type === 'checkbox') {
    control.checked = value === true
    return
  }
  const text = value === undefined || value === null ? '' : String(value)
  if (field.type === 'choice' && text && control instanceof HTMLSelectElement) {
    // A value that isn't a choice any more is shown, not silently replaced.
    if (![...control.options].some((option) => option.value === text)) {
      const old = make('option', '', text)
      old.value = text
      control.append(old)
    }
  }
  if (control.value !== text) control.value = text
}

function readValue({ field, control }: Line): string | number | boolean | null {
  if (control instanceof HTMLInputElement && control.type === 'checkbox') return control.checked
  if (field.type !== 'number') return control.value
  const text = control.value.trim()
  const number = Number(text)
  return text === '' || !Number.isFinite(number) ? null : number
}

/** What is wrong with a field, or undefined. */
function check(line: Line): string | undefined {
  const { field, control } = line
  const value = readValue(line)
  if (field.type === 'yes or no') return
  const text = control.value.trim()
  if (text === '') return field.required ? 'This is needed.' : undefined
  if (field.type === 'choice') {
    const known = (field.options ?? []).some(
      (option) => (typeof option === 'string' ? option : option.value) === text,
    )
    return known ? undefined : `"${text}" isn't one of the choices any more. Choose another.`
  }
  if (field.type !== 'number') return
  if (typeof value !== 'number') return 'Write a number, such as 2.5.'
  if (field.min !== undefined && value < field.min) return `Write ${field.min} or more.`
  if (field.max !== undefined && value > field.max) return `Write ${field.max} or less.`
}

const style = `
.flab-form .flab-fields { display: grid; gap: 16px; max-width: 560px; }
.flab-form .flab-field { display: grid; gap: 5px; }
.flab-form label { font-weight: 600; }
.flab-form label .flab-quiet { font-weight: 400; }
.flab-form small { font-size: var(--flab-type-size-small); }
.flab-form :is(input:not([type=checkbox]), textarea, select) {
  width: 100%; min-width: 0; min-height: 44px; margin: 0; padding: 9px 13px; border: 1px solid var(--flab-text-quiet);
  border-radius: var(--flab-shape-item); background: var(--flab-panel); color: var(--flab-text); font: inherit;
}
.flab-form textarea { resize: vertical; }
.flab-form [aria-invalid=true] { border-color: var(--flab-bad-text); box-shadow: 0 0 0 1px var(--flab-bad-text); }
.flab-form :is(input, textarea, select):focus-visible { outline-offset: 1px; }
.flab-form .flab-tick { grid-template-columns: auto 1fr; align-items: center; min-height: 44px; column-gap: 10px; }
.flab-form .flab-tick input { width: 20px; height: 20px; margin: 0; accent-color: var(--flab-accent-fill); }
.flab-form .flab-tick label { align-content: center; min-height: 44px; }
.flab-form .flab-tick small { grid-column: 2; }
.flab-form .flab-wrong { color: var(--flab-bad-text); }
.flab-form p.flab-wrong { max-width: 560px; margin-top: 12px; }
.flab-form p.flab-wrong:empty { display: none; }
.flab-form .flab-main { align-self: start; margin-top: 18px; }
.flab-form form { display: flex; flex-direction: column; }
/* Phones zoom in on smaller letters. */
@media (pointer: coarse) { .flab-form :is(input, textarea, select) { font-size: 16px; } }
`
