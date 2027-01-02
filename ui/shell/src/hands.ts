/**
 * Where the keyboard goes when nobody says it: into the field of the conversation in sight, in every
 * workspace that has one. Not on a screen for fingers, where it would open the keys over the page, and
 * not while the strip says that keys may be meant for something else. See
 * `docs/decisions/0057-the-field-is-flabs.md#the-keyboard-is-in-the-field`.
 */
import { tick } from 'svelte'
import { withKeyboard } from './frames.ts'

const forFingers = '(pointer: coarse), (width < 760px)'

/** The field that had the keyboard last. Two conversations can be side by side. */
let last: Element | undefined
let wasKey = false

/** Whether the last press was a key. */
export const byKey = () => wasKey

const fieldsInSight = () =>
  matchMedia(forFingers).matches
    ? []
    : [...document.querySelectorAll<HTMLElement>('textarea[data-draft]')].filter(
        (one) => one.checkVisibility({ visibilityProperty: true }) && !one.closest('[inert]'),
      )

/** `takes` is where it may go: as it is, when somebody is done with something beside it. */
function fieldFor(from: Element | null | undefined, takes = '[data-goes-on]') {
  const fields = fieldsInSight()
  const panel = from?.closest('[data-panel]')
  const field =
    fields.find((one) => panel?.contains(one)) ?? fields.find((one) => one === last) ?? fields[0]
  return field?.closest(takes) ? field : undefined
}

function goTo(field: HTMLElement) {
  if (document.activeElement === field) return
  field.focus({ preventScroll: true })
  // So that nothing thinks that the person went there with a press.
  field.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
}

/** Something beside the field closed by what the person did, such as a list of its buttons. */
export function handBack(opener?: HTMLElement | null) {
  const field = fieldFor(opener)
  if (field) goTo(field)
  else opener?.focus({ preventScroll: true })
}

/**
 * In a tool of Flab's own, the person pressed on mere text, or is done finding. So that the next letter
 * is in the field, and no tool has to say what is typed in it.
 */
export function backFrom(panel: Element | undefined) {
  const field = fieldFor(panel, '[data-is-free]')
  if (!field) return
  // Before the keyboard comes, which would look like one that `Tab` brought out of the tool.
  field.dispatchEvent(new Event('flab:back', { bubbles: true }))
  goTo(field)
}

/** The person chose this conversation from a list. If it asks something, its strip leads there. */
export async function toTalk(id: string) {
  await tick()
  const field = fieldsInSight().find((one) => one.dataset.draft === id)
  if (!field) return
  goTo(field)
  field.dispatchEvent(new CustomEvent('flab:opened', { bubbles: true }))
}

/** For `{@attach}` at each dialog. When it has closed, the person goes on where they write. */
export function modal(dialog: HTMLDialogElement) {
  const from = withKeyboard()
  dialog.showModal()
  return () => {
    // Keys there are for the tool, and a form of a page goes on where it was.
    if (from?.matches('iframe, input, textarea:not([data-draft]), select')) return
    void tick().then(() =>
      // The browser has given the keyboard back by then, and who closed it may have put it elsewhere.
      setTimeout(() => {
        const at = withKeyboard()
        if (document.querySelector('dialog[open]') || (at !== document.body && at !== from)) return
        const field = fieldFor(from)
        if (field) goTo(field)
      }),
    )
  }
}

/** What uses letters itself, or is for more than one key. */
const own =
  'input, textarea, select, [contenteditable], dialog, [popover], [role="menu"], [role="listbox"]'

/** A letter that nothing takes goes into the field. The browser types it there. */
function typeOn(event: KeyboardEvent) {
  const { key, target } = event
  if (event.defaultPrevented || event.repeat || event.isComposing) return
  if (event.ctrlKey || event.altKey || event.metaKey) return
  // `Dead` is the accent before its letter. The space presses a button, and moves a page.
  if (key !== 'Dead' && (key === ' ' || [...key].length !== 1)) return
  if (!(target instanceof Element) || target.closest(own)) return
  // Flab put the keyboard at this panel, because a tool showed something while somebody may type in it.
  if (target.matches('[id^="slot-"]')) return
  if (document.querySelector('dialog[open], :popover-open')) return
  const field = fieldFor(target, '[data-types-on]')
  if (field) goTo(field)
}

/** For as long as the page is there. Gives back what ends it. */
export function watchHands() {
  const ended = new AbortController()
  const { signal } = ended
  const before = { capture: true, signal }
  addEventListener(
    'pointerdown',
    () => {
      wasKey = false
    },
    before,
  )
  addEventListener(
    'keydown',
    () => {
      wasKey = true
    },
    before,
  )
  addEventListener(
    'focusin',
    ({ target }) => {
      if (target instanceof Element && target.matches('textarea[data-draft]')) last = target
    },
    before,
  )
  addEventListener('keydown', typeOn, { signal })
  return () => ended.abort()
}
