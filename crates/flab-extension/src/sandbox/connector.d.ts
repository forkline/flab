// The types of `@forkline/flab-connector`, and of what a connector gets. The code is in `connector.js`.

/**
 * A field that nobody could find out. Flab shows it as not known. See `unknown`. It's a symbol, so
 * that the types don't let it pass for `[]`, `null` or anything else.
 */
export type Unknown = symbol
/** Something, or what nobody could find out. */
export type Known<T> = T | Unknown

/**
 * What nobody could find out. It's not the same as none: `[]` and `null` say that there is nothing,
 * and a field with this is left out of the line, so Flab shows it as not known.
 */
export declare const unknown: unique symbol
/** Whether it is something, and not `unknown`. Ask this, so that the types know it too. */
export declare const isKnown: <T>(it: T) => it is Exclude<T, symbol>

/** What would solve a ticket, such as a pull request. */
export interface Change {
  id: string
  url: string
  state: 'open' | 'merged' | 'closed'
  draft?: Known<boolean>
  review?: Known<'waiting' | 'approved' | 'changes_wanted'>
  checks?: Known<'none' | 'running' | 'passed' | 'failed'>
  /** Whether the one who is signed in made it. */
  mine?: Known<boolean>
  /** Whether the one who is signed in is asked for a review. */
  asks_me?: Known<boolean>
}

/**
 * A ticket. `id`, `title`, `url` and `state` have to be there. Anything else that is missing, or
 * `unknown`, is shown as not known. `[]` and `null` mean that there is none.
 */
export interface Ticket {
  id: string
  title: string
  url: string
  state: 'open' | 'closed'
  reason?: Known<'done' | 'not_planned'>
  container?: Known<string>
  /** Who has it. `[]` is nobody. */
  people?: Known<string[]>
  labels?: Known<string[]>
  milestone?: Known<string | null>
  /** With the zone, such as `2026-12-24T09:30:00Z`. */
  changed?: Known<string>
  /** As Markdown. */
  text?: Known<string>
  changes?: Known<Change[]>
  /** Of a pull request: the ids of the tickets that it closes. `[]` is none. */
  closes?: Known<string[]>
  /** Of a pull request: the branch with its changes, and the repository of that branch. */
  branch?: Known<string>
  branch_repository?: Known<string>
  /** Of a pull request: its newest commit, and whether the branch is in another repository. */
  commit?: Known<string>
  fork?: Known<boolean>
  /** The address of the session of Claude that it names, such as with `sessionIn`. */
  session?: Known<string>
  /** What only this tracker has, under the name of the connector. */
  more?: Known<Record<string, object>>
  /*
   * The facts. Say only what you saw: a fact that you guess is worse than one that isn't known.
   * A bot is what the tracker calls one.
   */
  type?: Known<'issue' | 'change'>
  author?: Known<string>
  /** With the zone, as the other times. */
  opened?: Known<string>
  /** Who opened it. */
  from?: Known<'you' | 'team' | 'outside' | 'bot'>
  /** Who wrote the last comment or review that wasn't a bot's, and when. */
  last_from?: Known<'you' | 'team' | 'outside'>
  last_by?: Known<string>
  last_at?: Known<string>
  /** Whether a person of the team has ever written. `no` only if you saw all that was written. */
  answered?: Known<'yes' | 'no'>
  /** The first word after the last one of you or the team, the opening included. */
  unanswered_since?: Known<string>
}

/** What another side says about the work of an agent. It's a report, and never a passed check. */
export interface Report {
  what: 'pull_request' | 'result' | 'error'
  url?: Known<string>
  state?: Known<string>
  text?: Known<string>
}

/**
 * An agent that works elsewhere, for a connector that gives `flab/agent`. `id` and `state` have to
 * be there. Long texts are cut.
 */
export interface Agent {
  id: string
  /** The `id` of the one that started it, of the same connection. */
  parent?: Known<string>
  title?: Known<string>
  state:
    | 'queued'
    | 'starting'
    | 'working'
    | 'waiting'
    | 'asking'
    | 'done'
    | 'failed'
    | 'stopped'
    | 'unknown'
  /** The other side's own word for it. */
  word?: Known<string>
  role?: Known<string>
  url?: Known<string>
  /** Where the work is, such as a repository. */
  container?: Known<string>
  /**
   * The address of the repository, such as `https://github.com/acme/shop` or `github.com/acme/shop`,
   * only if the service says it. Never one made from `container`. Without a host it is left out.
   */
  repository?: Known<string>
  /** Times with their zone. */
  started?: Known<string>
  ended?: Known<string>
  /** Since when it is in its state. */
  since?: Known<string>
  /** What it does, and what it asks, in one line each. */
  doing?: Known<string>
  asks?: Known<string>
  /** Why it failed or stopped. */
  why?: Known<string>
  waits_for?: Known<number>
  /** Time of a runner that it used. */
  seconds?: Known<number>
  place?: Known<string>
  /** What is only read when a person selects it, in a few words. */
  unread?: Known<string>
  /** It was read because `find` named it, and Flab keeps it apart from what you find by yourself. */
  asked?: boolean
  /** The session of the agent here that started it, if the service says it. */
  session?: Known<string>
  /** What the service calls its newest work. */
  task?: Known<string>
  reports?: Known<Report[]>
}

