/**
 * The names of files in an answer that lead to what this conversation changed in them. Only those
 * that it changed: no tool opens an editor, see `docs/decisions/0109-open-in-your-editor.md`.
 */
import { plain } from '@forkline/flab-tool'
import { make } from './make.ts'

/** A path, and behind it the line that many agents write. */
const shape = /^(?:\.\/)?([^\s:]+?)(?::\d+(?:[-:]\d+)?)?$/

export function fileLinks(place: HTMLElement, open: (path: string) => void) {
  let paths: string[] = []

  /** The one file that this can only mean. */
  function fileOf(words: string) {
    const name = shape.exec(words.trim())?.[1]
    if (!name || name.length > 300) return
    const found = paths.filter(
      (path) => path === name || path.endsWith(`/${name}`) || name.endsWith(`/${path}`),
    )
    return found.length === 1 ? found[0] : undefined
  }

  function mark(words: Element) {
    for (const code of words.querySelectorAll<HTMLElement>('.flab-words code')) {
      if (code.closest('pre, a') && !code.closest('a.file')) continue
      const path = fileOf(code.textContent ?? '')
      const old = code.closest<HTMLAnchorElement>('a.file')
      if (old?.dataset.path === path) continue
      if (old) old.replaceWith(code)
      if (path === undefined) continue
      const link = make('a', 'file')
      link.dataset.path = path
      link.tabIndex = 0
      link.setAttribute('role', 'link')
      link.title = `Show the change of ${plain(path)}`
      link.onclick = () => open(path)
      link.onkeydown = (event) => {
        if (event.key !== 'Enter') return
        event.preventDefault()
        open(path)
      }
      code.replaceWith(link)
      link.append(code)
    }
  }

  return {
    mark,
    /** The files that it changed until now. */
    know(next: string[]) {
      if (JSON.stringify(next) === JSON.stringify(paths)) return
      paths = next
      mark(place)
    },
  }
}
