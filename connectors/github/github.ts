/** The parts of GitHub's answers that the three `.graphql` files ask for. */

/** GitHub gives `null` for what you may not see. */
export interface List<T> {
  nodes?: (T | null)[]
}
export interface Pull {
  number: number
  url: string
  state: string
  isDraft: boolean
  reviewDecision: string | null
  viewerDidAuthor: boolean
  repository: { nameWithOwner: string }
  reviewRequests: List<{ requestedReviewer: { login?: string } | null }>
  commits: List<{ commit: { statusCheckRollup: { state: string } | null } }>
}
/** An issue or a comment, as something that somebody wrote. */
export interface Written {
  /** Nothing for an account that was deleted. */
  author?: { login: string; __typename: string } | null
  authorAssociation?: string
  createdAt?: string
}
export interface Issue extends Written {
  number: number
  title: string
  /** Nothing for a pull request. */
  url?: string
  state: string
  stateReason?: string
  updatedAt: string
  body: string | null
  repository: { nameWithOwner: string }
  labels: List<{ name: string }>
  assignees: List<{ login: string }>
  milestone: { title: string } | null
  comments?: (List<Written> & { totalCount: number }) | null
  closedByPullRequestsReferences?: List<Pull> | null
  projectItems?: List<{
    fieldValueByName: { name?: string; field?: { options?: { name: string }[] } } | null
  }>
}
/** A pull request of `pulls.graphql`, as a ticket of its own. */
export interface PullTicket extends Omit<Pull, 'state' | 'commits'>, Written {
  closedAt?: string | null
  /** `state` under another name, because GraphQL can't have two of different types. */
  pullState: string
  title: string
  updatedAt: string
  body: string | null
  commits: List<{
    commit: { oid: string; message: string; statusCheckRollup: { state: string } | null }
  }>
  headRefName: string
  /** Whether the branch is in another repository. */
  isCrossRepository: boolean
  headRepository: { nameWithOwner: string } | null
  labels: List<{ name: string }>
  assignees: List<{ login: string }>
  milestone: { title: string } | null
  comments?: (List<Written> & { totalCount: number }) | null
  reviews?:
    | (List<Written & { state: string; submittedAt?: string }> & { totalCount: number })
    | null
  closingIssuesReferences?: List<{ number: number; repository: { nameWithOwner: string } }> | null
}
export interface Search<Node = Issue> {
  issueCount: number
  pageInfo: { hasNextPage: boolean; endCursor: string }
  nodes: (Node | null)[]
}
export interface Answer {
  data?: { viewer?: { login: string }; search?: Search | null }
  errors?: { type?: string; message?: string }[]
}
