// The issues of a project in a tracker. Change it so that it fits your server, and record what the
// server answers in `recorded.json`.

import { connector, Problem } from '@forkline/flab-connector'

// What your server sends.
interface Issue {
  number: number
  title: string
  link: string
  done: boolean
}

export default connector<{ server: string; project: string }>(async function* ({
  settings,
  fetch,
}) {
  const project = encodeURIComponent(settings.project)
  const answer = await fetch(`${settings.server}/api/issues?project=${project}`)
  if (answer.status === 401) {
    throw new Problem('The server wants a sign-in.', 'Add a file with a token to the connection.')
  }
  if (!answer.ok) {
    throw new Problem(`The server answered ${answer.status}.`, 'Look at the connection.')
  }
  const issues: Issue[] = await answer.json()
  for (const issue of issues) {
    yield {
      ticket: {
        id: `${settings.project}#${issue.number}`,
        title: issue.title,
        url: issue.link,
        state: issue.done ? 'closed' : 'open',
      },
    }
  }
})
