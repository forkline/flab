/**
 * What both strips do against a click or a key that was meant for something else. See
 * `docs/decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared`.
 */
import { on } from 'svelte/events'
import { withKeyboard } from '../frames.ts'
import { createKeyboardGuard, onIn, rightOfClick } from './keyboard.ts'
import { Steady } from './steady.svelte.ts'

/** Call it while a component is made. `root` is the strip, and `top` its first line. */
export function createGuard(
  root: () => HTMLElement | undefined,
  top: () => HTMLElement | undefined,
) {
  /**
   * The keyboard was in a tool, and nobody said since that they are here. Keys that arrive may be
   * meant for what the tool draws, such as a form, however slowly they come. So none of them does
   * anything. A mouse or a finger can't be meant for something else.
   */
  let fromTool = $state(withKeyboard() instanceof HTMLIFrameElement)
  const isKey = (event: Event) => !(event instanceof MouseEvent && event.detail > 0)
  /** For a screen reader, when a key did nothing: the buttons don’t look or sound switched off. */
  let refusal = $state('')
  function refuses(event: Event) {
    if (!fromTool || !isKey(event)) return false
    refusal = ''
    // Empty for a moment, so that it is said again.
    requestAnimationFrame(() => {
      if (fromTool) refusal = 'Press Enter to use the keys here'
    })
    return true
  }
  const all: Steady[] = []
  /** Those that `Enter` in the field presses too. */
  const ofField: Steady[] = []
  const waitAgain = () => {
    for (const steady of all) steady.touch()
  }

  // Scrolling moves what is here too, and no size changes with it.
  $effect(() => {
    const look = () => {
      for (const steady of all) steady.look()
    }
    return on(window, 'scroll', look, { capture: true, passive: true })
  })

  const keyboard = createKeyboardGuard(top)
  // Otherwise the keyboard would come out of a tool for somebody who went to it by another button,
  // also to a strip that isn't on the screen any more.
  $effect(() => {
    const elsewhere = ({ target }: Event) => {
      if (!root()?.contains(target as Node | null)) keyboard.left()
    }
    const offs = (['pointerdown', 'keydown'] as const).map((type) =>
      on(window, type, elsewhere, { capture: true }),
    )
    // Who presses a button of Flab's beside this, such as a row of the list, isn't in the tool any more.
    offs.push(
      on(window, 'click', (event) => {
        const isInTool = withKeyboard() instanceof HTMLIFrameElement
        if (!isKey(event) && !isInTool && !root()?.contains(event.target as Node | null)) here()
      }),
    )
    return () => {
      for (const off of offs) off()
    }
  })
  /** The keyboard was brought out of a tool, maybe against what the person wanted. */
  let movedAt = $state<number>()
  $effect(() => {
    if (movedAt === undefined) return
    const timer = setTimeout(() => {
      movedAt = undefined
    }, rightOfClick)
    return () => clearTimeout(timer)
  })

  // The tool's page told of the press only after the keyboard went there.
  $effect(() =>
    onIn(() => {
      fromTool = true
      movedAt = undefined
    }),
  )

  /** The person says that they are here. `inField`: by going into the field with a mouse or a finger. */
  function here(inField = false) {
    if (!fromTool) return
    fromTool = false
    refusal = ''
    movedAt = undefined
    for (const steady of all) steady.touch(inField && ofField.includes(steady))
  }

  /** When something was last pressed here with a mouse or a finger. */
  let pointedAt = -Infinity

  return {
    get fromTool() {
      return fromTool
    },
    get refusal() {
      return refusal
    },
    get movedAt() {
      return movedAt
    },
    keyboard,
    refuses,
    here,
    /** A thing that waits. `placeNow` says where it is, and `inField` that `Enter` in the field is it. */
    steady(placeNow: () => string, inField = false) {
      const steady = new Steady(placeNow, refuses)
      all.push(steady)
      if (inField) ofField.push(steady)
      return steady
    },
    /** For `blur` of the window. */
    onblur(event: FocusEvent) {
      const toTool = withKeyboard() instanceof HTMLIFrameElement
      const taken = keyboard.takeBack(event)
      // Taken back at once, it never was there for the person.
      if (!toTool || taken === 'back') return
      fromTool = true
      movedAt = taken === 'aside' ? event.timeStamp : undefined
    },
    /** A press with a mouse or a finger says it, and so does Flab when it brings the person here. */
    listen(section: HTMLElement) {
      // `on`, so that it runs after what was pressed has done its work, and nothing moves under
      // that.
      const offs = [
        on(section, 'click', (event) => {
          if (!isKey(event)) here(event.target instanceof HTMLTextAreaElement)
        }),
        // Who went into the field and has written or pasted there since means it, however fast that was.
        // What a tool puts there isn't written, and comes with no such event.
        on(section, 'input', ({ target }) => {
          if (!fromTool && target instanceof HTMLTextAreaElement)
            for (const steady of ofField) steady.goOn()
        }),
        // They pressed in Flab's own tool, and nothing there took it. As a press in the field.
        on(section, 'flab:back' as 'change', (event) => {
          pointedAt = event.timeStamp
          here(true)
        }),
        on(section, 'flab:chosen' as 'change', (event) => {
          // The page has put the keyboard where the person chose to go.
          const { activeElement } = document
          if (activeElement instanceof HTMLTextAreaElement)
            keyboard.brought(activeElement, event.timeStamp)
          here()
        }),
      ]
      return () => {
        for (const off of offs) off()
      }
    },
    /** `Enter` on the first line says it too. */
    enters(line: HTMLElement) {
      return on(line, 'keydown', (event) => {
        if (event.key === 'Enter' && !event.repeat) here()
      })
    },
    pointed(event: PointerEvent) {
      pointedAt = event.timeStamp
      keyboard.touch(event)
    },
    /**
     * The keyboard comes from outside, such as with `Tab` from a form in the tool. Keys that are on
     * their way were meant for something else, so every button waits again.
     */
    cameIn(event: FocusEvent) {
      const { relatedTarget, target, timeStamp } = event
      if (target instanceof HTMLElement && target.matches('textarea, input')) keyboard.touch(event)
      if (root()?.contains(relatedTarget as Node | null)) return
      // Somebody who presses something has seen it.
      if (timeStamp - pointedAt < 1_000) return
      waitAgain()
    },
  }
}
