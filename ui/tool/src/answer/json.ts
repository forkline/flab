/**
 * Walks over JSON without building anything from it: where it first goes wrong, and which names and
 * texts it has, in the order in which they were written. `JSON.parse` says neither in every case.
 * It also reads the beginning of one that is still arriving.
 */
export function walk(
  source: string,
  found?: (what: 'name' | 'text', depth: number, text: () => string) => void,
): number | undefined {
  const space = /[ \t\n\r]*/y
  // biome-ignore lint/suspicious/noControlCharactersInRegex: JSON allows none in a text
  const string = /"(?:[^"\\\u0000-\u001f]|\\(?:["\\/bfnrt]|u[\da-fA-F]{4}))*"/y
  const other = /-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null/y
  let at = 0
  /** The closing brackets that are still to come. */
  const open: string[] = []
  let next: 'value' | 'name' | 'colon' | 'after' = 'value'
  /** Right after a bracket, it may close again. */
  let mayClose = false

  const skip = () => {
    space.lastIndex = at
    space.exec(source)
    at = space.lastIndex
  }
  const take = (pattern: RegExp) => {
    pattern.lastIndex = at
    const token = pattern.exec(source)?.[0]
    if (token !== undefined) at = pattern.lastIndex
    return token
  }

  for (;;) {
    skip()
    const character = source[at]
    if (next === 'after' && open.length === 0) return character === undefined ? undefined : at
    if (character !== undefined && character === open.at(-1) && (next === 'after' || mayClose)) {
      open.pop()
      at++
      next = 'after'
      mayClose = false
      continue
    }
    mayClose = false
    if (next === 'after') {
      if (character !== ',') return at
      at++
      next = open.at(-1) === '}' ? 'name' : 'value'
    } else if (next === 'colon') {
      if (character !== ':') return at
      at++
      next = 'value'
    } else if (next === 'value' && (character === '{' || character === '[')) {
      open.push(character === '{' ? '}' : ']')
      at++
      next = character === '{' ? 'name' : 'value'
      mayClose = true
    } else {
      const text = take(string)
      if (text !== undefined) {
        found?.(next === 'name' ? 'name' : 'text', open.length, () => JSON.parse(text))
        next = next === 'name' ? 'colon' : 'after'
      } else if (next === 'value' && take(other) !== undefined) next = 'after'
      else return at
    }
  }
}
