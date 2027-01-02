/** The line above the first message of a conversation that went on from another one. */
import type { AsideOf, Conversation, Ref } from '@forkline/flab-tool'
import { plain } from '@forkline/flab-tool'
import { leftWords } from './left.ts'
import { button, make, setText } from './make.ts'

const stateOf = ({ ready, failed, turns }: AsideOf) => {
  if (failed) return `It couldn’t begin: ${plain(failed)}`
  if (!ready) return 'Its history and its files are on their way.'
  const history = turns
    ? `the ${turns === 1 ? 'turn' : `${turns} turns`} until there`
    : 'its beginning'
  return `The agent knows ${history}. The files are a copy of their own.`
}

export function begunFrom(
  read: (ref: Ref<'flab/conversation'>) => Promise<Conversation>,
  show: (ref: Ref<'flab/conversation'>) => void,
) {
  const element = make('div')
  element.id = 'from'
  element.hidden = true
  const words = make('p', 'small quiet')
  const link = button('another conversation', () => from && show(from))
  words.append('Went on from ', link)
  const state = make('p', 'small quiet')
  const more = make('details', 'small quiet')
  const limits = make('ul')
  more.append(make('summary', '', 'What isn’t as it was there'), limits)
  element.append(words, state, more)
  let from: Ref<'flab/conversation'> | undefined
  return {
    element,
    hear({ aside_of, limits: all = [], ref }: Conversation) {
      element.hidden = !aside_of
      if (!aside_of) return
      if (from?.id !== aside_of.conversation) {
        from = { ...ref, id: aside_of.conversation }
        delete from.at
        // Without its title, the link still leads there.
        read(from).then(
          ({ title }) => setText(link, title ? plain(title) : 'another conversation'),
          () => {},
        )
      }
      setText(state, stateOf(aside_of))
      state.classList.toggle('wrong', aside_of.failed !== undefined)
      const lines = [...leftWords(aside_of.left), ...all]
      more.hidden = lines.length === 0
      if (limits.childElementCount !== lines.length)
        limits.replaceChildren(...lines.map((one) => make('li', '', one)))
    },
  }
}
