import type {
  AddedActionResult as ActionResult,
  Asker,
  Changes,
  CheckedBranch,
  CommandResult,
  Day,
  Entries,
  EntryPart,
  Link,
  Notes,
  Published,
  Query,
  QueryAnswer,
  Ref,
  Work,
  WorkChange,
  WriteResult,
} from '@forkline/flab-tool'
import type {
  ActionValues,
  Manifest,
  PictureData,
  WhichEntries,
} from '@forkline/flab-tool/protocol'
import type { Added } from './added.ts'
import type { Connections, Looking } from './connections.ts'
import type { Followed } from './following.ts'
import type { Looked } from './opened.ts'
import type { Ready } from './ready.ts'
import type { Sharing } from './share.ts'
import type { NewNext, RepositoryStart, Talks } from './talk/source.ts'

/**
 * - `live`: changes arrive as they happen.
 * - `gone`: Flab doesn't answer. What is on the page may be old. It keeps trying.
 */
export type Connection = 'connecting' | 'live' | 'gone'

/** A pull request by the ticket that a connection gave, or a branch of a repository. */
export type NewLook = { product: string } & (
  | { ticket: { connection: string; id: string } }
  | { repository: string; ref: string }
)

export interface LookFile {
  path: string
  change: 'added' | 'changed' | 'removed'
}

/** What Flab fetched of a branch from elsewhere, before anything of it runs. */
export interface BranchLook {
  id: string
  product: string
  title: string
  of: CheckedBranch
  is_stranger: boolean
  work?: Ref
  compared_with?: { branch: string; commit: string }
  checks: { name: string; command: string }[]
  instructions: LookFile[]
  more_instructions: number
  files: LookFile[]
  more_files: number
  diff?: { text: string; shortened: boolean }
  commits_say: string[]
  /** What the checkout says about signing in and Flab didn't use. */
  unused?: string
  notes: NotesBefore
}

export interface NoteLine {
  name: string
  title: string
}

/** The notes of a product that a run would get. */
export interface NotesBefore {
  notes: NoteLine[]
  /** How many others the workers get by name only. */
  listed: number
  /** The work is on what a stranger wrote. Then `notes` are all that there are to tick. */
  is_stranger: boolean
  /** Stands for exactly these. */
  seen: string
  /** No agent works in the factory. */
  nobody_reads?: boolean
}

/** What a run would be about. */
export interface NotesWish {
  product: string
  work?: string
  text?: string
  from?: NewNext['from']
  /** Whose copy `from` means. */
  conversation?: string
  /** The factory that would run it, by default the one of the product. */
  factory?: string
}

/** What a person chose about the notes, and `seen` of what the form showed. */
export interface NewNotes {
  seen: string
  ticked?: string[]
  without?: string[]
}

export interface NewRun {
  product: string
  /** Checks a branch from elsewhere, at the commit that the person saw. */
  of?: { look: string; commit: string; read: string[] }
  /** For a new work item. */
  text?: string
  /** The id of one that is there already. */
  work?: string
  /** `name` or `name@commit`. The product's own one if it's left out. */
  factory?: string
  /** The same one for the same wish, so that asking again can't start a second run. */
  key: string
  /** For this run alone, in the words of `factory.yaml`. Without them, the factory's hold. */
  limits?: { cost?: string; tokens?: number; time?: string; visits?: number }
  notes?: NewNotes
}

/** What Flab made of a line. See `crates/flab-core/src/sentence.rs`. */
export interface Understood {
  /** The line without the words for the date. */
  text: string
  look_again?: string
  /** The words that were taken for the date. */
  date_words?: string
  /** Why there is no date, although some words look like one. */
  unclear?: string
}

/** `outdated` if somebody else changed the notes first, so nothing was done. */
export type Noted =
  | { result: 'done'; notes: Notes }
  | { result: 'refused' | 'outdated'; reason: string }
  | { result: 'unknown'; reason?: string | undefined }

export interface NewWork {
  text: string
  product?: string
  look_again?: string
  /** The id of the work item that it is below. */
  part_of?: string
}

export type Made = { result: 'done'; work: Work } | Exclude<ActionResult, { result: 'done' }>

export type Started = { result: 'done'; run: Ref } | Exclude<ActionResult, { result: 'done' }>

/** Something that is wrong with a tool, as `flab check` says it. */
export interface Problem {
  file: string
  line: number | null
  message: string
  fix: string
}

/** A tool from the Flab repository, as it is now. What it may do is from the last one that worked. */
export interface LocalTool extends Manifest {
  folder: string
  /** The file of a workspace that holds it, for a panel without code. */
  inFile?: string
  /** The connections that its panel asks for tickets by name. */
  asks?: string[]
  /** The last version that worked, if there was one. */
  version: string | null
  /** What the address of its frame needs, so that nobody else can read its files. */
  key: string
  /** What is wrong with the files as they are now. */
  problems: Problem[]
  /** There is nothing to show yet. */
  building: boolean
  /** The person turned it off on this computer. */
  off?: boolean
  /** The names of the commands that the person allowed. */
  allowed: string[]
  /** The servers that it opens pages of without a question, such as `https://github.com`. */
  opens?: string[]
  /** It has no code, so the form can change it. */
  panel: boolean
  /** It takes the place of Flab's tool with this name. Stands for the original that was copied. */
  original?: string
}

