/** What one agent of a conversation said and did. All of it is data, and none of it is Flab's words. */
import { type Entry, type EntryPart, type Ref, type View, visibly } from '@forkline/flab-tool'

const outcomes: Record<string, string> = {
  open: 'Not answered yet',
  allowed: 'Allowed',
  refused: 'Not allowed',
  answered: 'Answered',
  skipped: 'Skipped',
  cancelled: 'Not needed any more',
  lost: 'Nobody can answer it any more',
}

/** So many of the last entries are there at first. */
const last = 50

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, name = '', text = '') =>
  Object.assign(document.createElement(tag), { className: name, textContent: text })

const results = {
  pending: 'waits',
  in_progress: 'runs',
  completed: 'done',
  failed: 'failed',
  stopped: 'stopped',
  unknown: 'its end wasn’t seen',
}

function drawn(entry: Entry, select: (agent: string) => void) {
  const element = make('li', entry.type)
  const says = (who: string, text: string) =>
    element.append(make('p', 'who', who), make('p', 'words', visibly(text)))
  if (entry.type === 'message') says('You', entry.text)
  else if (entry.type === 'answer' || entry.type === 'thought') {
    says(entry.type === 'answer' ? 'It said' : 'It thought', entry.text)
  } else if (entry.type === 'tool') {
    const head = make('p', 'call')
    const state = make('span', 'result', results[entry.state])
    state.dataset.state = entry.state
    head.append(make('code', '', visibly(entry.title)), ' ', state)
    element.append(head)
    if (entry.output) {
      const details = make('details')
      details.append(make('summary', '', 'What it printed'), make('pre', '', visibly(entry.output)))
      element.append(details)
    }
  } else if (entry.type === 'agent') {
    const button = make('button', '', `It started: ${visibly(entry.title || 'another agent')}`)
    button.type = 'button'
    button.onclick = () => select(entry.id)
    element.append(button)
  } else if (entry.type === 'note') {
    says('Flab', `${entry.what.replaceAll('_', ' ')}${entry.text ? `: ${entry.text}` : ''}`)
  } else if (entry.type === 'permission' || entry.type === 'form') {
    // A question and how it ended. It is answered below the conversation, and never here.
    says(entry.type === 'form' ? 'It had a question' : 'It asked for permission', entry.title)
    element.append(make('p', 'result', outcomes[entry.state] ?? entry.state))
  }
  return element
}

/** Shows the last entries of one agent, and what is new, until `signal` aborts. */
export async function read(
  place: HTMLElement,
  view: View,
  conversation: Ref<'flab/conversation'>,
  agent: string,
  signal: AbortSignal,
  select: (agent: string) => void,
) {
  const list = make('ol')
  const items = new Map<number, HTMLElement>()
  const { entries, end, more } = await view.entries(conversation, { agent, limit: last })
  if (signal.aborted) return

  const atEnd = () => place.scrollHeight - place.scrollTop - place.clientHeight < 8
  function put(part: EntryPart) {
    if ('add' in part) {
      items.get(part.entry)?.querySelector('.words')?.append(visibly(part.add))
      return
    }
    const element = drawn(part, select)
    const old = items.get(part.n)
    // What somebody opened stays open.
    if (old?.querySelector('details')?.open)
      element.querySelector('details')?.toggleAttribute('open')
    if (old) old.replaceWith(element)
    else list.append(element)
    items.set(part.n, element)
  }
  for (const entry of entries) put(entry)
  place.replaceChildren(
    ...(more ? [make('p', 'quiet small', 'The conversation has what was before this.')] : []),
    list,
  )
  if (entries.length === 0)
    place.append(make('p', 'quiet small none', 'Flab has nothing that it said or did.'))
  place.scrollTop = place.scrollHeight

  await view.follow(conversation, { after: end, agent, signal }, (parts) => {
    const stays = atEnd()
    for (const part of parts) put(part)
    if (list.childElementCount > 0) place.querySelector('.none')?.remove()
    if (stays) place.scrollTop = place.scrollHeight
  })
}
