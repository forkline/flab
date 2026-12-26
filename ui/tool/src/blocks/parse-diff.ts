export type RowType = 'file' | 'hunk' | 'same' | 'added' | 'removed' | 'note'

export interface Row {
  type: RowType
  text: string
  before?: number
  after?: number
}

export interface DiffFile {
  path: string
  /** Index of the file's first row. */
  row: number
  added: number
  removed: number
}

export interface Diff {
  rows: Row[]
  files: DiffFile[]
  /** Characters in the longest line, to size the horizontal scrollbar. */
  width: number
}

/** Beyond this a line is cut, because one minified line can be megabytes. */
const maxLine = 2_000

function sizeOf(bytes: number) {
  if (bytes < 1_000) return `${bytes} bytes`
  return bytes < 1_000_000 ? `${Math.round(bytes / 1_000)} kB` : `${(bytes / 1e6).toFixed(1)} MB`
}

/** Parses the output of `git diff`. With `whole`, no line is cut. */
export function parseDiff(patch: string, whole = false): Diff {
  const rows: Row[] = []
  const files: DiffFile[] = []
  let file: DiffFile | undefined
  let before = 0
  let after = 0
  // Lines left in the current hunk. Inside a hunk, "--- x" is a removed line and not a header.
  let beforeLeft = 0
  let afterLeft = 0
  let width = 0
  let isBinary = false

  const push = (type: RowType, line: string, numbers?: { before?: number; after?: number }) => {
    const text =
      !whole && line.length > maxLine
        ? `${line.slice(0, maxLine)}… (${line.length - maxLine} more characters)`
        : line
    // Letters outside ASCII can be twice as wide.
    if (text.length * 2 > width) {
      width = Math.max(width, /[^\0-\x7f]/.test(text) ? text.length * 2 : text.length)
    }
    rows.push({ type, text, ...numbers })
  }

  for (const line of patch.split('\n')) {
    if (line.startsWith('\\')) {
      push('note', line.slice(2))
    } else if (file && (beforeLeft > 0 || afterLeft > 0)) {
      const text = line.slice(1)
      if (line[0] === '+') {
        push('added', text, { after: after++ })
        file.added++
        afterLeft--
      } else if (line[0] === '-') {
        push('removed', text, { before: before++ })
        file.removed++
        beforeLeft--
      } else {
        push('same', text, { before: before++, after: after++ })
        beforeLeft--
        afterLeft--
      }
    } else if (line.startsWith('diff --git ')) {
      file = {
        path: line.slice(line.lastIndexOf(' b/') + 3),
        row: rows.length,
        added: 0,
        removed: 0,
      }
      files.push(file)
      push('file', file.path)
    } else if (line.startsWith('@@')) {
      const match = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@/.exec(line)
      before = Number(match?.[1])
      after = Number(match?.[3])
      beforeLeft = Number(match?.[2] ?? 1)
      afterLeft = Number(match?.[4] ?? 1)
      push('hunk', line)
    } else if (line === 'GIT binary patch') {
      isBinary = true
    } else if (isBinary) {
      // Only the first line says something to a person: how large the file is now.
      const size = /^literal (\d+)$/.exec(line)?.[1]
      push('note', size ? `Binary file, ${sizeOf(Number(size))}` : 'Binary file')
      isBinary = false
    } else if (/^(new|deleted) file|^rename from|^Binary files/.test(line)) {
      push('note', line)
    }
  }
  return { rows, files, width }
}