/** One that comes with Flab. */
export interface FlabTool extends Manifest {
  /** Stands for its source, if there can be a copy of it. */
  original?: string
}

/** What a person has to know before they allow a command. See `Question` in the core. */
export interface CommandQuestion {
  command: string
  text: string
  /** The folder of the tool. */
  folder: string
  /** The names of what the tool chooses each time. */
  values: string[]
  /** The files of the tool that it uses, with their text. */
  files: Record<string, string>
  environment: string[]
  /** It has no limits, and ends when nobody looks any more. */
  follows: boolean
  seconds: number
  megabytes: number
  /** Stands for all of this, when the person allows it. */
  content: string
  /** The other commands that the yes is for, on one line each. */
  others?: string[]
  /** For all that the tool runs from now on, or all that this conversation or run makes. */
  counts_for?: 'tool' | 'making'
  /** The difference to what they allowed before, as `git diff` shows it. */
  changes: string | null
  /** What a connector does that a person has to know. A command of a tool has nothing here. */
  says?: string[]
  /** The same for what is as usual, for who looks at the details. */
  also?: string[]
  /** A connector in TypeScript, which runs locked in. Everything else is a program. */
  code?: boolean
}

/** A kind that a tool added. */
export interface AddedKind {
  name: string
  title: string
  /** The fields for a list. The first one is the name of the thing. */
  row: string[]
  /** The full name of the tool that shows one. */
  page: string | null
  /** The full name of the tool that describes it. */
  from: string
}

/** An action that a tool added. */
export interface AddedAction {
  name: string
  title: string
  on: string
  /** The name of the command that does it. */
  run: string
  confirm: boolean
  from: string
}

/** The command of an action isn't allowed yet. Nothing happened. */
export interface ActionAsks {
  result: 'asks'
  question: CommandQuestion
  /** What the command would get this time. */
  values: ActionValues
  /** The full name of the tool whose command it is. */
  from: string
}

/** Something that a tool wants to save. */
export type Write =
  | { type: 'create'; kind: string; data: object; as?: string }
  | { type: 'change'; ref: Ref; revision: number; data: object }
  | { type: 'remove'; ref: Ref; revision: number }

export interface NewEvent {
  event: string
  about: Ref
  data: object
}

export interface Events {
  events: Published[]
  /** The one to go on from. */
  last: string | null
}

/** An action that was asked for. Without `ended`, nobody knows how it went. */
export interface Asked {
  id: string
  at: string
  by?: Asker
  action: string
  title: string
  from: string
  on: Ref
  values: Record<string, unknown>
  ended?: { at: string; result: 'done' | 'refused' | 'failed' | 'unknown'; reason?: string }
}

/** How many things there are of a kind that a tool added. */
export interface KindCount {
  kind: string
  count: number
}

/** The parts of an `extension.yaml`, as they are in the file. Every value is a text. */
export type Part = string | Part[] | { [name: string]: Part }
export type Parts = { [name: string]: Part }

/** Everything that the form for panels lets people choose from. */
export interface Choices {
  kinds: { name: string; fields: FieldChoice[]; since: boolean }[]
  measures: string[]
  blocks: { name: string; options: string[] }[]
  formats: string[]
  tones: string[]
}

export interface FieldChoice {
  name: string
  /** `texts` is a list of them, and one of them is enough for a filter. */
  holds: 'text' | 'texts' | 'number' | 'time' | 'thing'
  /** The only values it can have. */
  words?: string[]
  /** The kind of the thing. */
  of?: string
}

/** The file of a tool, for the form. */
export interface Draft {
  there: boolean
  text: string | null
  /** Stands for this text. */
  base: string | null
  /** Missing if the form can't change the file. */
  draft: Parts | null
  problems: Problem[]
  code: boolean
  /** Why nothing can be saved right now. */
  blocked: string | null
}

/** Something wrong in a draft, and the part that it's about. */
export interface Mistake {
  path: string[]
  message: string
  fix: string
  /** The kind that one press adds to `reads`. */
  reads?: string
}

export interface Preview {
  /** Of the file of a panel. */
  text: string | null
  /** Comments that won't be in the file any more. */
  lost: string[]
  mistakes: Mistake[]
  tool: LocalTool | null
}

/** Where an agent made a tool: in a run for it, or in a conversation, which can show others later. */
export type MadeIn = { run: string } | { conversation: { id: string; revision: number } }

/** What a person can do with a tool in their Flab repository. */
export type Edit =
  | { do: 'save'; draft: Parts; base: string | null }
  | { do: 'to_code'; base: string | null }
  /** What an agent made. With the `base` of an answer `changed`, also over that. */
  | ({ do: 'take'; base: string | null } & MadeIn)
  | { do: 'go_back'; commit: string }
  /** Undoes the commit that kept this. It can be kept again after it. */
  | { do: 'take_back'; conversation: { id: string; revision: number } }
  | { do: 'copy' }
  | { do: 'remove' }

/** What an edit will do. See `Plan` in the core. */
export interface EditPlan {
  agree: string
  folder: string
  files: { path: string; what: 'new' | 'changed' | 'removed' }[]
  diff: string
  first: string[]
  commits: string[]
  lost: string[]
  stays: string[]
  notes: string[]
  /** What a tool that is kept runs on this computer. The press on the button is the yes to it. */
  runs?: string[]
}

export type Edited =
  | { result: 'plan'; plan: EditPlan }
  | { result: 'changed'; base: string | null; diff: string }
  | { result: 'same' }
  | { result: 'done'; commit: string }

