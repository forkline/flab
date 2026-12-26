/**
 * A text field knows only one kind of line break, so what is typed into it gets back the kind that
 * the file has. Where the file has one kind, nothing that you didn't change is different then. Where
 * it has two, only the lines before your first change and after your last one surely keep theirs.
 */

const lineBreak = /\r\n|\r|\n/

/** As a text field shows it. */
export const plain = (text: string) => text.replace(/\r\n?/g, '\n')

export const isMixed = (text: string) => new Set(text.match(/\r\n|\r|\n/g)).size > 1

/** `typed`, with the line breaks of `file`. */
export function withBreaks(typed: string, file: string): string {
  if (typed === plain(file)) return file
  const breaks = file.match(/\r\n|\r|\n/g) ?? []
  if (breaks.every((one) => one === '\n')) return typed
  const old = file.split(lineBreak)
  const now = typed.split('\n')
  // The lines at the start and at the end that are as they were keep their breaks.
  let start = 0
  while (start < old.length && start < now.length && old[start] === now[start]) start++
  let end = 0
  while (
    end < old.length - start &&
    end < now.length - start &&
    old.at(-1 - end) === now.at(-1 - end)
  ) {
    end++
  }
  const count = (kind: string) => breaks.filter((one) => one === kind).length
  const usual = [...new Set(breaks)].toSorted((a, b) => count(b) - count(a))[0] as string
  const sameLines = old.length === now.length
  return now
    .map((line, at) => {
      if (at === now.length - 1) return line
      const before =
        at < start || sameLines
          ? breaks[at]
          : at >= now.length - end
            ? breaks[at + old.length - now.length]
            : undefined
      return line + (before ?? usual)
    })
    .join('')
}
