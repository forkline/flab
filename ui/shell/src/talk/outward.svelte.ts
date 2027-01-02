/**
 * From a conversation to a pull request, as this page knows it: what is not committed, what was done,
 * and the one press that does the next steps in a row. Flab's core checks every step again. See
 * `docs/decisions/0055-where-a-conversation-works.md#out-of-your-computer`.
 */
import type { GitFile, GitLook, GitStep, PullRequestChecks } from '../api.ts'
import { exactly } from '../visibly.ts'
import type { NextLook, Talks } from './source.ts'

export type Kind = GitStep['kind']
/** In the order in which they are done. */
export const kinds: readonly Kind[] = ['commit', 'push', 'pull_request']

/** What the person changed about a commit and a pull request. What is missing, Flab proposes. */
interface Draft {
  message?: string | undefined
  title?: string | undefined
  body?: string | undefined
  isDraft?: boolean | undefined
  branch?: string | undefined
  /** The files whose box the person changed, and to what. */
  boxes?: Record<string, boolean> | undefined
}

/** What one step could do now, and why not. */
export interface Way {
  kind: Kind
  /** A press can do it, also right after the one before it. */
  can: boolean
  /** In the words of the core. */
  why: string | undefined
}

/** Why a row of steps ended before its end. */
export interface Stop {
  kind: Kind
  /** A sentence of Flab's. */
  words: string
  /** What Git, a hook, the remote or `gh` said: others wrote it. */
  said?: string | undefined
}

const farKey = 'how far a change goes'
const draftKey = (id: string) => `commit ${id}`
/** A bit more than what the core gives a step, so that nobody asks for ever. */
const longest = 12 * 60_000
const between = 2_000

const isKind = (value: unknown): value is Kind => kinds.includes(value as Kind)
const wait = (time: number) => new Promise((done) => setTimeout(done, time))
/** Only what leads to a page. It goes into a link, and others said it. */
export const webAddress = (url: string | undefined) =>
  url && /^https?:\/\/[^\s]+$/i.test(url) && URL.canParse(url) ? url : undefined

function read<T>(store: Storage, key: string): T | undefined {
  try {
    return (JSON.parse(store.getItem(key) ?? 'null') as T | null) ?? undefined
  } catch {
    return
  }
}
function write(store: Storage, key: string, value: unknown) {
  try {
    if (value === undefined) store.removeItem(key)
    else store.setItem(key, JSON.stringify(value))
  } catch {
    // Without room, it only isn't there after a reload.
  }
}

export class Outward {
  /** The latest answer. `isFull`: the remote and GitHub were asked too. */
  look = $state.raw<GitLook>()
  isFull = $state(false)
  /** Why there is no newer one. */
  problem = $state<string>()
  isLooking = $state(false)
  /** Nothing can be committed here at all, such as in a folder without Git. */
  isNone = $state(true)
  steps = $state.raw<GitStep[]>([])
  checks = $state.raw<PullRequestChecks>()
  isReading = $state(false)
  /** What the press of this page does right now. */
  doing = $state<Kind>()
  /** Grows with each commit, so that whoever counts what is in no branch counts again. */
  commits = $state(0)
  /** What it has done so far. */
  done = $state.raw<GitStep[]>([])
  stop = $state.raw<Stop>()
  /** The answer of a step that failed before, which the person has read. */
  #read = $state<string>()
  #draft = $state.raw<Draft>({})
  #far = $state<Kind>('pull_request')
  /** The agent's last answer, and of a private copy what goes along and what stays behind. */
  from = $state.raw<NextLook>()
  /** Whether the dialog is there, which needs what the remote says. */
  isOpen = false
  readonly id: string
  readonly #talks: Talks
  #turn = 0
  #following = false

  constructor(talks: Talks, id: string) {
    this.#talks = talks
    this.id = id
    this.#draft = read<Draft>(sessionStorage, draftKey(id)) ?? {}
    const far = read<unknown>(localStorage, farKey)
    if (isKind(far)) this.#far = far
  }

  // What the person wants

