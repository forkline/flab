/**
 * What one can do at a message of one's own: go back to before it, or go on from before it in a
 * second conversation. The row is there when the pointer or the keyboard is at the message, and
 * always where there is no pointer. Each says why it can't, if it can't.
 */
import type { ActionResult, Conversation } from '@forkline/flab-tool'
import { make, setText } from './make.ts'

type Values = { before: string; text: string }
export interface Goes {
  back(values: Values): Promise<ActionResult>
  aside(values: Values): Promise<ActionResult>
}

const svg = 'http://www.w3.org/2000/svg'
const pictures = {
  back: 'M9 14l-4-4 4-4M5 10h9a5 5 0 0 1 0 10h-3',
  aside: 'M6 4v16M6 15h7a4 4 0 0 0 4-4V5M13.5 8.5L17 5l3.5 3.5',
}

/** Words for the person from what a request came to. Nothing if all is well. */
export function wrongWith(answer: ActionResult) {
  if (answer.result === 'done' || answer.result === 'declined') return ''
  return answer.reason ?? 'Nobody knows whether it worked. Look before you press it again.'
}

type Can = { can: true } | { can: false; why: string } | undefined

/** Nothing while nobody knows whether its engine can do it. */
function may(now: Conversation, name: 'go_back' | 'go_aside'): Can {
  const { state, reason } = now.harness?.operations?.[name] ?? {}
  if (now.closing || (state !== 'can' && state !== 'cannot')) return
  if (state === 'cannot') return { can: false, why: reason || 'This engine can’t do it.' }
  if (now.copy_removed)
    return { can: false, why: 'Its copy was removed, so there are no files to go back to.' }
  if (name === 'go_aside') return { can: true }
  if (now.place?.type === 'folder')
    return {
      can: false,
      why: 'It works in your own folder, where Flab puts nothing back. Go on from here in a new conversation.',
    }
  if (now.state === 'working' || now.state === 'asking')
    return { can: false, why: 'It works now. Stop it first.' }
  if (now.waiting?.length) return { can: false, why: 'A message waits. Take it back first.' }
  return { can: true }
}

function act(name: keyof typeof pictures, words: string, does: () => Promise<ActionResult>) {
  const element = make('button')
  element.type = 'button'
  // The keys come to it at the message that one is at, and not at each one on the way.
  element.tabIndex = -1
  element.setAttribute('aria-label', words)
  const picture = document.createElementNS(svg, 'svg')
  picture.setAttribute('viewBox', '0 0 24 24')
  picture.setAttribute('aria-hidden', 'true')
  const line = document.createElementNS(svg, 'path')
  line.setAttribute('d', pictures[name])
  picture.append(line)
  element.append(picture)
  let why = ''
  return {
    element,
    hear(now: Can) {
      element.hidden = !now
      why = now && !now.can ? now.why : ''
      element.title = why ? `${words}. ${why}` : words
      element.setAttribute('aria-disabled', String(why !== ''))
    },
    press: async () => why || wrongWith(await does()),
  }
}

/** Puts the row into the message. Gives back what hears how the conversation is. */
export function actsOf(
  message: HTMLElement,
  { id: before, at }: { id: string; at: string },
  text: () => string,
  goes: Goes,
) {
  const row = make('div', 'acts')
  const time = make('time', 'quiet', at)
  const says = make('p', 'why small')
  says.setAttribute('role', 'status')
  const values = () => ({ before, text: text() })
  const all = [
    act('back', 'Go back to here', () => goes.back(values())),
    act('aside', 'Go on from here in a new conversation', () => goes.aside(values())),
  ] as const
  row.append(time, ...all.map(({ element }) => element))
  let isBusy = false
  for (const { element, press } of all) {
    element.onclick = async () => {
      if (isBusy) return
      isBusy = true
      element.setAttribute('aria-busy', 'true')
      setText(says, '')
      setText(says, await press())
      element.removeAttribute('aria-busy')
      isBusy = false
    }
  }
  const reach = (isHere: boolean) => {
    for (const { element } of all) element.tabIndex = isHere ? 0 : -1
  }
  message.addEventListener('focusin', () => reach(true))
  message.addEventListener('focusout', ({ relatedTarget }) =>
    reach(relatedTarget instanceof Node && message.contains(relatedTarget)),
  )
  message.append(row, says)
  return (now: Conversation) => {
    all[0].hear(may(now, 'go_back'))
    all[1].hear(may(now, 'go_aside'))
    const isShown = all.some(({ element }) => !element.hidden)
    row.hidden = !isShown
    message.classList.toggle('goes', isShown)
  }
}
