/** Changing something in the Flab repository: first the plan, then what the person agreed to. */
import { type Edit, type Edited, type EditPlan, NoReply } from './api.ts'

/** What the dialog is about. */
export interface Wish<E = Edit> {
  /** The folder of the tool, or the name of what else this is about. */
  tool: string
  edit: E
  title: string
  yes: string
  about?: string
}

type Changed = Extract<Edited, { result: 'changed' }>

/** Answers with a plan, and does it if `agree` is from that plan. */
type Change<E> = (tool: string, edit: E, agree?: string) => Promise<Edited>

const lost = 'Flab didn’t answer after you agreed, so nobody knows whether it happened.'

export class Editor<E = Edit> {
  /** What the person looks at now. */
  open = $state.raw<{ wish: Wish<E>; plan: EditPlan; isNew: boolean }>()
  #change: Change<E>
  #end: ((how: 'done' | 'same' | 'no' | Changed) => void) | undefined
  #abort: ((error: Error) => void) | undefined
  /** The reply to a yes never came, so it may have been done. */
  #lost = false

  constructor(change: Change<E>) {
    this.#change = change
  }

  /**
   * Fails if Flab refuses even to plan it. Fails with `NoReply` if the person agreed and then closed
   * the question without an answer from Flab: then nobody knows whether it was done.
   */
  async do(wish: Wish<E>): Promise<'done' | 'same' | 'no' | Changed> {
    const answer = await this.#change(wish.tool, wish.edit)
    if (answer.result === 'changed') return answer
    if (answer.result !== 'plan') return answer.result
    this.open = { wish, plan: answer.plan, isNew: false }
    this.#lost = false
    return new Promise((resolve, reject) => {
      this.#end = resolve
      this.#abort = reject
    })
  }

  /** The person said yes to this plan. If it isn't true any more, they get to see the new one. */
  agree = async (plan: EditPlan): Promise<undefined> => {
    if (!this.open) return
    const { wish } = this.open
    const answer = await this.#change(wish.tool, wish.edit, plan.agree).catch((error) => {
      if (error instanceof NoReply) this.#lost = true
      throw error
    })
    if (answer.result === 'plan') this.open = { wish, plan: answer.plan, isNew: true }
    else this.#finish(answer.result === 'changed' ? answer : answer.result)
  }

  close = () => this.#finish('no')

  #finish(how: 'done' | 'same' | 'no' | Changed) {
    this.open = undefined
    // Saying no to what may be done already would be a lie.
    if (how === 'no' && this.#lost) this.#abort?.(new NoReply(lost))
    else this.#end?.(how)
    this.#end = this.#abort = undefined
  }
}
