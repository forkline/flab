import type { ConversationSummary, Product, Ref, Work } from '@forkline/flab-tool'
import type { Theme } from '@forkline/flab-tool/protocol'
import type { Connection, LocalTool } from '../api.ts'
import type { Mark } from '../point/marks.ts'
import type { OnPage } from '../point/spot.ts'
import type { Services } from '../Slot.svelte'
import type { Adds } from '../shared.ts'
import type { Drafts } from './drafts.svelte.ts'
import type { LeftBehind } from './left-behind.svelte.ts'
import type { Pictures } from './pictures.svelte.ts'
import type { Card, Talks } from './source.ts'

/** What the page around the strips knows, for all of them. */
export interface TalkServices {
  readonly talks: Talks
  readonly drafts: Drafts
  readonly pictures: Pictures
  /** First messages that went on without the person. */
  readonly left: LeftBehind
  readonly products: Product[]
  /** The name of the one that the page is about. */
  readonly product: string | undefined
  readonly connection: Connection
  /** All in which an agent asks something. */
  readonly asking: ConversationSummary[]
  /** Which conversations are on the screen, so that a tool can only write into one that is. */
  readonly open: Map<symbol, Ref | null>
  /** Why the field of one that is on the screen takes no words from a tool now. */
  readonly closed: Map<symbol, { place: string; why: string }>
  /** The forms of Flab that are open over a conversation. Nothing else comes over them. */
  readonly forms: Set<symbol>
  /** The work item that the next new conversation works on, after “Work on this”. */
  readonly workOn: Work | undefined
  dropWorkOn(): void
  /** The new conversation is about this product, and works on this item. */
  keepNotes(product: string, work: string | undefined): void
  notesSent(): void
  /** A card with notes that Flab put there by itself, which is for a new conversation. */
  isNotes(card: Card): boolean
  /** The cards with the notes aren’t there yet. */
  readonly notesLoading: boolean
  /** Takes the person to where a product is added, and then goes on to look at it with them. */
  addProduct(): void
  /** Takes the person to where Flab is set up, if there is such a page. */
  readonly openSetup: (() => void) | undefined
  /** Whether `products` is what Flab has. Before that it's empty because nothing was read. */
  readonly productsRead: boolean
  /** Why they couldn't be read, until they are. */
  readonly productsProblem: string | undefined
  /** What the tools call their kinds and actions, and the person’s own tools. */
  readonly adds: Adds
  readonly tools: LocalTool[]
  /** What a preview of such a tool needs, which opens beside the conversation. */
  readonly preview: { services: Services; theme: Theme; product: Product | undefined }
  /** Takes the person to the preview of a tool that the agent of a conversation made. */
  lookAtMade(talk: string, tool: string): void
  /**
   * What somebody wrote on a place in the page beside this conversation waits at its field. Gives back
   * why it can't.
   */
  commentOnPage(
    talk: Ref,
    mark: Mark & { title: string; text: string },
    page?: OnPage,
  ): Promise<string | undefined>
  /** Takes the person to that place. */
  showOnPage(page: OnPage): void
  /** Takes the person to a thing, because they pressed it in Flab's own part. */
  show(thing: Ref): void
}