/** What a person can do with the file of a workspace. See `save_workspace` in the core. */
export type WorkspaceEdit =
  /** `ticks` are the settings of yours that go into the file too. */
  (
    | { do: 'save'; seen: number; ticks?: { panel: string; name: string }[] }
    | { do: 'go_back'; commit: string }
    | { do: 'remove' }
  ) & { agree?: string }

export type WorkspaceSaved = Edited & {
  /** What is arranged and doesn't go into the file, each in words. */
  out?: string[]
  /** Your settings of panels of the file, where it says something else. */
  values?: { panel: string; name: string; value: string; warning?: string }[]
  /** What is in the file although it may be about you. */
  warnings?: string[]
}

export interface WorkspaceFiles {
  save(workspace: string, edit: WorkspaceEdit): Promise<WorkspaceSaved>
  history(workspace: string): Promise<ToolChange[]>
}

/** A commit that changed a tool. */
export interface ToolChange {
  commit: string
  by: string
  at: string
  message: string
  /** Whether the tool was there afterwards. */
  there: boolean
}

/**
 * Saves the draft of a factory with this `revision`, as the person. `base` is that of a file that
 * they saw, to put theirs over it. Answers with a plan, and does it if `agree` is from that plan.
 */
export type SaveFactory = (
  name: string,
  wanted: { revision: number; base?: string },
  agree?: string,
) => Promise<Edited>

/** What the form of a note says, and the file that it started from. */
export interface WrittenNote {
  title: string
  about: string[]
  from: string[]
  question: string
  options: string[]
  answer: string
  text: string
  base: string | null
}

export type SaveNote = (
  product: string,
  name: string,
  wanted: WrittenNote,
  agree?: string,
) => Promise<Edited>

/** Who makes a tool when somebody asks for one. */
export interface Maker {
  engine: string
  /** Missing if the engine uses the one that it always does. */
  model: string | null
}

/** Changing the tools of the Flab repository. Each `tool` is the name of a folder. */
export interface Edits {
  choices(): Promise<Choices>
  draft(tool: string): Promise<Draft>
  preview(tool: string, draft: Parts): Promise<Preview>
  /** What an agent made. Refused with 409 if there is nothing yet, or by now something else. */
  previewOf(tool: string, from: MadeIn): Promise<Preview>
  maker(): Promise<Maker>
  /** Answers with a plan, and does it if `agree` is from that plan. */
  edit(tool: string, edit: Edit, agree?: string): Promise<Edited>
  changes(tool: string): Promise<{ changes: ToolChange[]; uncommitted: boolean }>
  removed(): Promise<{ tools: string[]; blocked: string | null }>
}

/** One version of a shared thing. */
export interface RecordChange {
  revision: number
  at: string
  type: string
  by?: Asker
  /** Missing if it was removed. */
  data?: Record<string, unknown>
}

/** What an input of a panel shows, as its file says it. */
export type FileSource =
  | { from: 'follow'; panel: string; name: string }
  | { from: 'product' | 'repository' | 'none' }
  | { from: 'pin'; id: string; connection?: string }
  | { from: 'broken'; why: string }

export interface FilePanel {
  id: string
  /** The tool that a panel without code is. */
  own?: LocalTool
  /** Missing for one that can't be shown, and `mistake` says why. */
  tool?: string
  title?: string
  /** Its share of the room in its column. */
  height: number
  inputs: Record<string, FileSource>
  /** What the file sets of its tool's settings. */
  settings?: Record<string, string>
  mistake?: string
  /** It stays out while there is nothing to show. */
  hidden_when_empty?: boolean
  /** Stands for what its tool is given. */
  key: string
  /** The person said that the tool may start with that. */
  opened: boolean
  /** In a draft: it wasn’t there before, or not like this. */
  draft?: 'new' | 'changed'
  /** In a draft: the tool of the conversation in it, which isn’t one of yours yet. */
  shown?: { tool: string; revision: number }
  /** In a draft: the settings that it changes, before those of the person. */
  draft_settings?: Record<string, string>
}

/** What has one place in a column: a panel, tabs, or columns again. */
export type FilePlace =
  FilePanel | { tabs: FilePanel[]; height: number } | { columns: FileColumn[]; height: number }

export interface FileColumn {
  width?: number
  panels: FilePlace[]
}

/** A workspace that is a file of the Flab repository. */
export interface FileWorkspace {
  name: string
  title?: string
  note?: string
  /** One of the icons that a workspace can have. Without one, the first letter of the title. */
  icon?: string
  /** It was made in the page, and has no file yet. */
  made?: boolean
  /** Its name before a file with that name came. */
  moved_from?: string
  /** Each column fills up on its own, and the page scrolls. */
  flows?: boolean
  /** Like one page: a line between the panels, and no heading above them. */
  joined?: boolean
  /** The ids of panels in the order on a phone. Those that aren't named come after. */
  phone?: string[]
  columns: FileColumn[]
  /** What is wrong with the file as it is now. */
  problems: Problem[]
  /** Changes with what the file says, and only then. */
  revision: string
  /** Changes with what is connected to what. */
  wiring: string
  /** The person turned it off here. It has no panels then. */
  off?: boolean
  /** It has the name of one of Flab's own, and takes its place here. */
  used?: boolean
}

