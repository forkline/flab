// For development only. Tells Flab which element somebody points at in its preview of this page.
// It answers only a page on this computer that shows this one in a frame, and changes nothing here.
if (top !== self) {
  const textOf = (element) => (element.innerText ?? element.textContent ?? '').slice(0, 300)
  const labelOf = (element) =>
    ['aria-label', 'alt', 'title', 'placeholder']
      .map((name) => element.getAttribute(name))
      .find(Boolean) ?? ''

  const selectorOf = (element) => {
    const parts = []
    for (let at = element; at && at !== document.documentElement; at = at.parentElement) {
      if (at.id) {
        parts.unshift(`#${CSS.escape(at.id)}`)
        break
      }
      const alike = [...(at.parentElement?.children ?? [])].filter(
        (one) => one.localName === at.localName,
      )
      const classes = [...at.classList].slice(0, 2).map((name) => `.${CSS.escape(name)}`)
      const which = alike.length > 1 ? `:nth-of-type(${alike.indexOf(at) + 1})` : ''
      parts.unshift(CSS.escape(at.localName) + classes.join('') + which)
      if (document.querySelectorAll(parts.join(' > ')).length === 1) break
    }
    return parts.join(' > ')
  }

  const describe = (element) => {
    if (!element) return null
    const { x, y, width, height } = element.getBoundingClientRect()
    return {
      box: [x, y, width, height],
      name: element.localName,
      label: labelOf(element),
      text: textOf(element),
      selector: selectorOf(element),
      address: location.pathname + location.search + location.hash,
      scrolled: [scrollX, scrollY],
    }
  }

  const holds = (element, [x, y, width, height]) => {
    const box = element.getBoundingClientRect()
    return (
      box.left <= x + 4 &&
      box.top <= y + 4 &&
      box.right >= x + width - 4 &&
      box.bottom >= y + height - 4
    )
  }

  // What one can go to with the keyboard, in the order of the page.
  const parts = () =>
    [...document.body.querySelectorAll('*')].filter(
      (element) =>
        (element.childElementCount === 0 || element.matches('button, a, label, select, svg')) &&
        !element.parentElement.closest('button, a, label, select, svg') &&
        element.getBoundingClientRect().height > 0 &&
        element.checkVisibility(),
    )

  let now
  const does = {
    at(...box) {
      const [x, y, width, height] = box
      now = document.elementFromPoint(x + width / 2, y + height / 2)
      while (now?.parentElement && now !== document.body && !holds(now, box))
        now = now.parentElement
    },
    next(step) {
      const all = parts()
      const place = now ? all.indexOf(now) : -1
      now = all[(Math.max(place, step < 0 ? 0 : -1) + step + all.length) % all.length]
      now?.scrollIntoView({ block: 'nearest', behavior: 'instant' })
    },
    find(selector) {
      now = document.querySelector(selector)
      now?.scrollIntoView({ block: 'center', behavior: 'instant' })
    },
    scroll(x, y, right, down) {
      let at = document.elementFromPoint(x, y)
      const moves = (element) => {
        const before = element.scrollTop + element.scrollLeft
        element.scrollBy({ left: right, top: down, behavior: 'instant' })
        return element.scrollTop + element.scrollLeft !== before
      }
      while (at && !moves(at)) at = at.parentElement
      now = document.elementFromPoint(x, y)
    },
  }

  addEventListener('message', ({ data, origin, source, ports: [port] }) => {
    const isFlab = source === top && /^http:\/\/localhost(:\d+)?$/.test(origin)
    if (!isFlab || data?.flab !== 'point' || !port) return
    now = undefined
    port.onmessage = ({ data: [number, what, ...how] }) => {
      does[what]?.(...how)
      port.postMessage([number, describe(now)])
    }
    port.postMessage('here')
  })
}
