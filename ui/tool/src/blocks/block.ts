import { addStyle, make } from './dom.ts'

/**
 * What every block gives back. Make a block once, keep it, and give it new data whenever there is
 * some.
 */
export interface Block<Data, Options> {
  /** The block's own element, inside the place you gave. */
  readonly element: HTMLElement
  /**
   * Shows this data instead of what was there. Scroll position, selection and focus stay.
   * `undefined` and an empty list show the empty state.
   */
  show(data: Data | undefined): void
  /**
   * For when what was there no longer applies, such as after another selection. Hides it, and the
   * next data starts at the top. Don't call it for a refresh.
   */
  loading(): void
  /**
   * Says what happened and what to do about it. If data was showing, it stays below the message.
   * `again` adds a button.
   */
  fail(what: string, todo: string, again?: () => void): void
  /** Changes some options and keeps the rest. */
  change(options: Partial<Options>): void
  remove(): void
}

/** Options are plain data, so a panel's YAML can hold them. Only `on...` options are functions. */
export interface BlockOptions {
  /** What this shows, for people who can't see it. Use the words of the title above it. */
  label?: string
  /** What to say when there is nothing to show. */
  empty?: string
}

type State = 'loading' | 'empty' | 'ready'

/** Where the tool made each block, as the stack of an error, for a person who points at it. */
export const madeAt = new WeakMap<Element, string>()

interface Parts<Data, Options> {
  /** Everything except the messages. */
  body: HTMLElement
  /** Draws the data. Runs again when the data or the options change. */
  draw(data: Data, options: Options): void
  /** Runs before `draw` when `change` was called, with only what changed. */
  changed?(options: Partial<Options>): void
  isEmpty?(data: Data): boolean
  /** The elements that go back to the top after `loading`. */
  scrollers?: HTMLElement[]
  remove?(): void
}

/** The part that all blocks share: the element, the three other states, and updates. */
export function createBlock<Data, Options extends BlockOptions>(
  place: Element,
  name: string,
  style: string,
  options: Options,
  parts: Parts<Data, Options>,
): Block<Data, Options> {
  addStyle(shared)
  addStyle(style)
  const { body, scrollers = [] } = parts
  const element = make('div', `flab-block flab-${name}`)
  madeAt.set(element, new Error().stack ?? '')
  const message = make('div', 'flab-message')
  // Focus rests here while the element that had it is hidden.
  message.tabIndex = -1
  const problem = make('div', 'flab-problem')
  element.append(message, problem, body)
  place.append(element)

  let current = { ...options }
  let data: Data | undefined
  let state: State
  let held: HTMLElement | undefined

  function enter(next: State) {
    const was = state
    state = next
    element.dataset.state = next
    problem.hidden = true
    problem.replaceChildren()
    if (next === 'ready') {
      const hadFocus = document.activeElement === message
      message.hidden = true
      message.textContent = ''
      body.hidden = false
      if (was && was !== 'ready') {
        for (const scroller of scrollers) scroller.scrollTo(0, 0)
        if (hadFocus) focusAgain()
      }
      return
    }
    if (was === 'ready' && body.contains(document.activeElement)) {
      held = document.activeElement as HTMLElement
    }
    message.setAttribute('role', 'status')
    message.textContent = next === 'loading' ? 'Loading…' : (current.empty ?? 'Nothing here yet.')
    message.hidden = false
    if (held && was === 'ready') message.focus({ preventScroll: true })
    body.hidden = true
  }

  function focusAgain() {
    const others = body.querySelectorAll<HTMLElement>(
      'button, input, select, textarea, [tabindex="0"]',
    )
    const target = held?.isConnected ? held : [...others].find((one) => one.checkVisibility())
    held = undefined
    target?.focus({ preventScroll: true })
  }

  function draw() {
    if (data === undefined) return
    try {
      if (parts.isEmpty?.(data)) return enter('empty')
      // Hidden elements have no size, so a block that measures itself has to be visible first.
      if (state !== 'ready') {
        body.hidden = false
        parts.draw(data, current)
        enter('ready')
      } else {
        parts.draw(data, current)
        problem.hidden = true
        element.dataset.state = 'ready'
      }
    } catch (error) {
      console.error(error)
      data = undefined
      block.fail(
        `This data can't be shown as ${name}. ${(error as Error).message}`,
        'Check the data and the options that this tool passes on.',
      )
    }
  }

  const block: Block<Data, Options> = {
    element,
    show(next) {
      data = next
      if (next === undefined) enter('empty')
      else draw()
    },
    loading() {
      data = undefined
      enter('loading')
    },
    fail(what, todo, again) {
      if (data === undefined) {
        if (state === 'ready') enter('loading')
        message.hidden = true
        body.hidden = true
      }
      element.dataset.state = 'error'
      problem.setAttribute('role', 'alert')
      const words = make('p')
      words.append(make('strong', '', what), ' ', make('span', '', todo))
      problem.replaceChildren(words)
      if (again) {
        const button = make('button', 'flab-button', 'Try again')
        button.type = 'button'
        button.onclick = again
        problem.append(button)
      }
      problem.hidden = false
    },
    change(changes) {
      current = { ...current, ...changes }
      parts.changed?.(changes)
      if (data !== undefined) draw()
      else if (state === 'empty') enter('empty')
    },
    remove() {
      parts.remove?.()
      element.remove()
    },
  }
  enter('loading')
  return block
}

