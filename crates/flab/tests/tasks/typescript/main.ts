// The issues of a project, page by page.

import { connector, count, note, Problem } from '@forkline/flab-connector'

interface Issue {
  key: string
  title: string
  link: string
  done: boolean
  who: string | null
}

export default connector<{ server: string; project: string }>(async function* ({ settings, fetch }) {
  const { server, project } = settings
  // It goes into an address, so it has to be exactly what it looks like.
  if (!/^[A-Za-z0-9_-]+$/.test(project)) {
    throw new Problem('The project can’t be used.', 'Write it like “shop” in the connection.')
  }
  for (let page = 1; page <= 10; page++) {
    const answer = await fetch(`${server}/api/issues?project=${project}&page=${page}`)
    if (answer.status === 401) {
      throw new Problem('The server wants a sign-in.', 'Add a file with a token to the connection.')
    }
    if (answer.status !== 200) {
      throw new Problem('The server didn’t give the tickets.', `It answered ${answer.status}.`)
    }
    const found: { issues: Issue[]; total: number; more: boolean } = await answer.json()
    for (const issue of found.issues) {
      yield {
        ticket: {
          id: issue.key,
          title: issue.title,
          url: issue.link,
          state: issue.done ? 'closed' : 'open',
          people: issue.who === null ? [] : [issue.who],
        },
      }
    }
    if (page === 1) yield count(found.total)
    if (!found.more) return
  }
  yield note('There are more than 10 pages, and only these are shown.')
})
