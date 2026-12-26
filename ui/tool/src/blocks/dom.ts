/** Small helpers for making elements. Text from outside only ever becomes text, never HTML. */

export function make<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  className = '',
  text?: string,
): HTMLElementTagNameMap[Tag] {
  const element = document.createElement(tag)
  if (className) element.className = className
  if (text !== undefined) element.textContent = text
  return element
}

export function draw<Tag extends keyof SVGElementTagNameMap>(
  tag: Tag,
  attributes: Record<string, string | number>,
  text?: string,
): SVGElementTagNameMap[Tag] {
  const element = document.createElementNS('http://www.w3.org/2000/svg', tag)
  for (const [name, value] of Object.entries(attributes)) element.setAttribute(name, String(value))
  if (text !== undefined) element.textContent = text
  return element
}

/** Leaves the element alone if nothing changed, so that text somebody selected stays selected. */
export function setText(element: Element, text: string) {
  if (element.textContent !== text) element.textContent = text
}

export function setAttribute(element: Element, name: string, value: string | undefined) {
  if (value === undefined) element.removeAttribute(name)
  else if (element.getAttribute(name) !== value) element.setAttribute(name, value)
}

const added = new Set<string>()

/** A block brings its own style, once, and only when it's used. */
export function addStyle(css: string) {
  if (added.has(css)) return
  added.add(css)
  const sheet = new CSSStyleSheet()
  sheet.replaceSync(css)
  document.adoptedStyleSheets.push(sheet)
}

/** Moves an element and keeps the focus in it. */
export function move(parent: Element, child: Element, before: Element | null) {
  // `moveBefore` moves an element without resetting it. A new element can't be moved.
  if (child.isConnected && 'moveBefore' in parent) {
    ;(parent as unknown as { moveBefore(node: Node, child: Node | null): void }).moveBefore(
      child,
      before,
    )
    return
  }
  const focused = document.activeElement
  const had = child.contains(focused)
  parent.insertBefore(child, before)
  if (had) (focused as HTMLElement).focus({ preventScroll: true })
}

/**
 * Makes `parent` hold exactly these children, moving as few as possible. An element that keeps its
 * place keeps its focus, its scroll position and the text selected in it.
 */
export function setChildren(parent: Element, children: Element[]) {
  const keep = new Set(children)
  for (const child of [...parent.children]) if (!keep.has(child)) child.remove()
  children.forEach((child, index) => {
    const there = parent.children[index]
    if (there === child) return
    move(parent, child, there ?? null)
  })
}

let lastId = 0
export const newId = () => `flab-${++lastId}`

// Control characters, and the ones that change the direction of text without being seen. A log can
// hide something with them, and a diff can show other code than what a computer reads.
// biome-ignore lint/suspicious/noControlCharactersInRegex: finding them is the point
const invisible = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u200e\u200f\u202a-\u202e\u2066-\u2069]/g

/** Makes characters visible that would otherwise hide or reorder text. */
export function revealHidden(text: string) {
  return text.replace(invisible, (character) => {
    const code = character.charCodeAt(0)
    return code < 32
      ? String.fromCharCode(0x2400 + code)
      : `⟨${code.toString(16).toUpperCase().padStart(4, '0')}⟩`
  })
}