/** A workspace in the making. Nothing of it is yours before it is kept. See decision 0099. */
export interface DraftWorkspace {
  /** Nothing for a new one until it is kept. */
  name: string | null
  /** Goes up with every step, which each change has to name. */
  turn: number
  /** The turn that it is built on. */
  began: number
  /** The turn of what is yours in this workspace now. */
  seen: number
  /** The workspace changed outside of the draft since it began. */
  changed: boolean
  title: string | null
  icon: string | null
  note: string | null
  flows?: boolean
  joined?: boolean
  phone?: string[]
  columns: FileColumn[]
  taken_out: { id: string; tool?: string; title?: string }[]
  steps: DraftStep[]
  can_undo: boolean
  /** The last thing was “Undo”, so there is a way forward again. */
  can_redo: boolean
  /** The last “Keep”, while it can be taken back. `is_now` says that nothing is new since. */
  kept?: { turn: number; name: string; at: string; tools: string[]; is_now: boolean }
}

export interface DraftStep {
  turn: number
  by: 'agent' | 'person'
  /** `tool` is another version of a tool that is in it. */
  did: 'change' | 'tool' | 'arrange' | 'undo' | 'redo' | 'back' | 'kept' | 'taken_back'
  at: string
  /** The number of the entry of the conversation that it comes after. */
  after: number
  changes: DraftChange[]
}

interface Beside {
  panel: string
  title: string
}

export interface DraftChange {
  what: 'added' | 'changed' | 'moved' | 'removed'
  panel: string
  title: string
  tool?: string
  place?: {
    column: number
    columns: number
    left_of?: Beside
    right_of?: Beside
    above?: Beside
    below?: Beside
    tab?: boolean
  }
}

export interface KeptWorkspace {
  name: string
  /** The folders of the tools that were kept with it. */
  tools: string[]
  /** Missing if none of them had to be saved. */
  commit?: string
  turn: number
}

/** What the person arranged in a workspace, for themselves. */
export interface Yours {
  name: string
  /** Goes up with every change, which each one has to name. */
  turn: number
  /** The `revision` of what it was when they began. */
  base?: string
  /** Missing if they went back. */
  columns?: FileColumn[]
  phone?: string[]
  /** It is there, and can't be read. */
  unreadable?: boolean
  /** There is one before this. */
  before?: boolean
}

/** By panel, then by setting. */
export type PanelSettings = Record<string, Record<string, string>>

/** What you set for one panel. `null` goes back to what is shared. */
export interface SetSettings {
  panel: string
  values: Record<string, string | null>
}

/** One change of what is yours: to another arrangement, back to none, or back to the one before. */
export interface Arranging {
  seen: number
  to?: { base: string; columns: FileColumn[]; phone?: string[] }
  /** The ids of panels in it whose tools the person had opened. */
  opened?: string[]
  undo?: boolean
  /** Panels without code that the person made for it, by id, each as a file writes it. */
  own?: Record<string, Record<string, unknown>>
}

/** A workspace that the person makes: empty, or with what another one has. */
export interface NewWorkspace {
  title: string
  icon?: string
  /** The name of its file and its address. Made from the title without it. */
  name?: string
  /** The one that this is a copy of. */
  from?: string
  flows?: boolean
  joined?: boolean
  to?: { base: string; columns: FileColumn[]; phone?: string[] }
  opened?: string[]
  /** One of the examples that Flab brings, to begin from. */
  example?: string
}

/** A panel that was made with the form, to go into a workspace. */
export interface MadePanel {
  /** Of its folder, or of its `id`. */
  name: string
  /** As a file of a workspace writes it. Missing for one that is a tool in `tools/`. */
  entry?: Record<string, unknown>
  /** Each input with its kind. */
  inputs: Record<string, string>
  selects: Record<string, string>
  /** It needs room, as its `extension.yaml` says. */
  wide?: boolean
  /** On top of the widest column, instead of where the person pressed or at the right edge. */
  first?: boolean
}

/** The order of the workspaces and which are hidden, which are the person's. */
export interface WorkspaceOrder {
  /** Goes up with every change, which each one has to name. */
  turn: number
  order: string[]
  hidden: string[]
}

export interface LocalWorkspaces {
  /** Missing with sample data. */
  yours?: Yours[]
  /** What you set for panels, by workspace, panel and setting. */
  settings?: Record<string, PanelSettings>
  workspaces: FileWorkspace[]
  /** Missing with sample data. */
  order?: WorkspaceOrder
  /** Those that the person made and removed. */
  removed?: { name: string; title: string }[]
  /** Files that are no workspace. */
  refused: { name: string; problems: Problem[] }[]
  problems: Problem[]
}

export interface LocalTools {
  /** Flab runs with `--safe`, so none of the person's are loaded. */
  safe?: boolean
  /** Where a new one goes. Missing if Flab doesn't know the Flab repository. */
  folder: string | null
  tools: LocalTool[]
  /** What all of them add. */
  kinds: AddedKind[]
  actions: AddedAction[]
  /** What isn't about one of them. */
  problems: Problem[]
}

/** A place in the code of a tool. */
export interface Place {
  file: string
  line: number
}

export interface Listener {
  changed(event: string, ref: Ref): void
  /** Anything may have changed. */
  reset(): void
  connection(now: Connection): void
}

/** `more`: there is more right now. `working`: more can come at any moment. */
export interface News {
  parts: EntryPart[]
  more: boolean
  end: string
  working: boolean
}

