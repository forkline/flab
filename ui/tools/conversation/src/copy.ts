/**
 * Copies with the press that asked for it. A tool has no clipboard of its own to write to, and the
 * browser lets a press copy all the same.
 */
import { make } from './make.ts'

export function copy(text: string, html?: string) {
  let isDone = false
  const fill = (event: ClipboardEvent) => {
    event.preventDefault()
    event.stopImmediatePropagation()
    event.clipboardData?.setData('text/plain', text)
    if (html) event.clipboardData?.setData('text/html', html)
    isDone = event.clipboardData !== null
  }
  // Some browsers copy only if something is selected.
  const before = document.activeElement
  const field = make('textarea')
  field.value = ' '
  field.setAttribute('aria-hidden', 'true')
  field.style.cssText = 'position: fixed; top: 0; left: 0; opacity: 0'
  document.body.append(field)
  field.select()
  addEventListener('copy', fill, true)
  const isCopied = document.execCommand('copy')
  removeEventListener('copy', fill, true)
  field.remove()
  if (before instanceof HTMLElement) before.focus({ preventScroll: true })
  return isCopied && isDone
}

const svg = 'http://www.w3.org/2000/svg'
const pictures = {
  copy: 'M9 9h11v11H9zM5 15H4V4h11v1',
  done: 'M5 12.5l4.500 4.500L19 7',
  breaks: 'M4 6h16M4 12h13a3.500 3.500 0 010 7h-4M15.500 16.500L13 19l2.500 2.500M4 18h5',
}

export function small(name: keyof typeof pictures, words: string) {
  const element = make('button', 'mini')
  element.type = 'button'
  const picture = document.createElementNS(svg, 'svg')
  picture.setAttribute('viewBox', '0 0 24 24')
  picture.setAttribute('aria-hidden', 'true')
  const line = document.createElementNS(svg, 'path')
  picture.append(line)
  element.append(picture)
  const say = (name: keyof typeof pictures, words: string) => {
    line.setAttribute('d', pictures[name])
    element.setAttribute('aria-label', words)
    element.title = words
  }
  say(name, words)
  return { element, say }
}

/** A button that says for a moment that it copied. */
export function copyButton(what: string, give: () => { text: string; html?: string }) {
  const { element, say } = small('copy', what)
  let timer: ReturnType<typeof setTimeout> | undefined
  element.onclick = () => {
    const { text, html } = give()
    const isDone = copy(text, html)
    say(isDone ? 'done' : 'copy', isDone ? 'Copied' : 'It couldn’t be copied')
    clearTimeout(timer)
    timer = setTimeout(() => say('copy', what), 2_000)
  }
  return element
}