/** One of those that a person sees before cancelling. */
export interface Open {
  id: string
  title?: Known<string>
  role?: Known<string>
  state?: Known<Agent['state']>
  word?: Known<string>
}

/** What a person does with one press of a button of Flab's, and what they saw and wrote. */
export interface Press {
  what: 'answer' | 'reply' | 'wake' | 'cancel'
  /** The `id` of the agent. */
  id: string
  text?: string
  /** The question that they answer. */
  question?: string
  /** Those that were open when they cancelled. */
  open?: string[]
}

/** What came of it. Flab only believes `done` if the server said yes. */
export interface Changed {
  result: 'done' | 'refused'
  /** For the person: why not, or what they should know besides. */
  reason?: Known<string>
  /** Whether the agent got the text now, or gets it with its next turn. */
  when?: Known<'now' | 'next'>
  /** What the service calls the work that this started. */
  task?: Known<string>
  /** Those that were ended with it. */
  stopped?: Known<string[]>
  /** What is true now, if it isn't what the person saw. */
  now?: Known<{
    state?: Known<Agent['state']>
    word?: Known<string>
    /** `null` says that nothing is asked any more. */
    question?: Known<{ id: string; text: string; options?: Known<string[]> } | null>
    open?: Known<Open[]>
    /** What is cancelled with it, and isn't an agent of its own. */
    also?: Known<Open[]>
  }>
}

/** A question that an agent asks, with the answers that it suggests. */
export interface Asked {
  id: string
  text: string
  options?: Known<string[]>
  /** The one that it is about, such as a worker. */
  about?: Known<{ title?: Known<string>; text?: Known<string> }>
}

/** What a person has to see of one conversation before they press anything. */
export interface Talk {
  /** `foreman` can be written to. Anything else is only read. */
  what: 'foreman' | 'worker' | 'task'
  state: Agent['state']
  word?: Known<string>
  title?: Known<string>
  /** Where the work is, such as a repository. */
  container?: Known<string>
  url?: Known<string>
  /** Since when it is in its state. */
  since?: Known<string>
  /** Why it stopped or failed, and why it waits although nothing is wrong. */
  why?: Known<string>
  hold?: Known<string>
  /** Time of a runner that it used. */
  seconds?: Known<number>
  /** `null` or missing: nothing is asked. */
  question?: Known<Asked | null>
  /** The agents that a cancel would end, and `also` what ends with it besides. */
  open?: Known<Open[]>
  also?: Known<Open[]>
  /** What can be done now. */
  can?: Known<('answer' | 'reply' | 'wake' | 'cancel')[]>
  /** Why the others can't, in words for the person. */
  cannot?: Known<Partial<Record<'answer' | 'reply' | 'wake' | 'cancel', string>>>
  /** Why the token that looked can't change anything. */
  token?: Known<string>
  /** The `id` of the one that this works for, if it can be written to. */
  parent?: Known<string>
}

/**
 * One thing that was said or done, of the one that `about` names. `key` stands for it and stays the
 * same from one look to the next.
 */
export interface Entry {
  key: string
  /** With its zone. */
  at: string
  /**
   * `message`: what a person wrote. `answer`: what the agent answered. `question`: what it asked.
   * `worker`: an agent that it started. `report`: what the service says about work, never a passed
   * check. `note`: anything else.
   */
  type: 'message' | 'answer' | 'question' | 'worker' | 'report' | 'note'
  text?: Known<string>
  /** Of a `message`: what the service calls the work that it started, if it took it. */
  task?: Known<string>
  /** Of a `question`: whether somebody can still answer it. */
  state?: Known<string>
  /** Of a `worker`: its `id`, its state and its title. */
  id?: Known<string>
  title?: Known<string>
  agent?: Known<Agent['state']>
  /** Of a `report`. */
  what?: Known<Report['what']>
  url?: Known<string>
  cut?: Known<boolean>
}

/** One thing that an automation left, such as a pull request. */
export interface Left {
  url?: Known<string>
  what?: Known<'pull_request' | 'comment' | 'review' | 'commit'>
}

