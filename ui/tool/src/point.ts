/**
 * Lets the person choose a part of this tool, so that they can say what should change there. Flab
 * starts it, and the tool itself doesn't notice. See `docs/decisions/0014-isolated-tools.md#the-tools-own-page-says-what-you-point-at`.
 */
import { madeAt } from './blocks/block.ts'
import { addStyle, make, setText } from './blocks/dom.ts'
import { mostOfAPart, type Part } from './protocol.ts'

/** What stands for the place inside a block: a row, a cell, a bar. */
const inside =
  'li, tr, th, [role=row], [role=columnheader], .row, .flab-line, .flab-field, button, p'

let end: (() => void) | undefined

/** Calls `choose` once: with what the person chose, or with nothing if they don't want to. */
export function point(on: boolean, choose: (part: Part | null) => void) {
  end?.()
  if (!on) return
  addStyle(style)
  const frame = make('div', 'flab-choosing')
  const words = make('span')
  words.setAttribute('role', 'status')
  frame.append(words)
  document.body.append(frame)
  let now: Element | undefined

  function look(element: Element | undefined) {
    now = element
    frame.hidden = !element
    if (!element) return
    const { left, top, width, height } = element.getBoundingClientRect()
    // Its edges stay visible, also around something that is larger than the page.
    const [x, y] = [Math.max(0, left), Math.max(0, top)]
    Object.assign(frame.style, {
      left: `${x}px`,
      top: `${y}px`,
      width: `${Math.min(innerWidth, left + width) - x}px`,
      height: `${Math.min(innerHeight, top + height) - y}px`,
    })
    setText(words, nameOf(element))
  }

  function finish(part: Part | null) {
    end?.()
    choose(part)
  }

  function at(event: Event) {
    const { target } = event
    if (
      !(target instanceof Element) ||
      target === document.body ||
      target === document.documentElement
    )
      return undefined
    return target
  }

  /** The tool must not notice any of this. */
  function hold(event: Event) {
    event.preventDefault()
    event.stopImmediatePropagation()
  }

  const stop = new AbortController()
  const options = { capture: true, signal: stop.signal }
  for (const name of ['pointerdown', 'pointerup', 'mousedown', 'mouseup', 'dblclick', 'keyup']) {
    addEventListener(name, hold, options)
  }
  addEventListener(
    'pointermove',
    (event) => {
      const target = at(event)
      look(target && partOf(target))
    },
    options,
  )
  addEventListener(
    'click',
    (event) => {
      hold(event)
      const target = at(event)
      if (target) finish(describe(partOf(target), target))
    },
    options,
  )
  addEventListener('scroll', () => look(now), options)
  addEventListener(
    'keydown',
    (event) => {
      if (event.ctrlKey || event.metaKey || event.altKey) return
      const back = event.key === 'ArrowUp' || event.key === 'ArrowLeft' || event.shiftKey
      if (event.key === 'Escape') {
        hold(event)
        return finish(null)
      }
      if (event.key === 'Enter' || event.key === ' ') {
        hold(event)
        if (now) finish(describe(now, now))
        return
      }
      if (event.key !== 'Tab' && !event.key.startsWith('Arrow')) return
      hold(event)
      const all = parts()
      const place = now ? all.indexOf(now) : back ? 0 : -1
      const next = all[(place + (back ? -1 : 1) + all.length) % all.length]
      next?.scrollIntoView({ block: 'nearest' })
      look(next)
    },
    options,
  )
  end = () => {
    stop.abort()
    frame.remove()
    end = undefined
  }
  look(parts()[0])
}

/** The whole block, or an element that the tool made itself. */
const partOf = (element: Element) => element.closest('.flab-block') ?? element

/** Everything that the keyboard can go to, in the order of the page. */
function parts() {
  return [...document.body.querySelectorAll('*')].filter((element) => {
    if (element.closest('.flab-choosing') || partOf(element) !== element) return false
    const isWhole =
      element.classList.contains('flab-block') ||
      element.childElementCount === 0 ||
      element.matches('button, a, label, input, select, textarea, svg, canvas')
    return isWhole && element.checkVisibility() && element.getBoundingClientRect().height > 0
  })
}

const blockOf = (element: Element) =>
  [...element.classList].find((name) => name !== 'flab-block' && name.startsWith('flab-'))?.slice(5)

/** What a block calls itself is on an element in it. */
function labelOf(element: Element) {
  const named = element.matches('[aria-label]') ? element : element.querySelector('[aria-label]')
  return named?.getAttribute('aria-label') ?? ''
}

function nameOf(element: Element) {
  const isBlock = element.classList.contains('flab-block')
  const what = isBlock ? (blockOf(element) ?? 'block') : element.tagName.toLowerCase()
  const name = labelOf(element) || (isBlock ? '' : textOf(element).slice(0, 40))
  return name ? `${what}: ${name}` : what
}

/** As a person sees it, so there's a space between two cells. */
function textOf(element: Element) {
  // biome-ignore lint/performance/useDomNodeTextContent: that would join the cells of a row
  const text = element instanceof HTMLElement ? element.innerText : element.textContent
  return (text ?? '').replace(/\s+/g, ' ').trim()
}

function describe(part: Element, target: Element): Part {
  const isBlock = part.classList.contains('flab-block')
  const near = isBlock ? (target.closest(inside) ?? part) : part
  const chosen = part.contains(near) ? near : part
  return {
    what: (isBlock ? (blockOf(part) ?? 'block') : part.tagName.toLowerCase()).slice(
      0,
      mostOfAPart.what,
    ),
    isBlock,
    label: labelOf(part).slice(0, mostOfAPart.label),
    text: textOf(chosen).slice(0, mostOfAPart.text),
    stack: (madeAt.get(part) ?? '').slice(0, mostOfAPart.stack),
  }
}

const style = `
.flab-choosing {
  position: fixed; z-index: 2147483647; box-sizing: border-box; pointer-events: none;
  border: 2px solid var(--flab-accent-fill); border-radius: 4px;
}
.flab-choosing[hidden] { display: none; }
.flab-choosing > span {
  position: absolute; top: 0; left: 0; max-width: 100%; padding: 1px 8px; overflow: hidden;
  background: var(--flab-accent-fill); color: var(--flab-accent-text);
  font: 600 var(--flab-type-size-small) / 1.6 var(--flab-type-text);
  text-overflow: ellipsis; white-space: nowrap;
}
`
