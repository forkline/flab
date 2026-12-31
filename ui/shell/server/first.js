// Flab puts this before everything else in the page of a tool. It says that somebody pressed
// something for the tool, with a key or without one, and never what. A Tab only passes by, and a key
// that is held down can have begun elsewhere. Escape, Ctrl+K and Ctrl+I are for Flab, and a key such as
// Shift does nothing alone.
{
  const { port1, port2 } = new MessageChannel()
  // Taken before the tool's own code can put something else in their place.
  const getter = ({ prototype }, name) =>
    Function.prototype.call.bind(Object.getOwnPropertyDescriptor(prototype, name).get)
  const time = getter(Event, 'timeStamp')
  const key = getter(KeyboardEvent, 'key')
  const isHeld = getter(KeyboardEvent, 'repeat')
  const hasControl = getter(KeyboardEvent, 'ctrlKey')
  const hasMeta = getter(KeyboardEvent, 'metaKey')
  const now = performance.now.bind(performance)
  const tell = port1.postMessage.bind(port1)
  // A press with a mouse or a finger moves the keyboard here, and Flab takes that back unless it hears
  // of the press first. In WebKit the port nearly always tells too late for that, and a message to the
  // window doesn't. The tool can send one too, so Flab's name a secret that the tool never sees.
  const page = parent === window ? undefined : parent
  const secret = crypto.getRandomValues(new Uint32Array(4)).join()
  // Only a person's press is trusted, and no script can change that.
  const listen = (type, counts) =>
    addEventListener(
      type,
      (event) => {
        if (!event.isTrusted || !counts(event)) return
        const isPointer = type === 'pointerdown'
        if (isPointer) page?.postMessage([secret, now(), time(event)], '*')
        tell([now(), time(event), isPointer])
      },
      true,
    )
  listen('pointerdown', () => true)
  listen('keydown', (event) => {
    if (isHeld(event)) return false
    // No method of a text or a list, since the tool can change those.
    switch (key(event)) {
      case 'Tab':
      case 'Escape':
      case 'Shift':
      case 'Control':
      case 'Alt':
      case 'AltGraph':
      case 'Meta':
      case 'CapsLock':
        return false
      case 'k':
      case 'K':
      case 'i':
      case 'I':
        return !hasControl(event) && !hasMeta(event)
    }
    return true
  })
  // Flab can take the keyboard out of this page before it hears of the press, and then gives it back.
  // The browser has forgotten by then which field had it.
  let [chosen, until] = [undefined, 0]
  addEventListener('pointerdown', () => ([chosen, until] = [undefined, now() + 1_000]), true)
  addEventListener('focusin', (event) => (chosen = event.composedPath()[0]), true)
  addEventListener('focus', ({ target }) => {
    if (target !== window || now() > until || document.activeElement !== document.body) return
    chosen?.focus({ preventScroll: true })
  })
  page?.postMessage(['flab:presses', secret], '*', [port2])
  tell([now()])
  // What is left is what the tool wrote.
  document.currentScript.remove()
}