/** One time that an automation started, or should have. */
export interface Start {
  /** With its zone. */
  at: string
  /** Left out if it goes on, or if the service doesn't say what came of it. Never a guess. */
  outcome?: Known<'left' | 'nothing' | 'failed' | 'skipped'>
  /** The other side's own word for it. */
  word?: Known<string>
  /** Why it failed or didn't start, or why it posted nothing. */
  why?: Known<string>
  /** The address of the repository that it was about, with its host. */
  repository?: Known<string>
  url?: Known<string>
  left?: Known<Left[]>
}

/**
 * What starts by itself elsewhere, for a connector that gives `flab/automation`. `id` and `title`
 * have to be there. Flab shows it, and never starts, pauses or changes it.
 */
export interface Automation {
  id: string
  title: string
  /** Its page, where it can be changed. */
  url?: Known<string>
  /** The other side's own word for how it is. */
  word?: Known<string>
  /** What starts it, in a few words. */
  when?: Known<string>
  on?: Known<boolean>
  /** When it starts next, only if the service says it. */
  next?: Known<string>
  /** The addresses of its repositories, with their host. */
  repositories?: Known<string[]>
  /** What the service says it covers, if that isn't a list of addresses. */
  covers?: Known<string>
  /** Something that a person should know, such as why it is paused. */
  note?: Known<string>
  /** For how many days back the starts are. */
  days?: Known<number>
  /** How many starts there are besides those that you give. */
  more?: Known<number>
  /** The newest first. Flab keeps 10. */
  starts?: Known<Start[]>
}

/** What a connector gives, one at a time. */
export type Line =
  | { talk: Talk }
  | { entry: Entry }
  | { ticket: Ticket }
  | { agent: Agent }
  | { automation: Automation }
  | { changed: Changed }
  | { count: number }
  | { note: string }

export interface Answer {
  status: number
  ok: boolean
  url: string
  headers: Headers
  text(): Promise<string>
  json(): Promise<any>
  arrayBuffer(): Promise<ArrayBuffer>
  bytes(): Promise<Uint8Array>
}

/** How a program ended, and what it wrote. `code` is `null` if a signal ended it. */
export interface Ran {
  code: number | null
  output: string
  errors: string
}

export interface Given<Settings> {
  /** What is asked for, such as `flab/agent`, if the connector gives more than one kind. */
  give?: string
  /** What the person wrote into the connection, without the secret ones. */
  settings: Settings
  /** Whether Flab adds a token to the requests. */
  signedIn: boolean
  /** Only to the servers that `talks-to` names. Flab makes the request. */
  fetch(url: string | URL, init?: RequestInit): Promise<Answer>
  /** Starts a program that `runs` names, without a shell, and waits for its end. */
  run(program: string, args?: string[]): Promise<Ran>
  /** What `keep` was given the last time that all went well, if Flab still has it. */
  kept?: string
  /**
   * The person looks at the one with this id. Then give one `talk` and its `entry` lines, and no
   * agents.
   */
  about?: string
  /**
   * Ids of work that Flab knows was started there and that wasn't among what you gave. Read each,
   * and give what you find as an agent with `asked: true`. One that you give nothing for counts as
   * not there, and isn't named again.
   */
  find?: string[]
  /**
   * Flab holds this text in memory, at most 512 kB, and hands it back as `kept` when it asks again
   * soon. So what doesn't change needn't be read from the server twice. Only for `flab/agent` and
   * `flab/automation`.
   */
  keep(text: string): Promise<void>
  /**
   * What a person pressed a button for. Then give one `changed` and nothing else. Only for a
   * connector with `writes` in its file.
   */
  change?: Press
  /**
   * Has Flab send the request that `writes` has for this change, with what the person saw and wrote.
   * Only while there is a `change`, and once. No redirect is followed.
   */
  send(): Promise<Answer>
}

/** Says what an extension gives. */
/**
 * The address of the first session of Claude that one of these texts names, such as the text of a
 * pull request and the message of its newest commit. Not one that it quotes or shows as code.
 */
export declare function sessionIn(...texts: (string | null | undefined)[]): string | undefined

export declare const connector: <Settings = Record<string, string>>(
  give: (given: Given<Settings>) => AsyncIterable<Line> | Iterable<Line>,
) => (given: Given<Settings>) => AsyncIterable<Line> | Iterable<Line>

/** Why there is nothing, and what the person can do. Throw it. */
export declare class Problem extends Error {
  constructor(problem: string, todo?: string)
  problem: string
  todo: string
}

/** A line that says what isn't there and why. */
export declare const note: (text: string) => Line
/** A line that says how many there are, if that is more than are given. */
export declare const count: (many: number) => Line

/**
 * Does `one` for each item, `atOnce` at a time, four if nothing else is said. What couldn't be
 * asked, or gave no JSON, is `unknown`. Every other error is thrown.
 */
export declare function each<T, R>(
  items: Iterable<T>,
  one: (item: T) => Promise<Known<R>>,
  options?: { atOnce?: number },
): Promise<Known<R>[]>
