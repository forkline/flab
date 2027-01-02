/** Text from a person, a model or a program only ever becomes text here, and never HTML. */
export function make<Tag extends keyof HTMLElementTagNameMap>(
  tag: Tag,
  className = '',
  text = '',
): HTMLElementTagNameMap[Tag] {
  const element = document.createElement(tag)
  if (className) element.className = className
  if (text) element.textContent = text
  return element
}

export function button(words: string, onclick: () => void) {
  const element = make('button', '', words)
  element.type = 'button'
  element.onclick = onclick
  return element
}

/** Leaves it alone if nothing changed, so that text somebody selected stays selected. */
export function setText(element: Element, text: string) {
  if (element.textContent !== text) element.textContent = text
}
