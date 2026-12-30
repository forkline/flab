import type { AddedActionResult, CommandResult, Ref } from '@forkline/flab-tool'
import type { ActionValues } from '@forkline/flab-tool/protocol'
import type { ActionAsks, CommandQuestion, Commands, FlabApi, RunMore } from './api.ts'
import { extensionOf, isAdded } from './tools.ts'
import { quoted } from './visibly.ts'

/**
 * A browser has only about six connections to one address. Each command keeps one until it ends, and
 * the rest of the page needs some too.
 */
const atOnce = 3
/** Those that show what they print as it comes don't end by themselves, so one place stays free. */
const followedAtOnce = 2
/** Of one tool, with those that wait. More only pile up, such as in a loop that doesn't wait. */
const mostOfATool = 10

/** One that ends sooner needs no button to stop it. */
const longEnoughToStop = 1500

/**
 * A command of somebody else's tool runs by the one yes for its whole extension, so none of them is
 * allowed here. If Flab asks all the same, there is no such yes.
 */
const waitsFor = (tool: string) => ({
  result: 'refused' as const,
  reason: `${extensionOf(tool)} waits for your yes. Tools has the question.`,
})

/** Gets what a command printed, and says when it's ready for more. */
type OnText = NonNullable<RunMore['onText']>

/** A question that waits for the person. */
export interface Asked {
  question: CommandQuestion
  /** What the tool chose this time. */
  values: ActionValues
  /** Those who wait for the answer. */
  waiting: Set<(agreed: boolean) => void>
}

/** The commands of one opened tool: what it asks for, and what is running. */
export class CommandRuns {
  /** The first one is on the screen. The others come after it. */
  asked = $state.raw<Asked[]>([])
  /** The extension of this tool waits for the person's yes. */
  waits = $state(false)
  /** Those that have been running for a while. */
  slow = $state.raw<{ command: string; end: AbortController }[]>([])
  #api: Commands
  #tool: string
  #unfinished = 0
  /** What the person said no to, by its content, so that the tool can't ask until they give in. */
  #declined = new Set<string>()

  constructor(api: Commands, tool: string) {
    this.#api = api
    this.#tool = tool
  }

  async run(
    command: string,
    values: ActionValues,
    wanted: AbortSignal,
    onText?: OnText,
  ): Promise<CommandResult> {
    if (this.#unfinished >= mostOfATool) {
      const reason = `This tool already has ${mostOfATool} commands that aren’t finished.`
      return { result: 'refused', reason }
    }
    const byPerson = new AbortController()
    this.#unfinished++
    const signal = AbortSignal.any([wanted, byPerson.signal])
    try {
      const result = await this.#runAllowed(command, values, signal, byPerson, onText)
      if (!signal.aborted) return result
      const [by, who] = wanted.aborted
        ? (['tool', 'The tool'] as const)
        : (['person', 'You'] as const)
      return {
        result: 'stopped',
        by,
        reason: `${who} stopped ${quoted(command)}.`,
        output: '',
        errors: '',
      }
    } finally {
      this.#unfinished--
    }
  }

  /** Ends those in `slow`. */
  stop() {
    for (const { end } of this.slow) end.abort()
  }

  answer(asked: Asked, agreed: boolean) {
    if (!agreed) this.#declined.add(asked.question.content)
    // One yes is for all commands of the tool, so nothing else asks after it.
    const answered = agreed ? this.asked : [asked]
    this.asked = this.asked.filter((other) => !answered.includes(other))
    for (const { waiting } of answered) for (const tell of [...waiting]) tell(agreed)
  }

