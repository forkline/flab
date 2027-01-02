import { NoReply, Refusal, sentence } from './api.ts'

/**
 * The key of this page. See `docs/decisions/0027`. It is in storage that belongs to this address and
 * port, so all tabs have the same one, and no tool can read it.
 */
const place = 'key'
let key = $state<string | null>(localStorage.getItem(place))
/**
 * A key that whoever has the port says it doesn't know. That can be another program, so the key stays
 * and is tried again.
 */
let doubted = $state<string>()
let problem = $state<string>()
/** Why the last link didn't work. */
let linkProblem: string | undefined

const port = import.meta.env.FLAB_PORT ?? location.port

export const session = {
  /** Missing if this page has to sign in. */
  get key() {
    return key === doubted ? null : key
  },
  /** Why this page isn't signed in, if there is more to say than that. */
  get problem() {
    return problem
  },
}

/** What `core.ts` needs. */
export const access = {
  key: () => session.key,
  ask: (key: string) => askFlab(key, port),
  refused(refused: string) {
    if (key !== refused || doubted === refused) return
    doubted = refused
    problem = linkProblem ?? 'This page isn’t signed in any more.'
  },
  /** Asks about a key that wasn't known the last time. */
  async tryAgain() {
    const again = key
    if (again === null || again !== doubted) return
    if ((await askFlab(again, port)).is === 'here' && doubted === again) access.isBack()
  },
  /** Flab is there, and knows the key of this address. */
  isBack() {
    if (doubted === undefined) return
    doubted = problem = undefined
  },
}

// Another tab signed in.
addEventListener('storage', (event) => {
  if (event.key === place || event.key === null) key = localStorage.getItem(place)
})

function keep(next: string) {
  key = next
  doubted = problem = linkProblem = undefined
  localStorage.setItem(place, next)
}

/**
 * Uses the link of `flab` or `flab open`, if this page was opened with one. The desktop app writes the
 * same address, `#sign-in=<code>`, to sign its window in. After the code there can be the address of a
 * conversation, `/work/conversation/<id>`, where the page goes then. Anybody can open that without a
 * code. Anything else after the code is dropped.
 */
export async function signIn() {
  const link = /^#sign-in=([^/]+)(?:\/(work\/conversation\/[\w-]{1,64})$)?/
  const [, code, place] = link.exec(location.hash) ?? []
  if (code === undefined) return
  // First of all, so that it isn't in the address any more whatever happens next.
  const hash = place === undefined ? '' : `#${place}`
  history.replaceState(null, '', location.pathname + location.search + hash)
  problem = undefined
  try {
    const flab = await askFlab(code, port)
    if (flab.is === 'gone') throw new NoReply()
    if (flab.is === 'unknown')
      throw new Refusal(401, 'This link has expired or isn’t complete. Get a new one with `flab`.')
    const response = await fetch('/api/sign-in', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ code }),
    }).catch(() => {
      throw new NoReply()
    })
    const answer = await response.json()
    if (!response.ok) throw new Refusal(response.status, sentence(answer.error))
    keep(answer.key)
  } catch (error) {
    linkProblem = String(error)
    // An older key may still work, and then there is nothing to say.
    if (session.key === null) problem = linkProblem
  }
}