  get draft(): Draft {
    return this.#draft
  }
  change(change: Partial<Draft>) {
    this.#draft = { ...this.#draft, ...change }
    write(sessionStorage, draftKey(this.id), this.#draft)
  }
  get far() {
    return this.#far
  }
  set far(far: Kind) {
    this.#far = far
    write(localStorage, farKey, far)
  }

  takes({ path, private: isPrivate }: GitFile) {
    return this.#draft.boxes?.[path] ?? !isPrivate
  }
  take(files: readonly GitFile[], isTaken: boolean) {
    const boxes = { ...this.#draft.boxes }
    for (const { path } of files) boxes[path] = isTaken
    this.change({ boxes })
  }
  readonly files = $derived.by(() => this.look?.files.filter((file) => this.takes(file)) ?? [])
  readonly message = $derived.by(() => this.#draft.message ?? exactly(this.look?.title ?? ''))
  readonly title = $derived.by(() => {
    if (this.#draft.title !== undefined) return this.#draft.title
    const first = this.plan.includes('commit') ? this.message.trim().split('\n')[0] : undefined
    return [...(first || exactly(this.look?.title ?? ''))].slice(0, 200).join('')
  })
  readonly body = $derived.by(() => this.#draft.body ?? exactly(this.from?.answer ?? ''))

  // What can be done

  /** The open one, or the last one of the branch. */
  readonly pull = $derived.by(() => {
    const { look, isFull, checks } = this
    return (isFull ? look?.pull_request : undefined) ?? checks?.pull_request
  })

  readonly ways = $derived.by((): Way[] => {
    const { look, files } = this
    if (!look) return []
    const { remote, base, branch } = look
    const commits = !look.no_commit && files.length > 0
    const elsewhere = Boolean(remote && !look.remote_problem && branch !== base)
    const pushes =
      this.isFull &&
      elsewhere &&
      (base !== undefined || remote?.is_empty === true) &&
      !look.behind &&
      (commits || !look.no_push)
    const asks =
      this.isFull &&
      Boolean(remote?.github && base) &&
      branch !== base &&
      !look.pull_request_problem &&
      look.pull_request?.state !== 'open' &&
      (pushes || !look.no_pull_request)
    const isNear = !this.isFull && look.remote !== undefined
    const far = (why: string | undefined) => {
      if (!look.remote) return 'the repository has no remote to push to'
      return isNear
        ? this.isLooking
          ? `asking ${remote?.name}…`
          : `${remote?.name} wasn’t asked`
        : why
    }
    const behind =
      look.behind && !look.no_push
        ? `${branch} at ${remote?.name} has commits that are missing here, so it would refuse a push. Get them first`
        : undefined
    return [
      {
        kind: 'commit',
        can: commits,
        why: look.no_commit ?? (files.length === 0 ? 'no file is chosen' : undefined),
      },
      { kind: 'push', can: pushes, why: far(behind ?? look.no_push) },
      {
        kind: 'pull_request',
        can: asks,
        why: look.remote ? far(look.pull_request_problem ?? look.no_pull_request) : undefined,
      },
    ]
  })

  /** As far as the person wants it, and as far as it can go. */
  readonly reach = $derived.by((): Kind | undefined => {
    const able = this.ways.filter(({ can }) => can).map(({ kind }) => kind)
    const wanted = able.filter((kind) => kinds.indexOf(kind) <= kinds.indexOf(this.#far))
    return wanted.at(-1) ?? able[0]
  })
  /** What a press does, in this order. */
  readonly plan = $derived.by((): Kind[] => {
    const { reach } = this
    if (!reach) return []
    const last = kinds.indexOf(reach)
    return this.ways
      .filter(({ kind, can }) => can && kinds.indexOf(kind) <= last)
      .map(({ kind }) => kind)
  })

  /** What goes on, by this page or by another one. */
  readonly running = $derived.by(
    () => this.doing ?? this.steps.findLast(({ state }) => state === 'running')?.kind,
  )
  /** The last step, if it went wrong and nobody has read that yet. */
  readonly failed = $derived.by(() => {
    const last = this.steps.at(-1)
    const isOver = last?.state === 'failed' || last?.state === 'interrupted'
    return isOver && last.id !== this.#read && !this.stop ? last : undefined
  })
  readFailed() {
    this.#read = this.steps.at(-1)?.id
    this.stop = undefined
  }

  /** The address at which another host opens a pull request for what was pushed last. */
  readonly offered = $derived.by(() => {
    const last = this.steps.findLast(({ kind, state }) => kind === 'push' && state === 'done')
    return last?.branch === this.look?.branch ? webAddress(last?.url) : undefined
  })

  /** What comes next, as far as it is known without asking anybody. */
  readonly next = $derived.by((): Kind | 'view' | undefined => {
    const { look, steps, pull } = this
    if (!look) return
    if (look.files.some((file) => this.takes(file))) return 'commit'
    if (this.isFull && this.ways.some(({ kind, can }) => kind === 'push' && can)) return 'push'
    const at = (kind: Kind) =>
      steps.findLastIndex(
        (one) => one.kind === kind && one.state === 'done' && one.branch === look.branch,
      )
    const canGo = look.remote !== undefined && look.branch !== look.base
    if (!this.isFull && canGo && at('commit') > at('push')) return 'push'
    if (pull?.state === 'open') return 'view'
    if (this.isFull) {
      if (this.ways.some(({ kind, can }) => kind === 'pull_request' && can)) return 'pull_request'
    } else if (canGo && look.remote?.github && at('push') > at('pull_request'))
      return 'pull_request'
    return pull || at('pull_request') !== -1 ? 'view' : undefined
  })

  // Looking

  /** Looks again. Only the dialog has the remote asked, and never while a press goes on. */
  async lookAgain(branch = this.#draft.branch) {
    if (this.doing) return
    const mine = ++this.#turn
    const onlyHere = !this.isOpen
    this.isLooking = true
    if (this.isOpen) void this.#readFrom()
    const look = await this.#ask(branch, onlyHere)
    if (mine !== this.#turn) return
    this.isLooking = false
    if (typeof look === 'string') {
      this.problem = look
      if (onlyHere) this.isNone = true
      return
    }
    this.#took(look, !onlyHere)
  }

  async #ask(branch: string | undefined, onlyHere: boolean) {
    const answer = await this.#talks.outward.look(this.id, {
      ...(branch && { branch }),
      ...(onlyHere && { onlyHere }),
    })
    if (answer.result === 'done') return answer.value
    return answer.reason ?? 'Flab didn’t answer'
  }

  #took(look: GitLook, isFull: boolean) {
    this.look = look
    this.isFull = isFull
    this.steps = look.steps
    this.problem = undefined
    this.isNone = false
    void this.#follow()
  }

  /** What the dialog begins with: first what this computer knows, and then all of it. */
  async open() {
    this.isOpen = true
    if (this.doing) return
    this.done = []
    await this.lookAgain()
  }
  async #readFrom() {
    const from = await this.#talks.next(this.id).catch(() => undefined)
    if (from) this.from = from
  }
  close() {
    this.isOpen = false
    if (!this.doing) this.done = []
  }

  /** A step of another window, or one whose answer got lost, until it ends. */
  async #follow() {
    if (this.#following || this.doing || !this.running) return
    this.#following = true
    const end = Date.now() + longest
    while (this.running && !this.doing && Date.now() < end) {
      await wait(between)
      await this.#readSteps()
    }
    this.#following = false
    if (!this.running) void this.lookAgain()
  }
  async #readSteps() {
    const steps = await this.#talks.outward.steps(this.id).catch(() => undefined)
    if (steps) this.steps = steps
  }

  // The press

  /** Does what the plan says, each step for exactly what the person saw. */
  async go() {
    const { look, plan, files, message, title, body } = this
    const { isDraft = false } = this.#draft
    if (!look || this.running || plan.length === 0) return
    // An answer that is still on its way is about before.
    this.#turn++
    this.isLooking = false
    this.stop = undefined
    this.done = []
    let now = look
    try {
      for (const kind of plan) {
        this.doing = kind
        if (kind !== plan[0]) {
          const after = await this.#before(kind, now)
          if (!after) return
          now = after
        }
        const { branch, seen } = now
        const { commit, push, pullRequest } = this.#talks.outward
        const known = new Set(this.steps.map(({ id }) => id))
        const answer = await (kind === 'commit'
          ? commit(this.id, {
              branch,
              message,
              files: files.map(({ path }) => path),
              seen: seen.commit,
            })
          : kind === 'push'
            ? push(this.id, { branch, seen: seen.push })
            : pullRequest(this.id, {
                branch,
                title,
                body,
                draft: isDraft,
                seen: seen.pull_request,
              }))
        const step =
          answer.result === 'done'
            ? answer.value
            : answer.result === 'unknown'
              ? await this.#lost(kind, known)
              : undefined
        if (!step) {
          const words =
            answer.result === 'done'
              ? ''
              : (answer.reason ?? 'Flab didn’t answer, and nothing was begun')
          this.stop = { kind, words }
          return
        }
        this.steps = [...this.steps.filter(({ id }) => id !== step.id), step]
        if (step.state !== 'done') {
          this.stop = { kind, words: howItEnded(step), said: step.said }
          return
        }
        this.done = [...this.done, step]
        // What was written is in there now, and the next one begins anew.
        if (kind === 'commit') {
          this.commits += 1
          this.change({ message: undefined, boxes: undefined, branch: undefined })
        }
        if (kind === 'pull_request')
          this.change({ title: undefined, body: undefined, isDraft: undefined })
      }
    } finally {
      this.doing = undefined
      const last = this.done.at(-1)?.kind
      await this.lookAgain()
      const isThere = last === 'pull_request' || (last === 'push' && this.pull?.state === 'open')
      if (isThere) await this.readChecks(true)
    }
  }

  /**
   * For a commit that Git can't make, because it doesn't know the person or a hook is against it: what
   * is in a private copy isn't lost then. The branch is Flab's own, with all files of the copy.
   */
  async keepAsBranch(key: string) {
    const tree = this.from?.copy?.tree
    if (!tree || this.running) return
    this.doing = 'commit'
    const title = (this.message.trim().split('\n')[0] ?? '').slice(0, 200)
    const made = await this.#talks.make(this.id, {
      make: 'branch',
      title,
      text: '',
      wrote: 'flab',
      from: { type: 'copy', tree },
      key,
    })
    this.doing = undefined
    if (made.result === 'done') {
      this.readFailed()
      this.change({ message: undefined, boxes: undefined, branch: undefined })
    } else this.stop = { kind: 'commit', words: made.reason ?? 'Flab didn’t answer' }
    await this.lookAgain()
    return made.result === 'done' ? made.value.branch?.name : undefined
  }

