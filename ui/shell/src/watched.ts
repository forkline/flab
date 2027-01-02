/**
 * Says which conversations the person looks at now, so that no notification comes for one of them.
 * See `docs/decisions/0061-a-conversation.md#when-it-tells-you`.
 *
 * A page that is only visible isn't looked at: it can be beside the window that somebody works in.
 * So it counts only while it has the keyboard, which it also has while one of its frames has it.
 */

/** How often the page looks at itself, for a change that no event says. */
const looksEvery = 1_000
/** How often it says the same again. Flab forgets a page that says nothing for 40 seconds. */
const saysEvery = 15_000
/** More than fit on a screen, and as many as Flab takes. */
const most = 16

/** `say` gets all of them each time, with a name that is only this page's. */
export function createWatched(say: (page: string, conversations: string[]) => Promise<unknown>) {
  const page = crypto.randomUUID()
  /** How many panels show each one. */
  const panels = new Map<string, number>()
  let said: string[] = []
  let saidAt = 0
  let isSaying = false

  function look() {
    const isHere = document.visibilityState === 'visible' && document.hasFocus()
    const ids = isHere ? [...panels.keys()].slice(0, most) : []
    const isSame = ids.join() === said.join()
    if (isSame && (ids.length === 0 || performance.now() - saidAt < saysEvery)) return
    // One after the other, so that an earlier word doesn't arrive last.
    if (isSaying) return
    isSaying = true
    said = ids
    saidAt = performance.now()
    say(page, ids)
      // Flab forgets what it doesn't hear again, and hears the next one.
      .catch(() => {})
      .then(() => {
        isSaying = false
        look()
      })
  }

  /** While the keyboard goes from the page to one of its frames, neither has it for a moment. */
  const soon = () => void setTimeout(look)
  setInterval(look, looksEvery)
  for (const name of ['focus', 'blur'] as const) window.addEventListener(name, soon)
  document.addEventListener('visibilitychange', soon)

  /** This one came onto the screen in a panel, or left it. */
  return (id: string, isOn: boolean) => {
    const count = (panels.get(id) ?? 0) + (isOn ? 1 : -1)
    if (count > 0) panels.set(id, count)
    else panels.delete(id)
    soon()
  }
}
