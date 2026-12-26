/**
 * A choice or a form in an answer. A press turns it into words for Flab's field, which the person
 * sends. See `docs/blocks-in-answers.md`.
 */
import { make, setText } from '../blocks/dom.ts'
import { type Field, form, type Values } from '../blocks/form.ts'
import type { AskedField, Drawable, Option } from './read.ts'
import { coded } from './words.ts'

/** How words get into Flab's field. */
export interface Asking {
  put(text: string): Promise<{ result: string; reason?: string }>
}

export interface Asked {
  /** The first message of a person after the answer, if one came. Then it asks no more. */
  replied(reply: string | undefined): void
}

type Question = Extract<Drawable, { show: 'choice' | 'form' }>

/**
 * Words as they can be read: every space is a plain one, and a picture has no invisible character
 * that only chooses its look. Flab would show any of those in the field as its number.
 */
const readable = (text: string) => text.replaceAll('\ufe0f', '').replace(/[\p{Zs}\u2800]/gu, ' ')

/** As Flab writes it into the field. */
const tidy = (text: string) =>
  readable(text)
    .trim()
    .replace(/[^\S\n]+$/gm, '')
    .replace(/\n{3,}/g, '\n\n')

const oneOption = (label: string, title: string) =>
  `${label}${/[?!:.]$/.test(label) ? '' : ':'} ${title}`

const severalOptions = (label: string, titles: readonly string[]) =>
  [label, ...titles.map((title) => `- ${title}`)].join('\n')

/** The places of the options that would have put this into the field. */
function chosenBy(label: string, options: readonly Option[], several: boolean, reply: string) {
  const said = tidy(reply)
  if (!several) {
    const at = options.findIndex(({ title }) => tidy(oneOption(label, title)) === said)
    return at < 0 ? [] : [at]
  }
  const [first, ...lines] = said.split('\n')
  const chosen: number[] = []
  if (first !== tidy(label)) return chosen
  for (const line of lines) {
    const at = options.findIndex(
      ({ title }, at) => at > (chosen.at(-1) ?? -1) && line === tidy(`- ${title}`),
    )
    if (at < 0) return []
    chosen.push(at)
  }
  return chosen
}

/** The words for a form: its label, and a line for each field with a value. */
function filled(label: string, fields: readonly AskedField[], values: Values) {
  const lines = fields.flatMap((field, index) => {
    const value = values[`f${index}`]
    if (field.type === 'yes or no') return `- ${field.label}: ${value ? 'yes' : 'no'}`
    if (value === null || value === undefined || String(value).trim() === '') return []
    return `- ${field.label}: ${String(value).trim().replaceAll('\n', '\n  ')}`
  })
  return [label, ...lines].join('\n')
}

const decimal = /^[+-]?(\d+(\.\d*)?|\.\d+)$/

/** What is wrong with the number fields, if anything. */
function notNumbers(fields: readonly AskedField[], values: Values) {
  const wrong = fields.flatMap(({ type }, index) => {
    const text = String(values[`f${index}`] ?? '').trim()
    if (type !== 'number' || !text || decimal.test(text)) return []
    return [[`f${index}`, 'Write a number, such as 2.5.']]
  })
  return wrong.length ? Object.fromEntries(wrong) : undefined
}

/** When the room for the tool last changed. Then everything in it may have moved. */
let movedAt = Number.NEGATIVE_INFINITY
let isListening = false

/** Milliseconds in which what just appeared can't be pressed, as in Flab's own strip (0057). */
const wait = 500