/** What the person did with a conversation. `seen` is its `mark` as they saw it. */
export interface Attended {
  /** Anything after it is new. */
  done?: { seen: number }
  /** Put off until a moment, or until something new happens, whichever is first. */
  later?: { seen: number; until?: string }
  /** Since when. */
  pinned?: string
}

/** One of them, as the page writes it. `null` takes it back. */
export type Fact =
  | { done: { seen: number } | null }
  | { later: { seen: number; until?: string } | null }
  | { pinned: boolean }

/** What the person did with each conversation. Only Flab's own page reads and writes it. */
export interface Attention {
  read(): Promise<Record<string, Attended>>
  /** Gives back all that is known about this one from now on. */
  attend(id: string, fact: Fact): Promise<Attended>
}

export interface Attending extends Attention {
  /** When each was on the screen, and which are there now. */
  looked(): Promise<Looked>
  /** Marks it as not read, until the person opens it again. */
  unread(id: string): void
  /** Tells that any of this may be different, until the returned function is called. */
  onChange(tell: () => void): () => void
}

/** `id` names the one page that holds it. `refused` is why it can't be shown in Flab. */
export type LocalPage =
  { id: string; refused?: undefined } | { id?: undefined; refused: 'flab' | 'silent' | 'framing' }

/*
 * From a conversation to a pull request, which the page's `talk/outward.svelte.ts` uses. All of it is
 * only for Flab's own page: no tool gets any of it. Each is under `/api/conversations/{id}/repository`, and refused with
 * `{"error": "..."}`, with 409 when something changed since the look: look again then.
 *
 *   GET  ''              → { steps: GitStep[] }, without asking anybody
 *   POST /look           { branch?, only_here? }                    → GitLook
 *   POST /commit         { branch, files, message, seen }           → GitStep
 *   POST /push           { branch, seen }                           → GitStep
 *   POST /pull-request   { branch, title, body, draft, seen }       → GitStep
 *   POST /checks         { press }                                  → PullRequestChecks
 *   POST /send           { items, text, key }                       → the conversation
 */

/** A file that differs. */
export interface GitFile {
  /** From the top of the repository. */
  path: string
  change: 'added' | 'changed' | 'removed'
  /** Its name is one of those that usually hold a secret. */
  private?: boolean
}

/**
 * Everything that a press would do, and why one can't be pressed. With `only_here`, neither the
 * remote nor GitHub was asked: `outgoing`, `behind` and `pull_request` say nothing then, and only a
 * commit can be pressed.
 */
export interface GitLook {
  /** The person’s repository on this computer. */
  folder: string
  /** `copy`: the files are those of the private copy. `folder`: the checkout itself. */
  place: 'copy' | 'folder'
  /** Where a commit goes and what a push sends. Another one can be named in the next look. */
  branch: string
  /** The branch that the checkout is on, in `folder`. */
  current?: string
  new_branch: boolean
  /** The branch has commits from a private copy that the person's checkout hasn't. */
  bring?: boolean
  /** The remote’s default branch, which a pull request goes into. Flab never pushes to it. */
  base?: string
  remote?: {
    name: string
    /** Without who signs in there. */
    address: string
    /** `owner/name`. Missing for another Git host, where Flab opens no pull request. */
    github?: string
    /** The settings send a push to `address`, which isn’t the repository in `github`. */
    pushes_elsewhere?: boolean
    /** It has no branch, so the first one that is pushed becomes its default. */
    is_empty?: boolean
  }
  remote_problem?: string
  /** Not committed yet. Choose among these. */
  files: GitFile[]
  more_files: number
  /** What a push would send. `commits` has the newest first, at most 50. */
  outgoing: { count: number; commits: { commit: string; title: string }[]; files: GitFile[] }
  /** The remote’s branch has commits that this one hasn’t, so it will refuse a push. */
  behind: boolean
  pull_request?: PullRequestAbout
  pull_request_problem?: string
  /** To begin the commit message and the title of a pull request with. */
  title: string
  /** Who the commit would be from. */
  identity?: string
  signs: boolean
  /**
   * They run at the press. `of_the_work`: a file of the folder that the agent worked in. `setting`:
   * it stands in the settings of Git under this name.
   */
  hooks: { name: string; setting?: string; of_the_work: boolean }[]
  /** Settings of the repository whose program takes part, such as `core.sshcommand`. */
  programs?: string[]
  /** Change when one of them, or its file, does. */
  program_hashes?: string[]
  /** Why each can’t be pressed. Missing where it can. */
  no_commit?: string
  no_push?: string
  no_pull_request?: string
  /** Send the one of the step back with its press. */
  seen: { commit: string; push: string; pull_request: string }
  steps: GitStep[]
}

export interface PullRequestAbout {
  number: number
  url: string
  title: string
  state: 'open' | 'closed' | 'merged'
  draft: boolean
}

/** One press and what came of it. It is kept with the conversation. */
export interface GitStep {
  id: string
  kind: 'commit' | 'push' | 'pull_request'
  at: string
  by: Asker
  branch: string
  remote?: string
  address?: string
  files?: string[]
  /** `interrupted`: Flab stopped meanwhile. Look what happened. It is never tried again by itself. */
  state: 'running' | 'done' | 'failed' | 'interrupted'
  commit?: string
  ended?: string
  /** What Git, the hooks, the remote or `gh` answered. Others wrote parts of it. */
  said?: string
  /** The pull request, or the address at which another host says that one opens it. */
  url?: string
}