  /**
   * The press was for what the person saw. So the next step only goes on if the remote, its branches
   * and what Git starts are the same, and a push sends nothing but what was there and the new commit.
   */
  async #before(kind: Kind, was: GitLook) {
    const last = this.done.at(-1)
    const now = await this.#ask(was.branch, false)
    if (typeof now === 'string') {
      this.stop = { kind, words: now }
      return
    }
    this.look = now
    this.isFull = true
    this.steps = now.steps
    const around = ({ remote, base, hooks, programs, program_hashes }: GitLook) =>
      // The first push makes the branch that an empty remote begins with.
      JSON.stringify([
        ...[remote?.name, remote?.address, remote?.github, base],
        ...[hooks, programs, program_hashes],
      ])
    const no = kind === 'push' ? now.no_push : now.no_pull_request
    if (around(was) !== around(now)) {
      this.stop = {
        kind,
        words: 'the remote or what Git starts changed meanwhile. Look at it again',
      }
    } else if (
      kind === 'push' &&
      (now.outgoing.commits[0]?.commit !== last?.commit ||
        now.outgoing.count !== was.outgoing.count + 1)
    ) {
      this.stop = {
        kind,
        words: 'a push would send more than this commit. Look at what goes along, and press again',
      }
    } else if (no) this.stop = { kind, words: no }
    else return now
  }

  /** The answer got lost, and Flab goes on with the step. Its list of steps says how it ended. */
  async #lost(kind: Kind, known: Set<string>) {
    const end = Date.now() + longest
    while (Date.now() < end) {
      await wait(between)
      const steps = await this.#talks.outward.steps(this.id).catch(() => undefined)
      if (!steps) continue
      this.steps = steps
      const mine = steps.findLast((step) => step.kind === kind && !known.has(step.id))
      if (!mine) return
      if (mine.state !== 'running') return mine
    }
    return
  }

  // The pull request

  /** A press reads what GitHub says now. Without one, Flab reads only for a while after one. */
  async readChecks(isPress: boolean) {
    if (this.isReading) return
    this.isReading = true
    const answer = await this.#talks.outward.checks(this.id, isPress)
    this.isReading = false
    if (answer.result === 'done') this.checks = answer.value
    else
      this.checks = {
        checks: [],
        comments: [],
        more_comments: 0,
        ...this.checks,
        again_after: undefined,
        problem: answer.reason ?? 'Flab didn’t answer',
      } as PullRequestChecks
  }

  send(items: string[], text: string, key: string) {
    return this.#talks.outward.send(this.id, { items, text, key })
  }
}

/** A sentence without its full stop, such as the core writes them. */
export function howItEnded({ kind, state }: GitStep) {
  const what = { commit: 'the commit', push: 'the push', pull_request: 'opening the pull request' }[
    kind
  ]
  return state === 'interrupted'
    ? `${what} was cut off, because Flab stopped. Look whether it was done before you try again`
    : kind === 'commit'
      ? 'Git didn’t make the commit'
      : kind === 'push'
        ? 'the push didn’t go through'
        : 'GitHub’s program `gh` didn’t open the pull request'
}

const all = new WeakMap<Talks, Map<string, Outward>>()

/** The same for every panel of the page that shows this conversation. */
export function outwardOf(talks: Talks, id: string) {
  const known = all.get(talks) ?? new Map<string, Outward>()
  all.set(talks, known)
  const here = known.get(id) ?? new Outward(talks, id)
  known.set(id, here)
  return here
}
