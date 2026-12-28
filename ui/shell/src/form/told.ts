/** A text of the core or of a connector, in the parts that a page shows in different ways. */
export type Told =
  | { is: 'words'; text: string }
  | { is: 'link'; text: string }
  /** Something to run in a terminal. */
  | { is: 'command'; text: string }

/**
 * What is between backticks is a command, and an address that begins with `https://` is a link.
 * Nothing else is read out of it, so a text without either is one part.
 */
export function partsOf(text: string): Told[] {
  const parts: Told[] = []
  for (const piece of text.split(/(`[^`\n]+`|https:\/\/[^\s`]*[^\s`.,;:!?)”’"'])/)) {
    if (!piece) continue
    if (piece.startsWith('`') && piece.length > 2)
      parts.push({ is: 'command', text: piece.slice(1, -1) })
    else if (piece.startsWith('https://')) parts.push({ is: 'link', text: piece })
    // A command has a line of its own, so the full stop behind it would stand alone.
    else if (parts.at(-1)?.is === 'command' && /^[.,;:]?\s*$/.test(piece)) continue
    else parts.push({ is: 'words', text: piece })
  }
  return parts
}
