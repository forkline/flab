import type { Block } from '@forkline/flab-tool'
import { untrack } from 'svelte'
import type { Attachment } from 'svelte/attachments'

/** Puts a block into an element, and gives it the data again whenever that changes. */
export function block<Data, Options>(
  make: (place: Element) => Block<Data, Options>,
  data: () => Data | undefined,
): Attachment {
  return (place) => {
    const made = untrack(() => make(place))
    $effect(() => made.show(data()))
    return () => made.remove()
  }
}
