/** The parts of Forgejo's answers that `main.ts` uses. */
/** `-1` is the id of an account that was deleted, and `-2` of the bot that runs Actions. */
export interface User {
  id?: number
  login: string
}
export interface Named {
  id: number
  number: number
  html_url: string
  repository: { full_name: string }
}
export interface Issue extends Named {
  title: string
  body: string | null
  state: 'open' | 'closed'
  updated_at: string
  /** Also when a pull request was merged. */
  closed_at?: string | null
  user?: User | null
  created_at?: string
  /** How many there are. */
  comments?: number
  /** Of a pull request. */
  pull_request?: { merged: boolean; draft: boolean } | null
  assignees: { login: string }[] | null
  labels: { name: string }[] | null
  milestone: { title: string } | null
}
export interface Pull extends Named {
  state: 'open' | 'closed'
  user: { login: string }
  pull_request: { merged: boolean; draft: boolean }
}
/** A line of the history of an issue. */
export interface Link {
  id: number
  type: string
  ref_action: string
  /** Nothing for one that may not be seen. */
  ref_issue: Pull | null
  /** Of a comment, which has the type `comment`. */
  user?: User | null
  created_at?: string
}
/** A pull request as `/pulls` gives it. */
export interface Full {
  number: number
  head?: { ref?: string; sha?: string; repo?: { full_name?: string } | null } | null
  base?: { repo?: { full_name?: string } | null } | null
}
export interface Comment {
  id: number
  user?: User | null
  created_at?: string
}
export interface Review {
  id: number
  submitted_at?: string
  state: string
  dismissed: boolean
  user: { id: number; login: string } | null
  team: { id: number } | null
}
export interface Status {
  total_count: number
  state?: string
}