/** For blocks that show rows. Fails with words that a person who writes a panel understands. */
export function hasNoRows(data: readonly unknown[] | null) {
  if (data === null) return true
  if (!Array.isArray(data)) throw new Error('It needs a list of rows.')
  return data.length === 0
}

/** For what looks like a part of a block and isn't made with `createBlock`. */
export const addSharedStyle = () => addStyle(shared)

const shared = `
.flab-block, .flab-block *, .flab-block ::before, .flab-block ::after { box-sizing: border-box; }
.flab-block {
  container-type: inline-size;
  display: flex;
  flex: none;
  flex-direction: column;
  width: 100%;
  min-width: 0;
  color: var(--flab-text);
  font: var(--flab-type-size) / 1.5 var(--flab-type-text);
  overflow-wrap: anywhere;
}
.flab-block [hidden] { display: none !important; }
.flab-block :is(ul, ol, li, dl, dd, p, figure, nav, form) { margin: 0; padding: 0; border: 0; }
.flab-block :is(ul, ol) { list-style: none; }
.flab-block button {
  margin: 0; padding: 0; border: 0; border-radius: 0; background: none; box-shadow: none;
  color: inherit; font: inherit; text-align: inherit;
}
.flab-block :focus-visible { outline: 2px solid var(--flab-selected-text); outline-offset: -2px; }
/* Around it, because its rows would cover a ring inside. */
.flab-block .flab-scroller:focus-visible { outline-offset: 0; }
.flab-block .flab-button {
  flex: none; min-height: 44px; padding: 0 19px; border-radius: var(--flab-shape-button);
  background: var(--flab-quiet); color: var(--flab-text); font-weight: 600; text-align: center;
}
.flab-block .flab-button:hover { box-shadow: inset 0 0 0 1px var(--flab-text-quiet); }
.flab-block .flab-button:focus-visible { outline-offset: 2px; }
.flab-block .flab-button.flab-main { background: var(--flab-accent-fill); color: var(--flab-accent-text); }
.flab-block .flab-button[aria-disabled=true] { background: var(--flab-quiet); color: var(--flab-text-quiet); }
.flab-quiet { color: var(--flab-text-quiet); }
.flab-small { font-size: var(--flab-type-size-small); }
.flab-pill {
  display: inline-block; max-width: 100%; padding: 1px 11px; overflow: hidden;
  border-radius: var(--flab-shape-label); background: var(--flab-quiet); color: var(--flab-text-quiet);
  font-size: 13px; font-weight: 600; line-height: 1.6; text-align: left; text-overflow: ellipsis;
  vertical-align: middle; white-space: nowrap;
}
.flab-pill::first-letter { text-transform: uppercase; }
.flab-pill[data-tone=good] { background: var(--flab-good-fill); color: var(--flab-good-text); }
.flab-pill[data-tone=attention] { background: var(--flab-attention-fill); color: var(--flab-attention-text); }
.flab-pill[data-tone=bad] { background: var(--flab-bad-fill); color: var(--flab-bad-text); }
.flab-pill[data-tone=running] { background: var(--flab-selected-fill); color: var(--flab-selected-text); }
.flab-message { padding: 10px 0; color: var(--flab-text-quiet); }
.flab-message:focus { outline: none; }
/* Most data is there at once, and a word that only flashes is a nuisance. */
[data-state=loading] > .flab-message { animation: flab-wait 150ms step-end; }
@keyframes flab-wait { from { opacity: 0; } }
.flab-problem {
  display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px;
  margin-bottom: 8px; padding: 10px 14px; border-radius: var(--flab-shape-item);
  background: var(--flab-attention-fill); color: var(--flab-attention-text);
}
.flab-problem p { flex: 0 1 auto; min-width: 0; max-width: var(--flab-reading-width, 70ch); }
.flab-problem .flab-button { background: var(--flab-panel); }
/* Blocks that scroll by themselves. They're never taller than the tool, and shrink in a flex box. */
.flab-block:has(> .flab-scrolls) { flex: 0 1 auto; min-height: 0; max-height: 100%; }
.flab-scrolls { display: flex; flex-direction: column; min-height: 0; }
.flab-scroller {
  position: relative; min-width: 0; min-height: 0; overflow: auto;
  max-height: calc(100vh - 2 * var(--flab-space-frame, 10px));
}
.flab-hidden-words {
  position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap;
}
`
