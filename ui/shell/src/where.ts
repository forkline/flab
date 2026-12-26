/** The repositories that Flab knows, and how the person chooses one. */
import { visibly } from './visibly.ts'

/** As `GET /api/repositories` gives one. */
export interface Repository {
  /** `host[:port]/path`, as `docs/decisions/0103-a-repository-is-an-address.md` says. */
  repository: string
  /** The names of the products that have it. */
  products?: string[]
  /** The titles of the connections that have shown it. */
  connections?: string[]
}

export function partsOf(address: string) {
  const at = address.indexOf('/')
  const [host, path] = at < 0 ? ['', address] : [address.slice(0, at), address.slice(at + 1)]
  return { host: visibly(host), path: visibly(path) }
}

export const isSameAddress = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()

/** The address of the page of a repository. */
export const placeOf = (address: string) => `repository/${encodeURIComponent(address)}`
