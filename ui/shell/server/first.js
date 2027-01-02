// Flab puts this before everything else in the page of a tool. It says that somebody pressed
// something for the tool, with a key or without one, and never what. A Tab only passes by, and a key
// that is held down can have begun elsewhere. Escape is for Flab, and a key such as Shift does nothing
// alone.
//
// It also takes the keys of Flab's own actions, which Flab's page says and which the tool doesn't get
// to hear. This says only which action was meant.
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
  const hasAlt = getter(KeyboardEvent, 'altKey')
  const hasShift = getter(KeyboardEvent, 'shiftKey')
  const code = getter(KeyboardEvent, 'code')
  const said = getter(MessageEvent, 'data')
  const method = (one) => Function.prototype.call.bind(one)
  const part = method(String.prototype.slice)
  const upper = method(String.prototype.toUpperCase)
  const stop = method(Event.prototype.stopImmediatePropagation)
  const prevent = method(Event.prototype.preventDefault)
  const now = performance.now.bind(performance)
  const tell = port1.postMessage.bind(port1)
  // A press with a mouse or a finger moves the keyboard here, and Flab takes that back unless it hears
  // of the press first. In WebKit the port nearly always tells too late for that, and a message to the
  // window doesn't. The tool can send one too, so Flab's name a secret that the tool never sees.
  const page = parent === window ? undefined : parent
  const secret = crypto.getRandomValues(new Uint32Array(4)).join()
  // The keys of Flab's actions: keys and their action in turn. Read by index only, since the tool
  // can change the methods of a list. How they are written is as `chordOf` in the page's `keys.ts`.
  let keys = []
  port1.onmessage = (event) => (keys = said(event))
  const chordOf = (event) => {
    const at = code(event)
    let name = key(event)
    if (part(at, 0, 5) === 'Digit') name = part(at, 5)
    else if (at === 'Backquote') name = '`'
    else if (hasAlt(event) && part(at, 0, 3) === 'Key') name = part(at, 3)
    if (name === ' ') name = 'Space'
    if (name.length === 1) name = upper(name)
    // One by one: taking a list apart runs code that the tool can replace.
    const meta = hasMeta(event)
    const above = name === '`'
    return (
      (hasControl(event) || (meta && !above) ? 'Ctrl+' : '') +
      (meta && above ? 'Meta+' : '') +
      (hasAlt(event) ? 'Alt+' : '') +
      (hasShift(event) ? 'Shift+' : '') +
      name
    )
  }
  // The palette and the questions of Flab are outside this page. While one is open, the browser takes
  // the keyboard away from here, so it goes back to where it was.
  let place
  addEventListener(
    'keydown',
    (event) => {
      // Only a person's press is trusted, and no script can change that.
      if (!event.isTrusted) return
      const chord = chordOf(event)
      for (let at = 0; at < keys.length; at += 2) {
        if (keys[at] !== chord) continue
        prevent(event)
        stop(event)
        if (isHeld(event)) return
        place = document.activeElement
        tell(keys[at + 1])
        return
      }
    },
    true,
  )
  addEventListener('focusin', () => (place = undefined))
  addEventListener('focus', ({ target }) => {
    if (target !== window) return
    if (document.activeElement === document.body) place?.focus?.()
    place = undefined
  })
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
