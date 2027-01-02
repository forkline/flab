import type { Entry, Sending } from '@forkline/flab-tool'
import { draw, type Uses } from './entry.ts'
import { make } from './make.ts'
import { isPerson } from './replies.ts'

/** The bytes of a small picture. A page of a tool may fetch nothing, and not this either. */
function small(address: string) {
  const [head = '', bytes = ''] = address.split(',')
  const type = /^data:(image\/[a-z]+);base64$/.exec(head)?.[1]
  if (!type) throw new Error('It is on its way.')
  return new Blob([Uint8Array.from(atob(bytes), (one) => one.charCodeAt(0))], { type })
}

/**
 * The message that is on its way to Flab: pale, in the place that it will have, and with “Sending…”
 * below it. It gives way in the same step in which its entry is there. See
 * `docs/decisions/0057-the-field-is-flabs.md#a-message-is-there-at-once`.
 */
export function onItsWay(main: HTMLElement) {
  const place = make('div')
  let shown: Sending | undefined
  let end = new AbortController()

  function clear() {
    shown = undefined
    end.abort()
    place.replaceChildren()
  }

  return {
    /** Goes after the last entry. */
    place,
    clear,
    show(message: Sending) {
      // It only has a conversation now.
      if (shown?.at === message.at) {
        shown = message
        return
      }
      clear()
      shown = message
      end = new AbortController()
      const { at, text, along = [], pictures = [] } = message
      const never = async () => {
        throw new Error('It is on its way.')
      }
      const uses = {
        view: { read: never },
        picture: async (id: string) =>
          small(pictures.find((one) => one.id === id)?.small ?? (await never())),
        signal: end.signal,
        open() {},
        head() {},
      }
      const entry = {
        type: 'message',
        id: '',
        n: 0,
        turn: 0,
        agent: 'main',
        mark: 'sending',
        at,
        text,
        along: along.map((card) => ({ ...card, about: null, evidence: { id: '' } })),
        pictures,
      } as unknown as Entry
      const { element, show } = draw(entry, uses as unknown as Uses)
      show(entry)
      element.classList.add('sending')
      // As far below the last one as its entry will be.
      place.className = main.querySelector('article') ? 'box' : ''
      place.replaceChildren(element)
      main.append(place)
    },
    /** This entry is there now. `isNew` if it came while the conversation was open. */
    sees(entry: Entry, isNew: boolean) {
      if (!shown || entry.type !== 'message' || !isPerson(entry.by)) return
      // One with the same words can be much older.
      if (isNew || shown.text === entry.text) clear()
    },
  }
}
