/**
 * The difference between two short texts, such as two versions of the notes of a goal, in the form of
 * `git diff`, so that `diff` can show it. Lines that are the same are kept around each change.
 */

/** Beyond this many pairs of lines, everything that differs is shown as removed and added. */
const most = 4_000_000
const usual = 3

type Line = [sign: ' ' | '+' | '-', text: string]

const linesOf = (text: string) => (text === '' ? [] : text.replace(/\n$/, '').split('\n'))

/** The longest run of lines that both have, in order, decides which ones stayed. */
function compare(before: string[], after: string[]): Line[] {
  let start = 0
  while (start < before.length && start < after.length && before[start] === after[start]) start++
  let end = 0
  while (
    end < before.length - start &&
    end < after.length - start &&
    before[before.length - 1 - end] === after[after.length - 1 - end]
  )
    end++
  const same = (lines: string[]): Line[] => lines.map((line) => [' ', line])
  const a = before.slice(start, before.length - end)
  const b = after.slice(start, after.length - end)
  const middle: Line[] = []
  let i = 0
  let j = 0
  if (a.length * b.length <= most) {
    const width = b.length + 1
    const longest = new Uint32Array((a.length + 1) * width)
    const at = (i: number, j: number) => longest[i * width + j] as number
    for (let i = a.length - 1; i >= 0; i--) {
      for (let j = b.length - 1; j >= 0; j--) {
        longest[i * width + j] =
          a[i] === b[j] ? at(i + 1, j + 1) + 1 : Math.max(at(i + 1, j), at(i, j + 1))
      }
    }
    while (i < a.length && j < b.length) {
      if (a[i] === b[j]) {
        middle.push([' ', a[i++] as string])
        j++
      } else if (at(i + 1, j) >= at(i, j + 1)) middle.push(['-', a[i++] as string])
      else middle.push(['+', b[j++] as string])
    }
  } else if (a.length === b.length) {
    // Such as one word that changes everywhere in a long file.
    for (; i < a.length; i++, j++) {
      if (a[i] === b[j]) middle.push([' ', a[i] as string])
      else middle.push(['-', a[i] as string], ['+', b[j] as string])
    }
  }
  for (; i < a.length; i++) middle.push(['-', a[i] as string])
  for (; j < b.length; j++) middle.push(['+', b[j] as string])
  return [...same(before.slice(0, start)), ...middle, ...same(before.slice(before.length - end))]
}

/** Empty if the lines are the same. `name` stands where `git diff` has the path. */
export function patchOf(before: string, after: string, name = 'text') {
  const hunks = hunksOf(linesOf(before), linesOf(after))
  return hunks.length === 0 ? '' : [`diff --git a/${name} b/${name}`, ...hunks].join('\n')
}

/**
 * Each place that differs, as `git diff` shows it below the name of a file. `write` is for a line, and
 * `around` is how many lines that stay the same stand beside each change.
 */
export function hunksOf(
  before: string[],
  after: string[],
  write = (line: string) => line,
  around = usual,
) {
  const lines = compare(before, after)
  const hunks: string[] = []
  let at = 0
  // How many lines of each side are before `at`.
  let old = 0
  let now = 0
  while (at < lines.length) {
    const next = lines.findIndex(([sign], index) => index >= at && sign !== ' ')
    if (next < 0) break
    const from = Math.max(at, next - around)
    for (; at < from; at++) {
      old++
      now++
    }
    let last = next
    for (let index = next; index < lines.length && index <= last + 2 * around + 1; index++)
      if (lines[index]?.[0] !== ' ') last = index
    const hunk = lines.slice(from, Math.min(lines.length, last + around + 1))
    const olds = hunk.filter(([sign]) => sign !== '+').length
    const news = hunk.filter(([sign]) => sign !== '-').length
    hunks.push(
      `@@ -${olds ? old + 1 : old},${olds} +${news ? now + 1 : now},${news} @@`,
      ...hunk.map(([sign, text]) => sign + write(text)),
    )
    at = from + hunk.length
    old += olds
    now += news
  }
  return hunks
}
