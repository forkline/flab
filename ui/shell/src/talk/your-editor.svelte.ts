/**
 * The person's own editor: which one opens, and how the opening of a folder goes. All of it stays on
 * Flab's page, and no tool is told any of it. See `docs/decisions/0109-open-in-your-editor.md`.
 */
import type { EditorsHere, Talks } from './source.ts'

/** Whose folder it is: a private copy, an empty one that Flab made, or one of the person's own. */
export type Folder = 'copy' | 'empty' | 'own'

/** What the button says of a folder that Flab made, where an agent wrote, see 0109. */
export const trustWords = (folder: Folder) =>
  folder === 'own'
    ? undefined
    : `If your editor trusts your home folder, it trusts this ${folder === 'copy' ? 'copy' : 'folder'} too, and what the agent wrote can run.`

const key = 'editor-trust'
/** How long the button says that it opened. */
const shown = 2_500

export class YourEditor {
  /** Missing until Flab has looked. */
  here = $state.raw<EditorsHere>()
  /** The conversation whose folder is being opened, and the editor's name. One at a time. */
  going = $state.raw<{ id: string; name: string }>()
  came = $state.raw<{ id: string; opened?: string; problem?: string }>()
  /** The person doesn't need what `trustWords` says any more, now or for good. */
  knowsTrust = $state(localStorage.getItem(key) === 'known')
  readonly #talks: Talks
  #turn = 0

  constructor(talks: Talks) {
    this.#talks = talks
  }

  /** The one that a press opens. */
  get usual() {
    const { editors, usual, problem } = this.here ?? {}
    return problem ? undefined : editors?.find(({ id }) => id === usual)
  }

  async read() {
    const mine = ++this.#turn
    // Without an answer, what is known stays. The press itself says what is wrong.
    const here = await this.#talks.editors().catch(() => undefined)
    if (here && mine === this.#turn) this.here = here
  }

  /** Only for a press on Flab's own button. */
  async open(id: string) {
    if (this.going !== undefined) return
    // The settings can say another one by the time that the press arrives.
    const { id: editor, name = '' } = this.usual ?? {}
    this.going = { id, name }
    this.came = undefined
    const result = await this.#talks.openInEditor(id, editor)
    this.going = undefined
    if (result.result === 'done') {
      const came = { id, opened: result.value.editor }
      this.came = came
      setTimeout(() => {
        if (this.came === came) this.came = undefined
      }, shown)
    } else {
      const problem = result.reason ?? 'Flab didn’t answer, so it isn’t known whether it opened.'
      this.came = { id, problem }
    }
    void this.read()
  }

  hideProblem() {
    if (this.came?.problem) this.came = undefined
  }

  /** Until the page is loaded again, or `forGood` in this browser. */
  hideTrust(forGood: boolean) {
    this.knowsTrust = true
    if (forGood) localStorage.setItem(key, 'known')
  }
}

const all = new WeakMap<Talks, YourEditor>()

/** The same for all of the page, so that a change in Settings counts at once. */
export function yourEditor(talks: Talks) {
  const known = all.get(talks) ?? new YourEditor(talks)
  all.set(talks, known)
  return known
}