export function ask(place: HTMLElement, data: Question, asking: Asking | undefined): Asked {
  const all = make('div', 'flab-block flab-ask')
  place.append(all)
  const body = make('div')
  const note = make('p', 'flab-quiet flab-small')
  note.setAttribute('role', 'status')
  all.append(body, note)

  // Somebody who clicks on and on in one place never presses what appeared there.
  let since = performance.now()
  // A press can make the part below the tool grow, and then another button is under the pointer.
  if (!isListening) {
    isListening = true
    addEventListener('resize', () => {
      movedAt = performance.now()
    })
  }
  const isMeant = () => {
    const now = performance.now()
    const is = now - Math.max(since, movedAt) >= wait
    if (!is) since = now
    return is
  }

  /** `pressed` is the option that was pressed, which is marked once its words are in the field. */
  async function put(text: string, pressed?: HTMLButtonElement) {
    if (!asking || !isMeant()) return
    setText(note, '')
    try {
      const { result, reason } = await asking.put(readable(text))
      if (result === 'done') {
        since = performance.now()
        if (pressed) mark(pressed)
      }
      setText(
        note,
        result === 'done'
          ? 'It is in the field below. Nothing is sent yet.'
          : (reason ?? 'It didn’t get into the field.'),
      )
    } catch (error) {
      setText(note, error instanceof Error ? error.message : String(error))
    }
  }

  /**
   * The tool can't see the field, so the mark says what was done and not what the field still has.
   */
  function mark(pressed: HTMLButtonElement) {
    for (const option of body.querySelectorAll('button.flab-option')) {
      option.setAttribute('aria-pressed', String(option === pressed))
      option.querySelector('.flab-yours')?.remove()
    }
    pressed
      .querySelector('.flab-said')
      ?.prepend(make('strong', 'flab-yours', 'Put into the field'), ' ')
  }

  /** What can be chosen or filled in, with nothing to press. */
  function list(chosen: readonly number[]) {
    const rows: readonly { title: string; note?: string | undefined }[] =
      data.show === 'choice'
        ? data.options
        : data.fields.map(({ label, hint }) => ({ title: label, note: hint }))
    const element = make('ul', 'flab-offered')
    element.append(
      ...rows.map(({ title, note }, index) => {
        const item = make('li')
        item.append(coded(make('span', 'flab-name'), title))
        if (note) item.append(' ', coded(make('span', 'flab-quiet'), note))
        // In front, so that it is in the same place however long the rest is.
        if (chosen.includes(index)) item.prepend(make('strong', 'flab-yours', 'Your answer'), ' ')
        return item
      }),
    )
    return element
  }

  function open() {
    if (data.show === 'form') {
      const fields: Field[] = data.fields.map(
        ({ label, type, required, hint, options }, index) => ({
          name: `f${index}`,
          label,
          // A number is read here, from what was typed, so that nothing is rounded unseen.
          type: type === 'number' ? 'text' : type,
          required,
          ...(hint !== undefined && { hint }),
          ...(options && { options }),
        }),
      )
      const start = data.fields.map(({ value }, index) => [`f${index}`, value ?? null])
      form(body, {
        label: data.label.replaceAll('`', ''),
        fields,
        submit: 'Put into the field',
        onSubmit: (values) =>
          notNumbers(data.fields, values) ?? put(filled(data.label, data.fields, values)),
      }).show(Object.fromEntries(start))
      for (const [index, element] of body.querySelectorAll('.flab-field').entries()) {
        const input = element.querySelector('input')
        if (input && data.fields[index]?.type === 'number') input.inputMode = 'decimal'
      }
      const warning = 'Don’t enter passwords or keys here. What you write goes to the agent.'
      body.append(make('p', 'flab-quiet flab-small', warning))
      return
    }
    const element = make('ul', 'flab-options')
    const boxes: HTMLInputElement[] = []
    element.append(
      ...data.options.map(({ title, note }) => {
        const item = make('li')
        const words = [coded(make('span', 'flab-name'), title)]
        if (note) words.push(coded(make('span', 'flab-quiet flab-small'), note))
        const pressed = data.several ? make('label', 'flab-option') : make('button', 'flab-option')
        const text = make('span', 'flab-said')
        text.append(...words.flatMap((word, at) => (at ? [' ', word] : [word])))
        if (pressed instanceof HTMLButtonElement) {
          pressed.type = 'button'
          pressed.append(text)
          pressed.onclick = () => void put(oneOption(data.label, title), pressed)
          // A key that is held down isn't pressed again and again.
          pressed.onkeydown = (event) => {
            if (event.repeat) event.preventDefault()
          }
        } else {
          const box = make('input')
          box.type = 'checkbox'
          boxes.push(box)
          pressed.append(box, text)
        }
        item.append(pressed)
        return item
      }),
    )
    body.append(element)
    if (data.several) {
      const button = make('button', 'flab-button', 'Put into the field')
      button.type = 'button'
      button.onclick = () => {
        const ticked = data.options.filter((_, at) => boxes[at]?.checked)
        if (ticked.length === 0) return setText(note, 'Tick at least one first.')
        void put(
          severalOptions(
            data.label,
            ticked.map(({ title }) => title),
          ),
        )
      }
      body.append(button)
    }
    const own = 'Or write your own answer in the field below.'
    body.append(make('p', 'flab-quiet flab-small flab-own', own))
  }

  let now: string | undefined
  return {
    replied(reply) {
      const state = reply === undefined ? (asking ? 'open' : 'listed') : `replied ${reply}`
      if (state === now) return
      now = state
      body.replaceChildren()
      setText(note, '')
      if (state === 'open') return open()
      const chosen =
        reply !== undefined && data.show === 'choice'
          ? chosenBy(data.label, data.options, data.several, reply)
          : []
      body.append(list(chosen))
      if (reply !== undefined && chosen.length === 0) {
        body.append(make('p', 'flab-quiet flab-small', 'Answered below'))
      }
    },
  }
}