  async #runAllowed(
    command: string,
    values: ActionValues,
    signal: AbortSignal,
    byPerson: AbortController,
    onText: OnText | undefined,
  ): Promise<CommandResult> {
    for (;;) {
      const answer = await this.#start(command, values, signal, byPerson, onText)
      if (answer.result !== 'asks' || signal.aborted) return answer as CommandResult
      if (isAdded(this.#tool)) {
        this.waits = true
        return waitsFor(this.#tool)
      }
      const { question } = answer
      const known = this.#declined.has(question.content)
      if (known || !(await this.#ask(question, values, signal))) {
        const reason = `You didn’t allow ${quoted(command)}. Close this tool and open it again to be asked again.`
        return { result: 'declined', reason }
      }
      const allowed = await this.#api.allow(this.#tool, question)
      if (allowed.result === 'unknown') {
        return { result: 'refused', reason: 'Flab doesn’t answer, so the command didn’t run.' }
      }
      // If it was refused, the command is another one by now, and Flab asks about that one.
    }
  }

  async #start(
    command: string,
    values: ActionValues,
    signal: AbortSignal,
    byPerson: AbortController,
    onText: OnText | undefined,
  ) {
    if (onText && followed >= followedAtOnce) {
      const reason = `This page already follows ${followedAtOnce} commands, and your browser has no room for more. Close a tool that follows one, or stop it.`
      return { result: 'refused', reason } as const
    }
    // Right away when it's stopped, because the next selection may already follow another one.
    let counts = onText !== undefined
    if (counts) followed++
    const forget = () => {
      if (counts) followed--
      counts = false
    }
    signal.addEventListener('abort', forget)
    // `run` says who stopped it.
    if (!(await enter(signal))) {
      forget()
      return { result: 'refused', reason: 'It was stopped.' } as const
    }
    const one = { command, end: byPerson }
    const timer = setTimeout(() => {
      this.slow = [...this.slow, one]
    }, longEnoughToStop)
    try {
      return await this.#api.run(this.#tool, command, values, signal, { onText })
    } finally {
      clearTimeout(timer)
      this.slow = this.slow.filter((other) => other !== one)
      signal.removeEventListener('abort', forget)
      forget()
      leave()
    }
  }

  /** Waits for the person. No, if nobody wants to know any more. */
  #ask(question: CommandQuestion, values: ActionValues, signal: AbortSignal) {
    if (signal.aborted) return false
    let asked = this.asked.find((other) => other.question.content === question.content)
    if (!asked) {
      asked = { question, values, waiting: new Set() }
      this.asked = [...this.asked, asked]
    }
    const { waiting } = asked
    return new Promise<boolean>((resolve) => {
      const done = (agreed: boolean) => {
        signal.removeEventListener('abort', gone)
        waiting.delete(done)
        resolve(agreed)
      }
      const gone = () => {
        done(false)
        if (waiting.size === 0) this.asked = this.asked.filter((other) => other.waiting !== waiting)
      }
      waiting.add(done)
      signal.addEventListener('abort', gone)
    })
  }
}

/**
 * Asks Flab for an action. If the person hasn't allowed its command yet, `allow` shows it to them, and
 * then it's asked for again. It goes on when this page is closed, so nobody here can stop it.
 */
export async function act(
  api: FlabApi,
  by: string | null,
  action: { name: string; target: Ref; values?: ActionValues | undefined; agreed: boolean },
  allow: (asks: ActionAsks) => Promise<boolean>,
): Promise<AddedActionResult> {
  const { name, target, values, agreed } = action
  const ask = () => api.act(by, name, target, values, agreed)
  // Flab's own actions run no command, so they don't wait for one.
  if (name.startsWith('flab/')) return (await ask()) as AddedActionResult
  for (;;) {
    await enter(new AbortController().signal)
    const answer = await ask().finally(leave)
    if (answer.result !== 'asks') return answer
    if (isAdded(answer.from)) return waitsFor(answer.from)
    if (!(await allow(answer))) return { result: 'declined' }
    const allowed = await api.commands.allow(answer.from, answer.question)
    if (allowed.result === 'unknown')
      return { result: 'refused', reason: 'Flab doesn’t answer, so nothing happened.' }
    // If it was refused, the command is another one by now, and Flab asks about that one.
  }
}

// How many commands run now, over all tools of this page, and who waits for one to end.
let count = 0
/** Those of them that somebody follows. */
let followed = 0
const queue: (() => void)[] = []

/** Waits for a place, which `leave` gives back. Without one, nobody wants the command any more. */
async function enter(signal: AbortSignal): Promise<boolean> {
  if (signal.aborted) return false
  if (count < atOnce) {
    count++
    return true
  }
  return new Promise((resolve) => {
    const next = () => {
      signal.removeEventListener('abort', gone)
      resolve(true)
    }
    const gone = () => {
      queue.splice(queue.indexOf(next), 1)
      resolve(false)
    }
    queue.push(next)
    signal.addEventListener('abort', gone, { once: true })
  })
}

/** The next one gets the place at once, so that nobody else can take it. */
function leave() {
  const next = queue.shift()
  if (next) next()
  else count--
}