export interface PullRequestChecks {
  /** Missing if the branch has none. */
  pull_request?: PullRequestAbout
  checks: {
    id: string
    name: string
    state: 'passed' | 'failed' | 'pending' | 'skipped'
    url?: string
    /** The last lines of one that failed. A stranger’s text. */
    log?: string
  }[]
  /** The newest last, at most 30. `body` is a stranger’s text: never HTML. */
  comments: {
    id: string
    author: string
    body: string
    path?: string
    line?: number
    url?: string
  }[]
  more_comments: number
  read_at?: string
  /**
   * While the conversation is open, ask again with `press: false` after so many seconds. Missing
   * once only a press reads.
   */
  again_after?: number
  problem?: string
}

/** Where the data comes from: the core in `core.ts`, or the sample data in `fixtures.ts`. */
export interface Source {
  /** `onlyOfRuns`: evidence of anything else is refused, as if it weren't there. */
  read(ref: Ref, offset?: number, onlyOfRuns?: boolean): Promise<unknown>
  /**
   * Everything of a kind, or what belongs to `of`. `flab/action` is what was asked for, and
   * `flab/kind` how many things there are of each kind that a tool added.
   */
  list(kind: string, of: Ref | null): Promise<unknown[]>
  /** What was said and done in something that grows. Others are refused. */
  entries(ref: Ref, which: WhichEntries & { before?: number | undefined }): Promise<Entries>
  /** The bytes of a picture that a message of this conversation names. */
  picture(ref: Ref, id: string): Promise<PictureData>
  /**
   * Whether the page at this address on this computer can be shown here. Only after a press of the
   * person. Missing with sample data. The agent of `conversation`, which it is beside, may look at
   * it too.
   */
  localPage?(address: string, conversation?: string): Promise<LocalPage>
  /** What a turn of this conversation changed in the files, or without a turn all of it. */
  changes(ref: Ref, turn?: number): Promise<Changes>
  /** What came after an earlier answer. */
  news(ref: Ref, followed: Followed, signal: AbortSignal): Promise<News>
  /** Answers a question about many things of one kind. */
  query(query: Query): Promise<QueryAnswer>
  dayFile(): Promise<DayFile>
  act(
    requestedBy: string | null,
    action: string,
    target: Ref,
    values?: ActionValues,
    /** A person was asked, and agreed to exactly this. */
    agreed?: boolean,
  ): Promise<ActionResult | ActionAsks>
  write(tool: string, write: Write): Promise<WriteResult>
  publish(tool: string, event: NewEvent): Promise<void>
  /** Those after one, the oldest first. `null` is before the first. Without it, only the last one. */
  published(after?: string | null): Promise<Events>
  /** The last ones of one name. */
  events(name: string): Promise<Published[]>
  /** What a tool stored for itself, as JSON. */
  load(tool: string, key: string): Promise<string | null>
  save(tool: string, key: string, json: string): Promise<void>
  start(run: NewRun): Promise<Started>
  /** The notes that a run would get, before it starts. */
  runNotes(wish: NotesWish): Promise<NotesBefore>
  look(look: NewLook, signal: AbortSignal): Promise<BranchLook>
  /** Finds the date in what a person wrote, for where they are. Changes nothing. */
  readLine(line: string): Promise<Understood>
  makeWork(work: NewWork): Promise<Made>
  /** The notes of a goal, with their last versions before `before`. */
  notes(work: Ref, before?: number): Promise<Notes>
  /** The whole new text of the notes. Only Flab's own page can say that. */
  changeNotes(id: string, text: string, revision: number): Promise<Noted>
  /** Whether the conversations on this goal may change them. The same. */
  allowNotes(id: string, allow: boolean): Promise<Noted>
  /** All links of a work item, as they are from now on. Only Flab's own page can say that. */
  setLinks(id: string, revision: number, links: Link[]): Promise<Made>
  /** The notes of products on a work item, all of them. Only Flab's own page can say that. */
  setProductNotes(id: string, revision: number, notes: string[]): Promise<Made>
  commands: Commands
  /** Missing where nothing lasts, such as with made-up data. */
  links?: Links | undefined
  /** What a person does in a conversation. No tool gets to it. */
  talks: Talks
  /** Missing with sample data. */
  attention?: Attention
  /**
   * These conversations, and no others, are what the person looks at on this page now. Missing with
   * sample data.
   */
  looksAt?(page: string, conversations: string[]): Promise<unknown>
  tools(): Promise<LocalTools>
  workspaces(): Promise<LocalWorkspaces>
  /** The person pressed “Open it”. Missing for the sample data. */
  openInWorkspace?: (workspace: string, key: string) => Promise<void>
  /** Whether the file with the name of one of Flab's own takes its place here. */
  useWorkspace?: (workspace: string, use: boolean) => Promise<void>
  /** Keeps what is yours in a workspace. */
  arrange?: (workspace: string, change: Arranging) => Promise<void>
  /** Makes a workspace of your own, and says its name. Missing for the sample data. */
  newWorkspace?: (wanted: NewWorkspace) => Promise<string>
  /** Changes the order and which are hidden. */
  orderWorkspaces?: (change: { seen: number; order: string[]; hidden: string[] }) => Promise<void>
  /** Removes one that you made and that has no file, or brings it back. */
  removeWorkspace?: (workspace: string, back: boolean) => Promise<void>
  /** Sets your settings of a panel. */
  setSettings?: (workspace: string, wanted: SetSettings) => Promise<void>
  /** Missing for the sample data. */
  workspaceFiles?: WorkspaceFiles
  /** Missing for the sample data, like the next three. */
  agentBlocks?: AgentBlocks
  /** Missing with sample data. */
  endOfDay?: OwnDay
  saveFactory?: SaveFactory
  saveNote?: SaveNote
  /** "Still right": commits that a note is right with the files as they are now. */
  confirmNote?: (product: string, name: string, base: string) => Promise<void>
  edits?: Edits
  /** The same. */
  connections?: Connections
  /** Setup, which only Flab's own page can ask. Missing with sample data. */
  ready?: Ready
  /** Extensions of others, which only Flab's own page can ask about. Missing with sample data. */
  added?: Added
  /** "Share", which only Flab's own page can ask for. Missing with sample data. */
  share?: Sharing
  /** Every version of a shared thing or change of a work item, the oldest first. */
  history(ref: Ref): Promise<RecordChange[] | WorkChange[]>
  /** The line of the source that an error comes from. The places are as in its stack. */
  where(tool: string, version: string, places: string[]): Promise<Place | null>
  /** Tells what changes from now on, until the returned function is called. */
  follow(listener: Listener): () => void
}

