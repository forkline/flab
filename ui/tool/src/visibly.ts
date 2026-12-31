/**
 * Shows characters that would hide or reorder what a person agrees to or is told: control and format
 * characters, everything else that draws nothing, and line ends that only some programs know.
 */
export const visibly = (text: string) =>
  text.replace(/[\p{Cc}\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}]/gu, (character) =>
    /[\n\t]/.test(character)
      ? character
      : `⟨${character.codePointAt(0)?.toString(16).toUpperCase().padStart(4, '0')}⟩`,
  )

/** What a conversation is called where it has no title, as with only an attached file. */
export const untitled = 'Without a title'