export const askStyle = `
.flab-answered .flab-ask { gap: 8px; }
/* Empty, it takes no room, but stays there, so that a screen reader is told what comes into it. */
.flab-answered .flab-ask > p:empty { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
/* What Flab says after a press stands where the hint was, so that nothing above it moves. */
.flab-answered .flab-ask:has(> [role=status]:not(:empty)) .flab-own { display: none; }
.flab-answered .flab-ask > div { display: flex; flex-direction: column; gap: 8px; }
.flab-answered .flab-ask ul { display: grid; gap: 6px; margin: 0; padding: 0; list-style: none; }
.flab-answered .flab-ask li { margin: 0; }
.flab-answered .flab-ask .flab-option {
  display: flex; align-items: baseline; gap: 10px; width: 100%; min-height: 44px; padding: 9px 14px;
  border: 1px solid var(--flab-line); border-radius: var(--flab-shape-item); text-align: left; cursor: pointer;
}
/* Only with a pointer that can hover, and unlike the outline of what was chosen. */
@media (hover: hover) { .flab-answered .flab-ask .flab-option:hover { background: var(--flab-quiet); } }
@media (hover: none) { .flab-answered .flab-ask .flab-button:hover { box-shadow: none; } }
.flab-answered .flab-ask .flab-option[aria-pressed=true] { border-color: var(--flab-selected-text); box-shadow: inset 0 0 0 1px var(--flab-selected-text); }
.flab-answered .flab-ask input[type=checkbox] { flex: none; width: 18px; height: 18px; margin: 0; align-self: center; accent-color: var(--flab-accent-fill); }
.flab-answered .flab-said { display: flex; flex-wrap: wrap; column-gap: 10px; min-width: 0; overflow-wrap: anywhere; }
.flab-answered .flab-said .flab-name { font-weight: 600; unicode-bidi: isolate; }
.flab-answered .flab-ask > div > .flab-button { align-self: start; }
/* The form block fills its button, which here would look like Flab's own "Send". */
.flab-answered .flab-ask .flab-button.flab-main { background: var(--flab-quiet); color: var(--flab-text); }
.flab-answered ul.flab-offered li { padding: 2px 0; overflow-wrap: anywhere; }
.flab-answered .flab-offered .flab-name { unicode-bidi: isolate; }
.flab-answered .flab-yours { padding: 0 8px; border: 1px solid var(--flab-selected-text); border-radius: var(--flab-shape-label); color: var(--flab-selected-text); font-size: var(--flab-type-size-small); white-space: nowrap; }
`
