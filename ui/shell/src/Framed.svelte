<script lang="ts">
/** A frame that no other frame of the page can find. See `frames.ts`. */
import { untrack } from 'svelte'
import type { HTMLAttributes } from 'svelte/elements'

interface Props extends HTMLAttributes<HTMLElement> {
  src: string
  title: string
  /** What the page in it may do. Without one, its own policy says it. */
  sandbox?: string
  /** Keeps it out of sight: avoids a flash before the tool knows its theme. */
  isStarting?: boolean
  /** What goes with it: runs before anything of its page does, and gives back what ends it. */
  onFrame?: (frame: HTMLIFrameElement) => (() => void) | undefined
  frame?: HTMLIFrameElement | undefined
}

let { src, title, sandbox, isStarting = false, onFrame, frame = $bindable(), ...rest }: Props = $props()

function fill(place: HTMLElement) {
  return untrack(() => {
    const made = document.createElement('iframe')
    made.style.cssText = 'display: block; width: 100%; height: 100%; border: 0; border-radius: inherit'
    if (sandbox !== undefined) made.setAttribute('sandbox', sandbox)
    made.referrerPolicy = 'no-referrer'
    made.title = title
    made.src = src
    place.attachShadow({ mode: 'open', delegatesFocus: true }).append(made)
    frame = made
    const end = onFrame?.(made)
    return () => {
      end?.()
      frame = undefined
    }
  })
}

$effect(() => {
  if (!frame) return
  frame.title = title
  frame.classList.toggle('starting', isStarting)
  frame.style.opacity = isStarting ? '0' : ''
})
</script>

<div {...rest} class={['framed', rest.class]} {@attach fill}></div>
