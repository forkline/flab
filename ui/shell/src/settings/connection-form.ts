/** What the form of a connection keeps, and the name that it gives. */

interface Draft {
  settings: Record<string, string>
  wanted: string
  title: string | undefined
  name: string | undefined
  reset: string[]
}

/** What somebody wrote and didn't save, for as long as the page is open. */
export const drafts = new Map<string, Draft>()

/** The name of a file from a title, which no other connection has. */
export function freeName(title: string, connector: string, taken: string[]) {
  const letters = title.normalize('NFKD').replace(/\p{M}/gu, '')
  const plain = letters.toLowerCase().replace(/[^a-z0-9]+/g, '-')
  const base =
    plain
      .replace(/^[^a-z]+|-+$/g, '')
      .slice(0, 40)
      .replace(/-+$/, '') || connector
  for (let number = 1; ; number++) {
    const one = number === 1 ? base : `${base}-${number}`
    if (!taken.includes(one)) return one
  }
}
