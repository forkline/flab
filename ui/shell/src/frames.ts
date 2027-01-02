/**
 * Each frame of the page is in a shadow tree of its own (`Framed.svelte`). Otherwise every one of them
 * can reach all the others, by `top.frames`, and send them messages that Flab never sees. A tool has no
 * network, but the page of a server beside it does. See `docs/decisions/0111`.
 */

/** What has the keyboard, also if that is a frame. `document.activeElement` is only its place then. */
export function withKeyboard(): Element | null {
  const at = document.activeElement
  return at?.shadowRoot?.activeElement ?? at
}

/** The first frame within this part of the page. */
export const frameIn = (part: Element | null | undefined) =>
  part?.querySelector('.framed')?.shadowRoot?.querySelector('iframe') ?? undefined
