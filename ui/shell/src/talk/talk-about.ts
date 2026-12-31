/** What the bar of a panel says of the conversation in it, and what its menu can offer. */
export interface TalkAbout {
  /** Empty while it is read. */
  title: string
  /** Something was said, so something can be made of it. */
  canGoOn: boolean
  /** It has a private copy that can be removed. */
  hasCopy: boolean
  /** Where it works is a folder that can be opened. `copy` is a private one. */
  folder: 'copy' | 'other' | undefined
  /** It works on a work item. */
  hasWork: boolean
  /** More can be said in it. */
  isOpen: boolean
  /** There is one, and not only the field for a new one. */
  isThere: boolean
}
