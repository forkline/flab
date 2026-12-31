import { hostBehindName, saysTarget } from '@forkline/flab-tool/address'

/** A text of the core or of a connector, in the parts that a page shows in different ways. */
export type Told =
  | { is: 'words'; text: string }
  /** `to` is where it leads, if its words don't say it. */
  | { is: 'link'; text: string; to?: string }
  /** Something to run in a terminal. */
  | { is: 'command'; text: string }

/**
 * What is between backticks is a command, and an address that begins with `https://` is a link,
 * unless it has a name before its host. Nothing else is read out of it, so a text without either is
 * one part.
 */
export function partsOf(text: string): Told[] {
  const parts: Told[] = []
  for (const piece of text.split(/(`[^`\n]+`|https:\/\/[^\s`]*[^\s`.,;:!?)”’"'])/)) {
    if (!piece) continue
    const link = piece.startsWith('https://') ? linkOf(piece) : undefined
    if (piece.startsWith('`') && piece.length > 2)
      parts.push({ is: 'command', text: piece.slice(1, -1) })
    else if (link) parts.push(link)
    // A command has a line of its own, so the full stop behind it would stand alone.
    else if (parts.at(-1)?.is === 'command' && /^[.,;:]?\s*$/.test(piece)) continue
    else {
      // An address that is no link reads on with the words around it.
      const last = parts.at(-1)
      if (last?.is === 'words') last.text += piece
      else parts.push({ is: 'words', text: piece })
    }
  }
  return parts
}

/** A name before the host reads like the host, so such an address is never one to press. */
function linkOf(text: string): Told | undefined {
  const url = URL.parse(text)
  if (!url || hostBehindName(url) !== undefined) return
  return { is: 'link', text, ...(!saysTarget(text, url.href) && { to: url.href }) }
}
