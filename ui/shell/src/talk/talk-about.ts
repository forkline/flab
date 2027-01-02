import type { Folder } from './your-editor.svelte.ts'

/** What the bar of a panel says of the conversation in it, and what its menu can offer. */
export interface TalkAbout {
  /** Empty while it is read. */
  title: string
  /** Something was said, so something can be made of it. */
  canGoOn: boolean
  /** A question can be asked on the side, in a second conversation. */
  canGoAside: boolean
  /** It has a private copy that can be removed. */
  hasCopy: boolean
  /** Where it works, if that is a folder that can be opened. */
  folder: Folder | undefined
  /** It works on a work item. */
  hasWork: boolean
  /** More can be said in it. */
  isOpen: boolean
  /**
   * Changes when what can be committed may have changed. Without one, it works where nothing can be
   * committed.
   */
  changes: string | undefined
  /** There is one, and not only the field for a new one. */
  isThere: boolean
}