export interface RunMore {
  /** The version of a preview, for a tool that isn't saved yet. */
  preview?: string
  /** Gets what the command prints as it prints it. The next piece waits for the promise. */
  onText?: ((text: string) => Promise<void>) | undefined
}

/** The commands of tools. Each one belongs to the tool that names it. */
export interface Commands {
  /** Runs one, or gives back what to ask the person first. The signal ends it. */
  run(
    tool: string,
    command: string,
    values: ActionValues,
    signal: AbortSignal,
    more?: RunMore,
  ): Promise<CommandResult | { result: 'asks'; question: CommandQuestion }>
  /** The person said yes to exactly this. It's refused if the command is another one by now. */
  allow(tool: string, question: CommandQuestion, preview?: string): Promise<ActionResult>
  /** Takes the yes back, for all commands of the tool, or of what the maker of this preview makes. */
  withdraw(tool: string, command: string, preview?: string): Promise<ActionResult>
}

/** The servers that a tool may open pages of when somebody presses something in it. */
export interface Links {
  /** `server` is the origin of an address. Only for a yes of the person. */
  allow(tool: string, server: string): Promise<ActionResult>
  /** Asks again before a page of any server. */
  withdraw(tool: string): Promise<ActionResult>
}

/** Which file the person's daily one is. Only the shell knows it, and never tells a tool. */
export interface DayFile {
  date: string
  state: Day['state']
  /** Where to write the setting. */
  settings: string
  path?: string
  /** Where the file really is, if a link leads there. */
  leads_to?: string
  problem?: string
}

/** Whether agents are told about `flab` blocks. Only a person on this page can change it. */
export interface AgentBlocks {
  read(): Promise<{
    tell: boolean
    /** After how long an engine ends that nobody uses. `null` if it doesn't. */
    idle_minutes: number | null
    /** What to copy for an agent elsewhere. */
    instruction: string
  }>
  tell(on: boolean): Promise<void>
}

/** Where your own end of the day works, as for a new conversation. */
export type OwnPlace = 'copy' | 'folder' | 'empty'

export type Weekday = 'mon' | 'tue' | 'wed' | 'thu' | 'fri' | 'sat' | 'sun'

/** When it starts by itself. */
export interface OwnTime {
  /** Such as `17:30`. */
  at: string
  days: Weekday[]
  /** Such as `Europe/Madrid`. */
  timezone: string
}

/** What the person set for the button of the end of the day. */
export interface SetOwn {
  message: string
  engine: string
  product?: string
  place: OwnPlace
  repository?: string
  /** The ignored files and what the repository starts by itself, as the form showed them. */
  included: string[]
  starts: RepositoryStart[]
  /** Without it, nothing starts by itself. */
  time?: OwnTime
}

/** How far today's eod is. See `Finish` in the core. */
export interface EodFinish {
  conversation: Ref
  state: 'working' | 'asking' | 'answered' | 'done' | 'failed'
  at: string
  asks?: string[]
  why?: string
  /** Other runs and conversations that work on this computer. */
  others: number
}

/** See `EndOfDay` in the core. */
export interface EndOfDay {
  own?: SetOwn & { set_at: string }
  /** Why the file can't be used. */
  problem?: string
  /** What the next press names, so that two of them start one. */
  press: number
  last?: {
    at: string
    by?: Asker
    conversation?: Ref
    why?: string
    /** Its time came, and nothing was tried. */
    skipped?: boolean
  }
  /** When it starts next by itself. */
  next?: string
  starts_changed?: boolean
  /** A name after a `/` that the engine didn't list the last time. */
  unlisted?: string
  today?: EodFinish
  /** The last day on which something was done in Flab, if it ended without eod. */
  missed?: string
  /** A start of today that came to nothing. */
  refused?: NonNullable<EndOfDay['last']>
  /** Today's time had passed when it was saved. */
  passed?: string
  last_mode?: { mode: string; name?: string; asks?: string }
}

/** Only Flab's own page can use this. */
export interface OwnDay {
  read(): Promise<EndOfDay>
  /** `null` if Flab doesn't know what the engine lists there. */
  commands(engine: string, product: string, place: OwnPlace): Promise<string[] | null>
  set(own: SetOwn): Promise<void>
  remove(): Promise<void>
  /** Gives the conversation. It says why if there is none. */
  start(press: number, setAt: string): Promise<Ref>
  /** Takes away the line about a day that ended without eod. */
  dismiss(day: string): Promise<void>
  /** Takes a start that came to nothing out of "Needs you". */
  dismissStart(): Promise<void>
}

/** Someone who reads, and is told once when something of that has changed. */
export interface Reader {
  read(ref: Ref, offset?: number): Promise<unknown>
  list(kind: string, of: Ref | null): Promise<unknown[]>
  history(work: Ref): Promise<WorkChange[]>
  notes(work: Ref, before?: number): Promise<Notes>
  query(query: Query): Promise<QueryAnswer>
  /** About the file itself. A tool reads `flab/day`. */
  dayFile(): Promise<DayFile>
  tools(): Promise<LocalTools>
  workspaces(): Promise<LocalWorkspaces>
  close(): void
}

/** What the shell needs. `data.ts` makes it from a source. */
export interface FlabApi {
  /**
   * `changed` runs at most once, when something that was read has another content now. After that,
   * read again with a new reader.
   *
   * `isSeen` says whether whoever reads is on the screen. Without it, it always is. What only tools
   * read waits behind nothing but other tools, and nothing of Flab's waits behind it.
   *
   * `reads` says who reads: a tool, with the kinds that it may read, or Flab itself, which may read all.
   */
  reader(reads: 'flab' | string[], changed: () => void, isSeen?: () => boolean): Reader
  /**
   * This conversation came onto the screen of the person, or left it. Flab keeps when, for "Since
   * you looked" and for what is new, and sends no notification for one that somebody looks at.
   */
  sawConversation(id: string, isOn: boolean): void
  /** Only for Flab's own page, and never for a tool. Missing with sample data and in a preview. */
  attention?: Attending | undefined
  act: Source['act']
  start: Source['start']
  /** Fetches a branch from elsewhere. Runs nothing of it. Aborting the signal stops it. */
  look: Source['look']
  runNotes: Source['runNotes']
  readLine: Source['readLine']
  makeWork: Source['makeWork']
  setLinks: Source['setLinks']
  setProductNotes: Source['setProductNotes']
  changeNotes: Source['changeNotes']
  allowNotes: Source['allowNotes']
  agentBlocks?: Source['agentBlocks']
  endOfDay?: Source['endOfDay']
  openInWorkspace?: Source['openInWorkspace']
  useWorkspace?: Source['useWorkspace']
  arrange?: Source['arrange']
  newWorkspace?: Source['newWorkspace']
  orderWorkspaces?: Source['orderWorkspaces']
  removeWorkspace?: Source['removeWorkspace']
  setSettings?: Source['setSettings']
  workspaceFiles?: Source['workspaceFiles']
  commands: Commands
  /** Missing where nothing lasts, such as with made-up data. */
  links?: Links | undefined
  talks: Talks
  saveFactory: Source['saveFactory']
  saveNote: Source['saveNote']
  confirmNote: Source['confirmNote']
  edits: Source['edits']
  connections: Source['connections']
  ready?: Source['ready']
  added?: Source['added']
  share?: Source['share']
  /** Makes Flab ask the connections while somebody looks. */
  looking: Looking | undefined
  history: Source['history']
  where: Source['where']
  write: Source['write']
  publish: Source['publish']
  events: Source['events']
  entries(ref: Ref, which: Parameters<Source['entries']>[1], signal?: AbortSignal): Promise<Entries>
  picture: Source['picture']
  localPage?: Source['localPage']
  changes: Source['changes']
  /**
   * Gives everything that comes after an earlier answer, one after the other: the next parts wait
   * for the promise. Ends when the signal aborts.
   */
  follow(
    ref: Ref,
    followed: Followed,
    signal: AbortSignal,
    onParts: (parts: EntryPart[]) => Promise<void>,
  ): Promise<void>
  /** Calls `hear` for each event with one of these names, until the returned function is called. */
  listen(names: string[], hear: (event: Published) => void): () => void
  /** Runs now and whenever it changes. */
  onConnection(show: (now: Connection) => void): () => void
  /** Looks again at what Flab sends no events for, such as products. */
  lookAgain(): void
  load: Source['load']
  save: Source['save']
}

/** Flab didn't answer, so nobody knows. Not the same as an answer that says no. */
export class NoReply extends Error {
  constructor(message = 'Flab doesn’t answer. Start it again with flab.') {
    super(message)
  }
  override toString() {
    return this.message
  }
}

/** Flab answered and said no. The message is for people. */
export class Refusal extends Error {
  status: number
  /** Of what was refused because it changed: the revision that it is at, where Flab says it. */
  revision: number | undefined
  /** The one that an earlier request with the same key made, with other choices. */
  conversation: string | undefined
  constructor(status: number, message: string, revision?: number, conversation?: string) {
    super(message)
    this.status = status
    this.revision = revision
    this.conversation = conversation
  }
  override toString() {
    return this.message
  }
}

/** The core's messages begin with a small letter, because its commands put words before them. */
export const sentence = (text: string) => {
  const full = text.charAt(0).toUpperCase() + text.slice(1)
  return /[.!?}]$/.test(full) ? full : `${full}.`
}
