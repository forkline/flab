<script lang="ts">
import type {
  ActionResult,
  AddedActionResult,
  ConnectionAgents,
  Conversation,
  ConversationSummary,
  Day,
  Factory,
  Product,
  ProductNote,
  Ref,
  Run,
  RunSummary,
  SharedRecord,
  Ticket,
  Work,
} from '@forkline/flab-tool'
import { isPullRequest } from '@forkline/flab-tool'
import { hostBehindName } from '@forkline/flab-tool/address'
import type {
  ActionValues,
  Manifest,
  Theme,
} from '@forkline/flab-tool/protocol'
import { applyTheme } from '@forkline/flab-tool/theme'
import { readWhen } from '@forkline/flab-tool/when'
import { setContext, tick, untrack } from 'svelte'
import { MediaQuery, SvelteMap, SvelteSet } from 'svelte/reactivity'
import AboutRepository from './AboutRepository.svelte'
import AddedWaiting from './AddedWaiting.svelte'
import Ask, { type Asking } from './Ask.svelte'
import AskCommand from './AskCommand.svelte'
import AttachedNotes from './AttachedNotes.svelte'
import { Adding } from './added.svelte.ts'
import {
  type ActionAsks,
  type AddedAction,
  type Arranging,
  type EndOfDay,
  type FilePanel,
  type FileWorkspace,
  type FlabApi,
  type LocalWorkspaces,
  type MadePanel,
  Refusal,
  type WorkspaceOrder,
  type Yours,
} from './api.ts'
import { inApp } from './app.ts'
import { arrangedLayout, forCore, inWords } from './arranged.ts'
import { Arranger } from './arranging.svelte.ts'
import { Board, type ForNow, type Opened, type Tool } from './board.svelte.ts'
import CheckHere from './CheckHere.svelte'
import Commands from './Commands.svelte'
import type { Command } from './commands.ts'
import DayEndBand from './DayEndBand.svelte'
import DayEndForm from './DayEndForm.svelte'
import DayEndRun from './DayEndRun.svelte'
import { elsewhere } from './elsewhere.svelte.ts'
import { eodChanges } from './eod.svelte.ts'
import FactorySave from './FactorySave.svelte'
import FirstSteps from './FirstSteps.svelte'
import { frameIn, withKeyboard } from './frames.ts'
import { watchHands } from './hands.ts'
import { type Consent, type Hold, notCheckedHere, outOfReach, valuesOf, type Would } from './host.ts'
import Icon from './Icon.svelte'
import { chosenKeys } from './keys.svelte.ts'
import { shortcut } from './keys.ts'
import LinksForm, { type LinkWords } from './LinksForm.svelte'
import { latePanels } from './late-automations.svelte.ts'
import { add, addInSight, panelsIn, type Spot } from './layout.ts'
import { isOnTheWay } from './leaving.ts'
import { isLocal } from './local-page.ts'
import { placeOfMade } from './made-in-talk.ts'
import { makes } from './making-place.ts'
import Navigation from './Navigation.svelte'
import NewWork from './NewWork.svelte'
import NewWorkspace from './NewWorkspace.svelte'
import NoFactory from './NoFactory.svelte'
import NoProduct from './NoProduct.svelte'
import NoteForm from './NoteForm.svelte'
import NotesForm from './NotesForm.svelte'
import Notices from './Notices.svelte'
import { type NoteWish, noteForm, writeNote } from './notes.svelte.ts'
import { openedFolder, readFolder, type Wanted } from './opened-folder.svelte.ts'
import PanelMenu, { type Act, type Thing } from './PanelMenu.svelte'
import { newPanelPlace, panelFrom, seedPanel } from './panel-seed.ts'
import type { OnPage } from './point/spot.ts'
import { openWindow } from './press.ts'
import { isActivated } from './preview-keyboard.ts'
import { requestIn } from './rights.ts'
import Said from './Said.svelte'
import type { Services } from './Slot.svelte'
import StartRun, { nothingUnstarted } from './StartRun.svelte'
import SettingsPage from './settings/SettingsPage.svelte'
import {
  chosenTheme,
  navigation,
  navigationChoices,
  themeChoices,
  theme as themeSetting,
} from './settings.svelte.ts'
import { ReadyNow } from './setup/now.svelte.ts'
import SetupPage from './setup/SetupPage.svelte'
import { toDos } from './setup/todos.ts'
import { type Adds, actionsOn, isSameRef, rowOf, titleOfKind } from './shared.ts'
import ThingView from './ThingView.svelte'
import ToolsRoom from './ToolsRoom.svelte'
import { addressOf, talkAt } from './talk/address.ts'
import { Drafts, mostCards, mostComments } from './talk/drafts.svelte.ts'
import Finder from './talk/Finder.svelte'
import { createGoalCards } from './talk/goal.ts'
import { bringTo } from './talk/keyboard.ts'
import { LeftBehind, notSentOf } from './talk/left-behind.svelte.ts'
import { createNotesCard } from './talk/notes-card.svelte.ts'
import { Pictures } from './talk/pictures.svelte.ts'
import { SET_UP, type SetUp } from './talk/set-up.ts'
import type { Talked } from './talk/source.ts'
import { draftOf, isThere } from './talk/there.ts'
import { loadTheme } from './themes.ts'
import { act as askFlab } from './tool-commands.svelte.ts'
import { folderOf, isAdded, nameIn } from './tools.ts'
import { keepUnsent, unsent } from './unsent.ts'
import { exactly, named, quoted, visibly } from './visibly.ts'
import Where from './Where.svelte'
import WorkspaceFile from './WorkspaceFile.svelte'
import Workspaces from './Workspaces.svelte'
import WorkspaceView from './WorkspaceView.svelte'
import { connectionOf, watched } from './watched.svelte.ts'
import { isSameAddress, partsOf, placeOf, type Repository } from './where.ts'
import {
  icons,
  isFlabs,
  workspaces as ownWorkspaces,
  type Workspace,
  type WorkspaceId,
} from './workspaces.ts'

interface Props {
  /** The ones that come with Flab. */
  tools: Manifest[]
  api: FlabApi
  firstTheme: Theme
  /** Whether the data is made up. */
  sample?: boolean
}

const { tools: own, api, firstTheme, sample = false }: Props = $props()

// Theme: loaded with its typefaces, then given to this page and to every open tool.

let theme = $state.raw(untrack(() => firstTheme))

$effect(watchHands)

$effect(() => {
  let outdated = false
  void loadTheme(chosenTheme()).then((loaded) => {
    if (!outdated) theme = loaded
  })
  return () => {
    outdated = true
  }
})

$effect(() => applyTheme(theme))

// Workspaces: the address says which one is open. The others stay as you left them.

/** Such as `#tools/history/pods`. What comes after the workspace is for the workspace. */
const placeInAddress = () => location.hash.slice(1).split('/')
/** Connections were a page of Tools, and are a part of Settings now. Links to them still lead there. */
function followOldAddress() {
  const now = location.hash.replace(/^#tools\/connect(?=\/|$)/, '#settings/connections')
  if (now !== location.hash) history.replaceState(history.state, '', now)
}
followOldAddress()
/** One from a file is only known once Flab has said which there are. */
/** With no place in the address, Flab opens on the first one, as it was the last time. */
const findWorkspace = () => {
  const first = placeInAddress()[0]
  // Setup was called "Get ready", and its old address leads there.
  if (first === 'ready') return 'setup'
  return first || localStorage.getItem('opens-on') || 'today'
}
/** Setup and Settings are pages of their own, and their address can name a part. */
const isPage = (id: string) => id === 'setup' || id === 'settings'
/**
 * The part of Setup or Settings that the address names, and the folder of a product to add in
 * `#setup/add-product/<folder>`. Anybody can write an address, so the folder is only ever put into
 * its field: nothing reads it before the person presses.
 */
function partInAddress() {
  const [, name = '', ...rest] = placeInAddress()
  return { name, folder: readFolder(rest.join('/')), path: decoded([name, ...rest]) }
}

function decoded(path: string[]) {
  try {
    return path.filter(Boolean).map(decodeURIComponent)
  } catch {
    return ['unknown']
  }
}
const openedAt = location.hash
/** The pages that read the rest of their address themselves. In all others it names a conversation. */
const readsItself = (id: string) => isPage(id) || id === 'tools' || id === 'repository'
/** In the history of the browser: the conversation was closed, or there was none yet. */
const noneOpen = { conversation: 'none' }
/**
 * The conversation that the address names, or `null` for none. Nothing if it only names the workspace,
 * which is then as you left it.
 */
function talkInAddress(): Ref | null | 'nowhere' | undefined {
  const [, ...rest] = placeInAddress()
  if (readsItself(findWorkspace())) return
  if (rest.length > 0) return talkAt(decoded(rest)) ?? 'nowhere'
  return history.state?.conversation === noneOpen.conversation ? null : undefined
}
let current = $state<WorkspaceId>(findWorkspace())
const visited = $state<WorkspaceId[]>([findWorkspace()])
/** Where the Tools workspace is. It stays there while you look at another one. */
let toolsPath = $state.raw<string[]>(pathInTools())
/** The part that the address of Setup or Settings names. Another `turn` leads there again. */
let inPart = $state.raw({ ...partInAddress(), turn: 0 })

function pathInTools() {
  const [, ...rest] = findWorkspace() === 'tools' ? placeInAddress() : []
  return decoded(rest)
}

interface Room {
  workspace: Workspace
  board: Board
}
let rooms = $state.raw<Room[]>(
  untrack(() =>
    ownWorkspaces.map((workspace) => {
      const wanted = workspace.tools.flatMap((name) => own.find((tool) => tool.name === name) ?? [])
      const board = new Board(wanted)
      if (workspace.layout) board.apply(workspace.layout, own, { flab: true })
      return { workspace, board }
    }),
  ),
)
const workspaces = $derived(rooms.map(({ workspace }) => workspace))
/** Missing where nothing can be kept, such as with sample data. */
const arranger = untrack(() => {
  const arrange = api.arrange
  return arrange && new Arranger(arrange, retake, (text) => (said = text))
})
// While somebody arranges, no panel comes by itself.
untrack(() =>
  latePanels(api, () =>
    arranger?.on ? undefined : rooms.find(({ workspace }) => workspace.id === current)?.board,
  ),
)
/**
 * Which conversation was open in this tab, so that a reload shows it again. One elsewhere is kept
 * with its connection, so that it never comes back as one of this computer.
 */
const placeOfTalk = 'conversation'
const work = untrack(() => rooms).find(({ workspace }) => workspace.id === 'work')?.board
/** The panel with the one that was open. On a phone, it is the one to show first. */
let restored = $state<number>()
/** What the address names and isn't shown yet: Flab may not have listed the workspace so far. */
let toOpen = $state.raw<Ref | null | 'nowhere' | undefined>(talkInAddress() ?? undefined)
{
  const [slot, id] = [work?.talking(), sessionStorage.getItem(placeOfTalk)]
  const named = untrack(() => (current === 'work' && toOpen !== 'nowhere' ? toOpen : undefined))
  if (slot && named) {
    work?.setTalk(slot, named)
    restored = slot.id
  } else if (slot && id) {
    // All of the id of the service, which may have spaces.
    const [, connection = 'local', there = id] = /^there (\S+) (.*)$/s.exec(id) ?? []
    work?.setTalk(slot, { connection: connection ?? '', kind: 'flab/conversation', id: there ?? '' })
    restored = slot.id
  }
}
$effect(() => {
  const slot = work?.talking()
  const ref = slot && work?.talk(slot)
  const id = ref && (isThere(ref) ? draftOf(ref) : ref.id)
  if (id) sessionStorage.setItem(placeOfTalk, id)
  else sessionStorage.removeItem(placeOfTalk)
})
// A map, because a name from a file can be one of an object's own, such as `constructor`.
const views = new SvelteMap<WorkspaceId, WorkspaceView>()
$effect(() => {
  const view = views.get('work')
  if (restored === undefined || !view) return
  view.show(restored)
  restored = undefined
})
let main = $state<HTMLElement>()

/** The repository that the address names, on the page of one. */
function addressed() {
  const [id, address = ''] = placeInAddress()
  try {
    return id === 'repository' ? decodeURIComponent(address) : ''
  } catch {
    return address
  }
}
let inAddress = $state(addressed())
/** Where the person was before they looked at a repository. */
let cameFrom: WorkspaceId = 'work'

function onhashchange() {
  followOldAddress()
  if (current !== findWorkspace()) said = undefined
  if (findWorkspace() === 'repository' && current !== 'repository') cameFrom = current
  inAddress = addressed()
  current = findWorkspace()
  if (current === 'tools') toolsPath = pathInTools()
  if (isPage(current)) inPart = { ...partInAddress(), turn: inPart.turn + 1 }
  if (!visited.includes(current)) visited.push(current)
  address = location.hash.slice(1)
  toOpen = talkInAddress()
  if (toOpen === undefined) void keepTalk()
}

// The conversation in the address

/** What the address is, for the link to the workspace that is open. */
let address = $state(location.hash.slice(1))
function writeAddress(path: string, state: unknown, isNew = false) {
  // The browser has another address by now, and says so a moment later. That one counts.
  if (location.hash.slice(1) !== address) return
  try {
    history[isNew ? 'pushState' : 'replaceState'](state, '', `#${path}`)
  } catch {
    // WebKit takes only so many in a short time. What is shown is right all the same.
  }
  address = location.hash.slice(1)
}

const roomHere = () =>
  readsItself(current) ? undefined : rooms.find(({ workspace }) => workspace.id === current)
const isSameTalk = (a: unknown, b: Ref | null | undefined) =>
  a === b || (!!a && !!b && typeof a === 'object' && isSameRef(a as Ref, b))

let lastInTool = -Infinity
/** A tool can choose again and again, so only right after a press, and once a second at most. */
function isStepInTool() {
  const now = performance.now()
  if (!navigator.userActivation?.isActive || now - lastInTool < 1_000) return false
  lastInTool = now
  return true
}

/**
 * Keeps in the address what is shown. What the person chose is a step that the browser goes back
 * from. All else takes the place of what was there, so no tool can fill the way back. A tool can also
 * select an id that it made up, so one is only written once Flab has read that conversation. Until
 * then, the address says the workspace.
 */
async function keepTalk(isStep: () => boolean = () => false) {
  const room = roomHere()
  // While Flab looks for where it opens, there is no address yet.
  if (!room || toOpen !== undefined || (!landed && !location.hash)) return
  const talkNow = () => {
    const slot = room.board.talking()
    return slot && room.board.talk(slot)
  }
  const [named, shown] = [talkInAddress(), talkNow()]
  if (isSameTalk(named, shown)) return
  if (named !== undefined || shown === null)
    writeAddress(current, shown === null ? noneOpen : null, named !== undefined && isStep())
  if (!shown || !(await readOnce(shown).then(Boolean, () => false))) return
  if (roomHere() === room && talkInAddress() === undefined && isSameTalk(talkNow(), shown))
    writeAddress(addressOf(current, shown), null)
}
$effect(() => {
  const board = roomHere()?.board
  const slot = board?.talking()
  void [slot && board?.talk(slot), toOpen, landed]
  // The word that the person chose it in a tool can come a moment later.
  const timer = setTimeout(() => void keepTalk(), 200)
  return () => clearTimeout(timer)
})

// Opening an address only shows. If there is no such conversation, its panel says so.
$effect(() => {
  const [wanted, room] = [toOpen, roomHere()]
  if (wanted === undefined || !room || !views.get(current)) return
  untrack(() => {
    toOpen = undefined
    void openNamed(wanted, room)
  })
})
async function openNamed(wanted: Ref | null | 'nowhere', { workspace, board }: Room) {
  const view = views.get(workspace.id)
  if (wanted === 'nowhere') {
    said = `This address leads to nothing in ${quoted(workspace.title)}. It may be mistyped.`
    writeAddress(current, null)
    return keepTalk()
  }
  if (wanted && !board.talking() && workspace.id !== 'work') {
    // Work always has a place for one.
    writeAddress(addressOf('work', wanted), null)
    const words = said
    onhashchange()
    said = words
    return
  }
  const slot = wanted ? panelForTalk(board) : board.talking()
  if (!slot) return
  const before = board.talk(slot)
  if (!isSameTalk(before, wanted)) {
    board.setTalk(slot, wanted)
    if (wanted) view?.show(slot.id)
    else view?.leaveTalk()
  }
  if (!wanted || isThere(wanted) || !api.edits || !(await isMaking(wanted))) return
  // Unless the person went on meanwhile.
  if (current !== workspace.id || !isSameTalk(talkInAddress(), wanted)) return
  await showMaking(wanted, false, true)
  board.setTalk(slot, isSameTalk(before, wanted) ? null : before)
}

/** The panel for the conversation. If the person closed it, it opens again. */
function panelForTalk(board: Board) {
  const tool = own.find(({ name }) => name === 'flab/conversation')
  const slot = board.talking()
  if (slot || !tool) return slot
  const id = board.open(tool)
  return board.slots.find((one) => one.id === id)
}

/** The same page of Tools goes on under another address, also if the person is elsewhere by now. */
function replaceInTools(path: string[]) {
  if (current !== 'tools') {
    toolsPath = path
    return
  }
  const address = ['tools', ...path].map(encodeURIComponent).join('/')
  history.replaceState(history.state, '', `#${address}`)
  onhashchange()
}

/** What Flab has and still needs, which only Flab's own page can ask. */
const readyNow = untrack(() => (api.ready ? new ReadyNow(api.ready) : undefined))

// What Flab has: products, runs and whether it answers

const connection = untrack(() => connectionOf(api))
const products = untrack(() =>
  watched(api, (reader) => reader.list('flab/product', null) as Promise<Product[]>),
)
const runs = untrack(() =>
  watched(api, (reader) => reader.list('flab/run', null) as Promise<RunSummary[]>),
)
const adding = untrack(() => (api.added ? new Adding(api.added) : undefined))
setContext('adding', adding)
// The tools of the Flab repository change while the page is open.
const local = untrack(() => watched(api, (reader) => reader.tools()))
$effect(() => {
  void local.value
  untrack(() => void adding?.read())
})
/** The workspaces that are files there. */
const files = untrack(() => watched(api, (reader) => reader.workspaces()))
const tools = $derived<Tool[]>([...own, ...(local.value?.tools ?? [])])
/** The kinds and actions that these add. */
const adds = $derived<Adds>({
  kinds: local.value?.kinds ?? [],
  actions: local.value?.actions ?? [],
})
$effect(() => {
  const now = local.value?.tools
  const listed = files.value
  if (!now) return
  untrack(() => {
    for (const { board } of rooms) board.update(now)
    if (listed) takeFiles(listed, [...own, ...now])
  })
})

const repositories = untrack(() =>
  watched(api, (reader) => reader.list('flab/repository', null) as Promise<Repository[]>),
)
/** With one there is nothing to choose, and the word isn't seen. */
const severalRepositories = $derived((repositories.value?.length ?? 0) > 1)
const known = (address: string) =>
  repositories.value?.find((one) => isSameAddress(one.repository, address))
/**
 * What this window chose. It stays over a reload, and another window doesn't change it. A window
 * that has chosen nothing yet begins with what was chosen last in any.
 */
function chosenHere(what: 'product' | 'repository') {
  const chosen = sessionStorage.getItem(what) ?? localStorage.getItem(what) ?? ''
  sessionStorage.setItem(what, chosen)
  return chosen
}

/**
 * Only what a person chose is what a new window begins with. What an address chose stays in its own
 * window, because anybody can write an address.
 */
function chooseHere(what: 'product' | 'repository', chosen: string, byPerson = true) {
  sessionStorage.setItem(what, chosen)
  if (byPerson) localStorage.setItem(what, chosen)
}

/** The one that the workspaces of the files follow. Empty for none. */
let chosenRepository = $state(chosenHere('repository'))

function chooseRepositoryFile(address: string, byPerson = true) {
  chosenRepository = address
  chooseHere('repository', address, byPerson)
}

/** The page of one, as it is written where Flab knows it. */
const shownRepository = $derived(known(inAddress)?.repository ?? inAddress)

const repositoryRef = (id: string): Ref | null =>
  id ? { connection: 'local', kind: 'flab/repository', id } : null

/** What each workspace is about. Flab's own ones are only about one on the page of a repository. */
function setSubjects(all: Room[]) {
  const followed = severalRepositories ? (known(chosenRepository)?.repository ?? '') : ''
  for (const { workspace, board } of all) {
    const isPage = workspace.id === 'repository'
    board.about = isPage ? null : (product?.ref ?? null)
    board.repository = repositoryRef(isPage ? shownRepository : workspace.file ? followed : '')
  }
}

/** A choice at the top. A page from a file that follows it stays. Otherwise Flab shows its page. */
function toRepository(address: string) {
  openedFolder.settled()
  const open = rooms.find(({ workspace }) => workspace.id === current)
  if (open?.workspace.file && open.board.follows('repository')) {
    chooseRepositoryFile(address)
    chooseProduct('')
  } else void goTo(placeOf(address))
}

function toProduct(name: string, byPerson = true) {
  openedFolder.settled()
  chooseProduct(name, byPerson)
  chooseRepositoryFile('', byPerson)
  if (current === 'repository') void goTo(hasTools(cameFrom) ? cameFrom : 'work')
}

/** Whether the workspaces of the files are there. */
let taken = $state(false)

function retake() {
  const [listed, now] = [files.value, local.value?.tools]
  if (listed && now) takeFiles(listed, [...own, ...now])
}

// What Flab didn't take while it didn't answer.
$effect(() => {
  if (connection.now === 'live') untrack(() => arranger?.again())
})

/** The order of the workspaces and which are hidden: what was sent last, or what Flab says. */
let sent = $state.raw<WorkspaceOrder>()
const order = $derived.by<WorkspaceOrder>(() => {
  const listed = files.value?.order ?? { turn: 0, order: [], hidden: [] }
  return sent && sent.turn > listed.turn ? sent : listed
})
let ordering: Promise<unknown> = Promise.resolve()

function setOrder(ids: string[], hidden: string[]) {
  // Shown at once, so that the next press is about what is there.
  const before = order
  const seen = order.turn
  sent = { turn: seen + 1, order: ids, hidden }
  const next = ordering.then(() => api.orderWorkspaces?.({ seen, order: ids, hidden }))
  ordering = next.catch(() => {
    sent = before
  })
  return next
}

/** Where a tool that was kept can go. */
const placesForTools = $derived(
  rooms
    .filter(({ workspace }) => workspace.layout && !workspace.gone)
    .map(({ workspace: { id, title } }) => ({
      id,
      title,
      put: (made: MadePanel) => putPanel(id, made),
    })),
)

/** The workspace that a panel is made for in Tools, if the address says one. */
const intoWorkspace = $derived.by(() => {
  const [page, first, , last] = toolsPath
  const id = page === 'new' ? first : page === 'made' ? last : undefined
  const room = id ? rooms.find(({ workspace }) => workspace.id === id) : undefined
  if (!room) return
  const { workspace } = room
  return {
    id: workspace.id,
    title: workspace.title,
    put: (made: MadePanel) => putPanel(workspace.id, made),
    kept(unsaved: boolean) {
      if (unsaved) making.add(workspace.id)
      else making.delete(workspace.id)
    },
  }
})

/** New ones come after Flab's own, before Tools. One that you looked at stays when its file goes. */
function takeFiles({ workspaces: listed, yours = [], settings }: LocalWorkspaces, tools: Tool[]) {
  const before = new Map(rooms.map((room) => [room.workspace.id, room]))
  const last = rooms.filter(({ workspace }) => workspace.id === 'tools')
  const yoursOf = (name: string) => {
    const one = yours.find((other) => other.name === name)
    return arranger ? arranger.yoursFor(name, one) : one
  }
  const flab = ownWorkspaces.flatMap((own) => {
    const room = before.get(own.id)
    if (!room || own.id === 'tools') return []
    if (!own.layout) return [room]
    room.board.setIds = Object.keys(settings?.[own.id] ?? {})
    const made = roomOfFlabs(own, own.layout, room.board, listed, yoursOf(own.id), tools)
    return [{ ...made, workspace: { ...made.workspace, settings: settings?.[own.id] } }]
  })
  const others = listed.filter(({ name }) => !isFlabs(name))
  const titles = [
    ...ownWorkspaces.map(({ title }) => title),
    ...others.map((file) => visibly(file.title ?? file.name)),
  ]
  const now = others.map((file) => {
    const title = visibly(file.title ?? file.name)
    const isOnly = titles.indexOf(title) === titles.lastIndexOf(title)
    const board = before.get(file.name)?.board ?? new Board([])
    const mine = file.off ? undefined : yoursOf(file.name)
    const layout = arrangedLayout(file, mine)
    board.about = product?.ref ?? null
    board.repository = repositoryRef(known(chosenRepository)?.repository ?? '')
    board.setIds = Object.keys(settings?.[file.name] ?? {})
    board.apply(layout, tools)
    const workspace: Workspace = {
      id: file.name,
      title: isOnly ? title : `${title} (${file.name})`,
      note: visibly(file.note ?? ''),
      icon: (file.icon && icons[file.icon]?.path) || '',
      tools: [],
      ...(file.made && { made: true }),
      layout,
      base: file,
      file,
      settings: settings?.[file.name],
      ...(mine && { yours: mine }),
    }
    return { workspace, board }
  })
  const gone = rooms
    .filter(({ workspace: { id, file, made } }) => file && !made && !isFlabs(id) && visited.includes(id))
    .filter(({ workspace }) => listed.every(({ name }) => name !== workspace.id))
    .map(({ workspace, board }) => ({ workspace: { ...workspace, gone: true }, board }))
  // A file came with the name of one that you made, which has another one now.
  const moved = now.find(({ workspace }) => {
    const old = workspace.file?.moved_from
    return old === current && before.get(current)?.workspace.made
  })
  if (moved) {
    said = `Your Flab repository has workspaces/${current}.yaml now, so yours is called ${moved.workspace.id}.`
    location.hash = moved.workspace.id
  }
  const ofFiles = [...now, ...gone].sort((a, b) => a.workspace.id.localeCompare(b.workspace.id))
  rooms = [...flab, ...ofFiles, ...last]
  taken = true
}

/** What was changed for now is made again after a reload, and kept while the tab lives. */
const replayed = new WeakSet<Board>()
const forNowOf = (id: WorkspaceId) => `for now ${id}`
$effect(() => {
  if (!taken) return
  for (const { workspace, board } of rooms) {
    const key = forNowOf(workspace.id)
    if (!replayed.has(board)) {
      replayed.add(board)
      untrack(() => {
        const kept = sessionStorage.getItem(key)
        // One that another Flab wrote may not fit, and then nothing of it is made again.
        try {
          if (kept) board.replay(JSON.parse(kept) as ForNow)
        } catch {
          sessionStorage.removeItem(key)
        }
      })
    }
    const now = board.forNow()
    if (now.closed.length || now.opened.length || now.inputs.length || now.beside) {
      sessionStorage.setItem(key, JSON.stringify(now))
    } else sessionStorage.removeItem(key)
  }
})

/** For the page of a server on this computer: with which conversation it is shown, and its address. */
const keptPageOf = (id: WorkspaceId) => `local page ${id}`
const broughtBack = new WeakSet<Board>()
/** One that keeps Flab from going on does it before that, and then it doesn't come back once more. */
const provesItself = 5_000
const talkOf = (board: Board) => {
  const slot = board.talking()
  return (slot && board.talk(slot)) ?? null
}

// It comes back as the conversation does, and with that one only. It was opened with a press before, and
// the core looks at the address again. It doesn't get the keyboard.
$effect(() => {
  const [room, view] = [roomHere(), views.get(current)]
  if (!taken || !local.value || !room || !view || toOpen !== undefined) return
  const { workspace, board } = room
  if (broughtBack.has(board)) return
  broughtBack.add(board)
  untrack(() => {
    const key = keptPageOf(workspace.id)
    const kept = JSON.parse(sessionStorage.getItem(key) ?? 'null') as [Ref, string] | null
    sessionStorage.removeItem(key)
    const slot = board.talking()
    if (!kept || !slot || safe || inApp || !api.localPage) return
    const [talk, address] = kept
    if (!isSameTalk(talk, talkOf(board)) || !isLocal(new URL(address))) return
    const id = board.openWeb(address, slot.id, 'soon')
    view.show(id)
    // On a phone, the conversation is the one to show first.
    view.show(slot.id)
    setTimeout(() => {
      const page = board.slots.find((one) => one.id === id)
      if (page?.returns === 'soon') page.returns = true
    }, provesItself)
  })
})
$effect(() => {
  for (const { workspace, board } of rooms) {
    const [page, talk] = [board.slots.find(({ web }) => web !== undefined), talkOf(board)]
    if (!broughtBack.has(board)) continue
    if (page?.returns === true && talk)
      sessionStorage.setItem(keptPageOf(workspace.id), JSON.stringify([talk, page.web]))
    else sessionStorage.removeItem(keptPageOf(workspace.id))
  }
})

async function keep(workspace: Workspace, board: Board) {
  const { base } = workspace
  if (!base) return
  const { opened, columns, phone } = board.arrangement()
  const to = { base: base.revision, columns: forCore(columns), phone }
  await arrange(workspace, { to, opened })
}

function putBack({ workspace }: Room) {
  const room = rooms.find((one) => one.workspace.id === workspace.id)
  if (!room?.workspace.layout) return
  const { board, workspace: now } = room
  board.putBack()
  board.apply(now.layout as FileWorkspace, tools, {
    flab: isFlabs(now.id) && !now.file && !now.yours?.columns,
    quiet: isFlabs(now.id) && !now.file,
  })
}

/** One of Flab's own, or the file of your repository that takes its place, and what you arranged. */
function roomOfFlabs(
  own: Workspace,
  flabs: FileWorkspace,
  board: Board,
  listed: FileWorkspace[],
  yours: Yours | undefined,
  tools: Tool[],
): Room {
  const file = listed.find(({ name }) => name === own.id)
  const used = file?.used && !file.off ? file : undefined
  const base = used ?? flabs
  const layout = arrangedLayout(base, yours)
  if (used) {
    board.about = product?.ref ?? null
    board.repository = repositoryRef(known(chosenRepository)?.repository ?? '')
  }
  // Also back from what was there.
  board.apply(layout, tools, { flab: !used && !yours?.columns, quiet: !used })
  const workspace: Workspace = {
    ...own,
    ...(used && {
      title: visibly(used.title ?? own.title),
      note: used.note ? visibly(used.note) : own.note,
      file: used,
    }),
    layout,
    base,
    ...(yours && { yours }),
    ...(file && !used && { offered: file }),
  }
  return { workspace, board }
}

/** The workspaces whose arrangement you put away just now, in this tab. */
const putAway = new SvelteSet<WorkspaceId>()
const savedToFile = new SvelteSet<WorkspaceId>()
/**
 * The line that says so goes at the next thing that the person does. After a press and not with it, or
 * the page would move under it. The way back stays in the menu of the workspace and in the commands.
 */
function wentOn(event: Event) {
  if (putAway.size + savedToFile.size === 0) return
  const { target } = event
  if (target instanceof Element && target.closest('.said')) return
  // These only lead to the button in the line.
  if (event instanceof KeyboardEvent && ['Tab', 'Shift', 'Control', 'Alt', 'Meta'].includes(event.key))
    return
  setTimeout(() => {
    putAway.clear()
    savedToFile.clear()
  })
}
$effect(() => {
  const ended = new AbortController()
  const { signal } = ended
  for (const type of ['click', 'keydown', 'wheel']) addEventListener(type, wentOn, { signal, capture: true, passive: true })
  // A press in a tool, which tells nobody about it.
  const intoTool = () => document.activeElement instanceof HTMLIFrameElement && wentOn(new Event('blur'))
  addEventListener('blur', () => setTimeout(intoTool), { signal })
  return () => ended.abort()
})

/** The dialog about the file of a workspace. */
let onFile = $state.raw<{ id: WorkspaceId; mode: 'save' | 'history' | 'remove' }>()
/**
 * With `--safe`, Flab keeps and reads nothing of yours about workspaces and refuses every change of
 * them, so the page offers none.
 */
const safe = $derived(local.value?.safe === true)
/** Only with a Flab repository is there a file to save into. */
const canSave = $derived(!safe && api.workspaceFiles && local.value?.folder)
function openFile(id: WorkspaceId, mode: 'save' | 'history' | 'remove') {
  // What happens to the file is a step of its own, and no other tab's.
  if (arranger && arranger.on === id) arranger.done()
  onFile = { id, mode }
  dialog = 'workspace-file'
}

async function arrange(workspace: Workspace, change: Omit<Arranging, 'seen'>) {
  try {
    await api.arrange?.(workspace.id, { ...change, seen: workspace.yours?.turn ?? 0 })
    return true
  } catch (error) {
    const isLate = error instanceof Refusal && error.status === 409
    said = isLate
      ? 'Another tab arranged this workspace first. You see its arrangement.'
      : `Flab couldn’t keep your arrangement. ${error instanceof Error ? error.message : ''}`
    return false
  }
}

async function goBack(workspace: Workspace) {
  savedToFile.delete(workspace.id)
  if (await arrange(workspace, {})) putAway.add(workspace.id)
}

function showDifference({ id, file, base, yours }: Workspace) {
  if (!base || !yours?.columns) return
  const title = (name: string) => tools.find((tool) => tool.name === name)?.title ?? name
  const under = file ? `workspaces/${id}.yaml` : 'Flab’s own'
  void ask(
    {
      title: 'Yours, and what it would be',
      text: 'Each line is a column, from left to right. Yours:',
      exactly: inWords(yours.columns, title),
      more: { label: under, text: inWords(base.columns, title) },
      no: 'Close',
    },
    true,
  )
}

/** One that was just made, and that Flab hasn't listed yet. */
let coming = $state<string>()
/** An address that names no workspace leads to Today, once all are known. */
$effect(() => {
  if (!taken && !files.problem && !local.problem) return
  const isThere = workspaces.some(({ id }) => id === current)
  if (isThere && current === coming) coming = undefined
  const isOwnPage = current === 'settings' || (current === 'setup' && !!api.ready)
  if (!isOwnPage && current !== coming && !isThere) {
    // Only here, because a workspace from a file can have this name.
    if (current === 'connections') {
      location.replace(location.hash.replace('#connections', '#settings/connections'))
      return
    }
    said = `There is no workspace “${visibly(current)}”.`
    if (untrack(() => toOpen) === 'nowhere') toOpen = undefined
    history.replaceState(null, '', '#today')
    address = current = 'today'
    if (!untrack(() => visited.includes('today'))) visited.push('today')
  }
})

/** Files that are no workspace are said where their name belongs, or else on Today. */
function mistakesIn({ id, file }: Workspace) {
  if (file) return file.problems
  const list = files.value
  if (!list) return []
  const isElsewhere = ({ name }: { name: string }) =>
    id === 'today' && !workspaces.some((other) => other.id === name && !other.file)
  return [
    ...(id === 'today' ? list.problems : []),
    ...list.refused
      .filter((one) => one.name === id || isElsewhere(one))
      .flatMap((one) => one.problems),
  ]
}

/** A question, or a run that nobody works on until somebody has it go on. */
const needsYou = (run: RunSummary) => run.state === 'waiting' || run.state === 'unknown'
const waiting = $derived((runs.value ?? []).filter(needsYou).length)
/** Those in which an agent makes a tool belong to the Tools workspace. */
const asked = $derived((runs.value ?? []).filter(({ tool }) => tool))
const waitingTools = $derived(asked.filter(needsYou).length)
/** The conversations in which an agent can't go on without an answer. */
/** The connections whose agents the map can follow. */
const followable = untrack(() =>
  watched(api, (reader) => reader.list('flab/connection', null) as Promise<ConnectionAgents[]>),
)
const askingTalks = untrack(() =>
  watched(
    api,
    (reader) =>
      reader.list('flab/conversation', {
        connection: 'local',
        // The core's word for what to look for.
        kind: 'flab/state',
        id: 'asking',
      }) as Promise<ConversationSummary[]>,
  ),
)
/** Those that make a tool belong to the Tools workspace, as the runs for one do. */
const makingTalks = $derived((askingTalks.value ?? []).filter(({ makes }) => makes).length)
const waitingTalks = $derived((askingTalks.value?.length ?? 0) - makingTalks)
/** How many things wait for you, by workspace. */
const waitingIn = $derived<Partial<Record<WorkspaceId, number>>>({
  runs: waiting - waitingTools,
  tools: waitingTools + makingTalks,
  work: waitingTalks,
})
/** A name from a file can be one of an object's own, such as `constructor`. */
const waitingAt = (id: WorkspaceId) => (Object.hasOwn(waitingIn, id) ? (waitingIn[id] ?? 0) : 0)

$effect(() => {
  const title =
    current === 'repository' && shownRepository
      ? partsOf(shownRepository).path
      : current === 'setup'
        ? 'Setup'
        : current === 'settings'
          ? 'Settings'
          : workspaces.find(({ id }) => id === current)?.title
  const all = waiting + waitingTalks
  // A window that was opened on a folder says which product it is about, to tell windows apart.
  const about = openedFolder.isAbout && !openedFolder.wanted && current !== 'repository'
  const shown = about && product ? visibly(product.name) : title
  document.title = `${all ? `(${all}) ` : ''}${shown} · Flab`
})

/** The name of the product that the runs are about. Empty for all of them. */
let chosen = $state(chosenHere('product'))
// A product that is gone still has runs, and they are only visible among all of them.
const several = $derived.by(() => {
  const [only, ...others] = products.value ?? []
  return others.length > 0 || (runs.value ?? []).some((run) => !run.tool && run.product !== only?.name)
})

const product = $derived(
  products.value?.find(({ name }) => !several || name === chosen),
)

function chooseProduct(name: string, byPerson = true) {
  chosen = name
  chooseHere('product', name, byPerson)
}

/**
 * A window that was opened on a folder is about its product, from when there is one. Until then,
 * Setup is opened once, with the folder filled in.
 */
$effect(() => {
  const wanted = openedFolder.wanted
  // Looked at again when a product may have been added.
  void [products.value, readyNow?.now, connection.now]
  if (wanted) untrack(() => void settleFolder(wanted))
})

async function settleFolder(wanted: Wanted) {
  const name = await api.ready?.productAt(wanted.path).catch(() => undefined)
  // Flab didn't answer, or the window was opened on another one or chose meanwhile.
  if (name === undefined || openedFolder.wanted !== wanted) return
  if (name !== null) {
    // Not before it is listed, or the page would take it for a product that is gone.
    if (products.value?.some((one) => one.name === name)) toProduct(name, false)
  } else if (!wanted.led) {
    openedFolder.led(wanted)
    openSetup(`add-product/${encodeURIComponent(wanted.path)}`)
  }
}

$effect(() => setSubjects(rooms))

/** Flab answers like this without a Flab repository. Then there are none, and the person can see it. */
function hasNoProducts() {
  return products.problem instanceof Refusal && products.problem.status === 400
}

/** Without a product there is nothing to run, unless there are runs from before. */
const needsSetup = $derived(
  !runs.value?.length &&
    (products.problem instanceof Refusal || products.value?.length === 0),
)

let bandRead = $state(false)
const isKnown = (one: { value: unknown; problem: unknown } | undefined) =>
  !one || one.value !== undefined || one.problem !== undefined
const setupIsRead = $derived(!readyNow || readyNow.now !== undefined || readyNow.problem !== undefined)
/** All that the heading of Today and what is above its panels wait for. */
const todayIsRead = $derived(
  setupIsRead &&
    (bandRead || !api.endOfDay) &&
    (!adding || adding.list !== undefined || adding.problem !== undefined) &&
    isKnown(products) &&
    isKnown(runs) &&
    isKnown(repositories),
)
/** This computer has no Flab repository at all, so there is nothing that could be read. */
const noRepository = $derived(
  !!readyNow?.now && !readyNow.now.flab && !readyNow.now.flab_problem,
)
/** All that decides which buttons the heading of a workspace has. */
const headingIsRead = $derived(
  isKnown(files) && isKnown(products) && isKnown(runs) && isKnown(repositories),
)

const runsNote = $derived.by(() => {
  const shown = (runs.value ?? []).filter((run) => !product || run.product === product.name)
  if (shown.length === 0) return
  const count = (state: string) => shown.filter((run) => run.state === state).length
  const need = shown.filter(needsYou).length
  const parts = [
    need && `${need} ${need === 1 ? 'needs' : 'need'} you`,
    count('running') && `${count('running')} running`,
    `${shown.length} in total`,
  ]
  return parts.filter(Boolean).join(', ')
})

/** Which day it is where the person is. The page can stay open over midnight. */
let date = $state(dateNow())
$effect(() => {
  const look = setInterval(() => {
    date = dateNow()
  }, 20_000)
  return () => clearInterval(look)
})

function dateNow() {
  const day = { weekday: 'long', day: 'numeric', month: 'long' } as const
  return new Intl.DateTimeFormat('en-GB', day).format(Date.now())
}

const todaysNote = $derived(needsSetup ? `${date}. There is no product yet.` : date)

// Read again whenever something that Flab found or needs may be another.
const finished = $derived(runs.value?.filter(({ state }) => state === 'finished').length)
$effect(() => {
  void [current, products.value?.length, finished, connection.now]
  untrack(() => void readyNow?.read())
})
/** How much of what Flab needs is missing. */
const toDo = $derived(readyNow?.now ? toDos(readyNow.now, readyNow.tries.going).length : 0)

/** Flab sends no events for products and some mistakes in tools, because you change their files with your own editor. */
function lookAgain() {
  date = dateNow()
  if (document.visibilityState !== 'visible') return
  api.lookAgain()
  void readyNow?.read()
  // Such as after a `git pull` that only changed the list.
  void adding?.read()
}

async function showRun(run: Ref, of: string) {
  if (product && product.name !== of) chooseProduct(of)
  const where = shownIn('flab/run', 'runs')
  await goTo(where)
  const viewer = rooms.find(({ workspace }) => workspace.id === where)?.board.choose(run)
  if (viewer) views.get(where)?.show(viewer.id)
}

async function showWork(work: Ref) {
  const where = shownIn('flab/work', 'work')
  await goTo(where)
  const viewer = rooms.find(({ workspace }) => workspace.id === where)?.board.choose(work)
  if (viewer) return views.get(where)?.show(viewer.id)
  // The person closed one of the panels.
  const tool = own.find(({ name }) => name === 'flab/work-item')
  if (tool) await openTool(tool, work, where)
}

/** The workspace in front if it has a panel for this kind, and otherwise Flab's own for it. */
function shownIn(kind: string, flab: WorkspaceId) {
  const front = rooms.find(({ workspace }) => workspace.id === current)
  return front?.board.canShow(kind) ? current : flab
}

/** What is at a connection has the map of agents, which then follows it. */
async function followConnection(ref: Ref) {
  const tool = own.find(({ name }) => name === 'flab/agents')
  if (tool) await openTool(tool, ref)
}

/** The map of agents, which then shows all that works on a work item. */
async function followWork(work: Ref) {
  const tool = own.find(({ name }) => name === 'flab/agents')
  if (tool) await openTool(tool, work)
}

/**
 * Shows a conversation, or the form for a new one. If a tool asked for it, the person may be typing
 * in it right now. So the keyboard goes to the panel, where no key does anything, and never into the
 * field.
 */
async function showTalk(
  conversation: Ref | null,
  byTool = false,
  by?: number,
): Promise<HTMLElement | null | undefined> {
  if (conversation && !isThere(conversation) && api.edits && (await isMaking(conversation)))
    return showMaking(conversation, byTool)
  const here = rooms.find(({ workspace }) => workspace.id === current)
  const room = here?.board.talking() ? here : rooms.find(({ workspace }) => workspace.id === 'work')
  if (!room) return
  const { workspace, board } = room
  const slot = panelForTalk(board)
  if (!slot) return
  board.setTalk(slot, conversation, by)
  // Before the page follows, which would take it for something that no person did.
  if (workspace.id === current) void keepTalk(byTool ? isStepInTool : () => true)
  await goTo(workspace.id)
  views.get(workspace.id)?.show(slot.id)
  await tick()
  const place = byTool ? `slot-${slot.id}` : `talk-${slot.id}`
  const target = document.getElementById(place)
  target?.focus({ preventScroll: byTool })
  if (!byTool) target?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
  return target
}

/**
 * If Flab doesn't say soon, the conversation is shown where the others are. Its tool is there as well,
 * and nobody looks at a page where their press did nothing.
 */
async function isMaking(conversation: Ref) {
  const read = readOnce(conversation).catch(() => undefined)
  const late = new Promise<undefined>((resolve) => setTimeout(resolve, 1_000))
  const found = (await Promise.race([read, late])) as Conversation | undefined
  return Boolean(found?.makes)
}

/** The conversation that was opened in Tools, with the place in it to go to. */
let soughtInTools = $state.raw<Ref>()

/** One that makes a tool is in Tools, with the tool beside it. */
async function showMaking(talk: Ref, byTool: boolean, isSameStep = false) {
  const path = `tools/make/${encodeURIComponent(talk.id)}`
  if (isSameStep) writeAddress(path, null)
  else location.hash = path
  soughtInTools = talk
  onhashchange()
  await tick()
  await tick()
  const target = document.getElementById(byTool ? 'slot--1' : 'talk--1')
  target?.focus({ preventScroll: byTool })
  return target
}

/** A new conversation, with the keyboard in its field. */
async function newTalk() {
  const target = await showTalk(null)
  target?.closest<HTMLElement>('.slot')?.querySelector<HTMLElement>('[data-draft]')?.focus()
}

/** The form that puts it on a work item, which belongs to the part below the conversation. */
async function workOnFor(conversation: Ref) {
  const target = await showTalk(conversation)
  target?.dispatchEvent(new Event('flab:work-on', { bubbles: true }))
}

async function commitFor(conversation: Ref) {
  const target = await showTalk(conversation)
  target?.dispatchEvent(new Event('flab:commit', { bubbles: true }))
}

/** The person wants to look at a repository, and there is no product yet. */
let lookLater = $state(false)

/**
 * “Look at this repository with me”, asked for outside of the form for a new conversation, which does
 * the rest. Without a product, the person first gets to where one is added.
 */
async function lookAt(product?: string) {
  // While they aren't read, the form waits for them.
  const hasNone = products.value ? products.value.length === 0 : products.problem !== undefined
  if (hasNone) {
    if (api.ready) openSetup('add-product')
    else await goTo('runs')
    lookLater = true
    // With runs from before, the page to add a product isn’t shown.
    if (!api.ready && !needsSetup) said = 'There is no product yet. Add one, and Flab goes on.'
    return
  }
  const form = await showTalk(null)
  form?.dispatchEvent(new CustomEvent('flab:look', { bubbles: true, detail: product }))
}

$effect(() => {
  if (!lookLater) return
  // Whoever went somewhere else meanwhile isn’t taken back.
  if (current !== (api.ready ? 'setup' : 'runs')) lookLater = false
  else if (products.value?.length) {
    lookLater = false
    untrack(() => void lookAt())
  }
})

/**
 * “Ask an agent”: the form for a new conversation in your Flab repository, with Flab's words for what
 * to set up in the field, not sent. `product` names the one that it was pressed for.
 */
async function askAgent(what: SetUp, product?: string) {
  const form = await showTalk(null)
  form?.dispatchEvent(new CustomEvent('flab:set-up', { bubbles: true, detail: { what, product } }))
}

/**
 * The agents of the conversation that a panel shows get their map in a panel of Flab's own, directly
 * next to it. A tool can have the keyboard long after somebody used it, so this also takes a press
 * that just happened.
 */
async function showMap(by: number) {
  const asks = frameIn(document.getElementById(`slot-${by}`))
  if (!asks || !(await isActivated(asks))) return false
  return showBeside(by, 'flab/agents', ['run'])
}

/** A tool that somebody put there for a change, where one can comment on it. Else it is Flab's. */
function showsChange() {
  // The tool that one talks in puts passages at the field, and shows no change.
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const there = board?.slots.find(
    ({ tool }) =>
      !tool.talks &&
      tool.requests.includes('flab/conversation.comment') &&
      Object.values(tool.inputs).includes('flab/conversation'),
  )
  return there?.tool ?? 'flab/change'
}

/** Opens a tool about the conversation of a panel, beside it. By its name, it is one of Flab's. */
async function showBeside(
  by: number,
  which: string | Tool,
  without: string[] = [],
  lead?: { file?: string },
) {
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const tool = typeof which === 'string' ? own.find(({ name }) => name === which) : which
  const before = board?.slots.length
  const id = tool && board?.openBeside(tool, by, without)
  if (id === undefined) return false
  const isNew = board?.slots.length !== before
  views.get(current)?.show(id)
  if (lead) views.get(current)?.lead(id, lead.file)
  await tick()
  const panel = document.getElementById(`slot-${id}`)
  panel?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const frame = frameIn(panel)
  // The press was in the panel that wanted it. See `giveBack` for why it goes to the window in there:
  // otherwise, the next press in another tool counts as none.
  bringTo(frame)
  // A tool that is still loading gets it again, unless the person has gone elsewhere since. Chromium
  // leaves it with nothing when the page comes into a frame that has it, and that isn't elsewhere.
  const again = () => {
    const at = withKeyboard()
    if (at !== frame && at !== document.body) return
    frame?.blur()
    bringTo(frame)
  }
  if (isNew) panel?.addEventListener('flab:ready', again, { once: true })
  return true
}

/** The panel in front that shows this conversation, with its field. */
function panelOf(conversation: Ref) {
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const isIt = (ref: Ref | null) => ref !== null && isSameRef(ref, conversation)
  return board?.slots.find((slot) => isIt(board.talk(slot)))
}

const isRefused = (result: Exclude<Talked, { result: 'done' }>): ActionResult =>
  result.result === 'refused'
    ? { result: 'refused', reason: result.reason }
    : { result: 'unknown', ...(result.reason && { reason: result.reason }) }

/** The key of each request that nobody knows the end of. The next press for the same asks for it again. */
const asideKeys = new Map<string, string>()
/** Goes on in a second conversation: from before this message, or else from now. */
async function makeAside({ id }: Ref, before?: string) {
  const what = `${id} ${before ?? ''}`
  const key = asideKeys.get(what) ?? crypto.randomUUID()
  asideKeys.set(what, key)
  const made = await talk.talks.goAside(id, { key, before })
  if (made.result !== 'unknown') asideKeys.delete(what)
  return made
}

/**
 * A question on the side: a second conversation in a panel of its own beside this one, which goes on.
 * What the person wrote goes along into its field.
 */
async function askAside(by: number): Promise<ActionResult> {
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const slot = board?.slots.find(({ id }) => id === by)
  const from = slot && board?.talk(slot)
  if (!board || !slot || !from) return { result: 'refused', reason: 'No conversation is open there.' }
  const made = await makeAside(from)
  if (made.result !== 'done') return isRefused(made)
  const { ref } = made.conversation
  talk.drafts.carry(ref.id, () => false, from.id)
  const tool = own.find(({ name }) => name === 'flab/conversation') ?? slot.tool
  const beside = board.openAside(tool, by, ref)
  if (!beside) {
    await showTalk(ref)
    return { result: 'done' }
  }
  views.get(current)?.show(beside.id)
  await tick()
  document.getElementById(`slot-${beside.id}`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  const field = document.getElementById(`talk-${beside.id}`)
  field?.focus({ preventScroll: true })
  field?.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
  return { result: 'done' }
}

const whyNot = (result: ActionResult) =>
  result.result === 'done' || result.result === 'declined'
    ? undefined
    : (result.reason ?? 'Nobody knows whether it worked. Look in the list before you press it again.')

/** The words that going back put into a field, which undoing it takes out again. */
const cameBackWith = new Map<string, string>()

/** What the person wrote is in the field again, to change it. Nothing that is there is lost. */
function giveWords(id: string, text: string, from: string) {
  if (!text.trim()) return
  const before = talk.drafts.of(id)?.text
  if (!before?.trim()) {
    if (from) talk.drafts.suggest(id, text, from)
    else talk.drafts.putBack(id, [text])
    cameBackWith.set(id, text)
  } else if (before !== text) {
    say('There is something in the field, so the words of that message aren’t in it.', 'Put them before it', () =>
      talk.drafts.putBack(id, [text]),
    )
  }
}

/** Goes back to before a message in the same conversation, or undoes that. */
async function goBackTo(target: Ref, { before, undo, text = '' }: ActionValues, from = ''): Promise<ActionResult> {
  const { id } = target
  const done = undo ? await talk.talks.undoBack(id, String(undo)) : await talk.talks.goBack(id, String(before))
  if (done.result !== 'done') return isRefused(done)
  if (undo) {
    if (talk.drafts.of(id)?.text === cameBackWith.get(id)) talk.drafts.write(id, '')
    cameBackWith.delete(id)
  } else giveWords(id, String(text), from)
  if (!from) await toWords(id)
  return { result: 'done' }
}

/** Goes on from before a message in a second conversation, in the same panel. */
async function goOnAside(target: Ref, { before, text = '' }: ActionValues, from = ''): Promise<ActionResult> {
  const made = await makeAside(target, String(before))
  if (made.result !== 'done') return isRefused(made)
  const { ref } = made.conversation
  giveWords(ref.id, String(text), from)
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const slot = panelOf(target)
  if (!board || !slot || slot === board.talking()) await showTalk(ref)
  else board.setTalk(slot, ref)
  return { result: 'done' }
}

/** What a tool asks for when the person pressed it at a message. */
async function goForTool(tool: Tool, action: string, target: Ref, values: ActionValues, hold?: Hold): Promise<ActionResult> {
  const refused = (reason: string): ActionResult => ({ result: 'refused', reason })
  if (target.kind !== 'flab/conversation' || !panelOf(target))
    return refused('This conversation isn’t open.')
  if (isThere(target)) return refused('It is elsewhere, and goes on there.')
  const isBack = action === 'flab/conversation.back'
  const { before, undo } = values
  if (isBack ? (before === undefined) === (undo === undefined) : undo !== undefined)
    return refused(isBack ? 'It needs either “before” or “undo”.' : 'It has no “undo”.')
  const from = tool.from === 'flab' ? '' : `the tool ${quoted(tool.title)} in ${folderOf(tool)}`
  // A preview has asked already.
  if (from && !hold) {
    const title = quoted((await nameOfThing(target).catch(() => undefined)) ?? 'this conversation')
    const instead = await askOr({
      title: undo ? `Undo going back in ${title}?` : isBack ? `Go back in ${title}?` : `Go on from ${title} in a second conversation?`,
      text: `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to do this.${isBack && !undo ? ' The engine forgets what was said from there on, and the files are as they were then. You can undo it until the next message.' : ''}`,
      yes: undo ? 'Undo it' : isBack ? 'Go back' : 'Go on there',
      no: 'Leave it',
      line: { would: 'go to another place in a conversation' },
    }, {})
    if (instead) return instead
  }
  if (isBack) return goBackTo(target, values, from)
  if (before !== undefined) return goOnAside(target, values, from)
  return askAside(panelOf(target)?.id ?? -1)
}

/** The last message of the person that counts, for a command. */
async function atLastMessage(ref: Ref, does: (ref: Ref, values: ActionValues) => Promise<ActionResult>) {
  let messages: { n: number; id: string; text: string }[] = []
  const left = new Map<string, typeof messages>()
  const { entries } = await api.entries(ref as Ref<'flab/conversation'>, { limit: 200 })
  for (const entry of entries) {
    if (entry.type === 'message' && !entry.added) messages.push(entry)
    if (entry.type !== 'note' || !entry.back) continue
    const { back, undoes, since } = entry
    if (entry.what === 'went_back' && since !== undefined) {
      left.set(back, messages.filter(({ n }) => n >= since))
      messages = messages.filter(({ n }) => n < since)
    } else if (entry.what === 'undone' && undoes) messages.push(...(left.get(undoes) ?? []))
  }
  const last = messages.at(-1)
  if (!last) {
    said = 'There is no message of yours to go back to.'
    return
  }
  const why = whyNot(await does(ref, { before: last.id, text: last.text }))
  if (why) said = why
}

/** Shows the page of a server on this computer beside the panel where the person pressed its address. */
async function showLocal(address: string, by: number) {
  const id = rooms.find(({ workspace }) => workspace.id === current)?.board.openWeb(address, by)
  if (id === undefined) return
  views.get(current)?.show(id)
  await tick()
  const panel = document.getElementById(`slot-${id}`)
  panel?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  panel?.focus({ preventScroll: true })
}

/** A place in such a page that a comment at the field is on. */
async function showOnPage(mark: OnPage) {
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const talking = board?.talking()
  if (!board || !talking || inApp || !api.localPage || !isLocal(new URL(mark.address))) return
  const open = board.slots.find(({ web }) => web === mark.address)
  if (open) views.get(current)?.show(open.id)
  else await showLocal(mark.address, talking.id)
  const slot = board.slots.find(({ web }) => web === mark.address)
  if (slot) slot.mark = mark
}

const hasTools = (id: WorkspaceId) =>
  id !== 'tools' && workspaces.some((workspace) => workspace.id === id)

async function goTo(id: WorkspaceId) {
  // With a conversation in the address, the person is there already.
  if (id !== current || talkInAddress() === undefined) {
    location.hash = id
    onhashchange()
  }
  await tick()
  main?.focus()
}

/** Opens Setup, and leads to one part of it if that is named. */
function openSetup(part = '') {
  if (!part) return void goTo('setup')
  // The page itself takes the keyboard there.
  location.hash = `setup/${part}`
  onhashchange()
}

/** Beside what you look at, if there are tools. Otherwise in Runs. */
const whereToOpen = () => (hasTools(current) ? current : 'runs')

/** Goes to the panel that is this already, unless the person asked for another one. */
async function openTool(
  tool: Tool,
  shows?: Ref,
  wanted = whereToOpen(),
  /** Where the detail is, as for a thing that was chosen. */
  isDetail = shows !== undefined,
  another = false,
) {
  // Without a product, Runs says how to add one in place of its panels.
  const where = wanted === 'runs' && needsSetup ? 'work' : wanted
  await goTo(where)
  const board = rooms.find(({ workspace }) => workspace.id === where)?.board
  // One that was chosen without a thing is to follow the list, which none does yet.
  const there = another || (isDetail && !shows) ? undefined : board?.openAlready(tool, shows)
  const id = there ?? (isDetail ? board?.openOver(tool, shows) : board?.open(tool, shows))
  if (id === undefined) return
  // While arranging, a panel is under its cover, and the keyboard goes to that.
  if (await views.get(where)?.showArranged(id, there !== undefined)) return
  views.get(where)?.show(id)
  await tick()
  const slot = document.getElementById(`slot-${id}`)
  slot?.scrollIntoView({ inline: 'nearest' })
  slot?.focus({ preventScroll: true })
}

// Things: what panels are about, whichever tool brought their kind

let menu = $state.raw<{ board: Board; slot: Opened; acts: Act[] | undefined; things: Thing[] }>()
/** The one that Flab shows itself, because no tool has a page for it. */
let shownThing = $state.raw<Ref>()
/** What the panels in front of the person are about, for the commands. */
let inFront = $state.raw<Thing[]>([])
let said = $state<string>()
/** What the person can do about some of those words, such as open what they are about. */
let next = $state.raw<{ said: string; does: string; go(): unknown }>()
/** The tool that had the keyboard when it was said. It gets it back once the words are gone. */
let saidIn: HTMLIFrameElement | undefined
$effect(() => {
  if (!said) return
  const at = withKeyboard()
  if (at instanceof HTMLIFrameElement) saidIn = at
  // On a button of these words, it came from where it was before.
  else if (!at?.closest('[role=status]')) saidIn = undefined
})

/** Says it, with a button that goes to what it's about or takes it back. */
function say(words: string, does: string, go: () => unknown) {
  said = words
  next = { said: words, does, go }
}
const sayOf = (words: string, ref: Ref) => say(words, 'Open it', () => openThing(ref))

async function readOnce(ref: Ref): Promise<unknown> {
  const reader = api.reader('flab', () => {})
  try {
    return await reader.read(ref)
  } finally {
    reader.close()
  }
}

async function thingOf(ref: Ref): Promise<Thing> {
  const name = await nameOfThing(ref).catch(() => undefined)
  const kind = titleOfKind(ref.kind, adds)
  const hasPage =
    ['flab/run', 'flab/work', 'flab/conversation', 'flab/note'].includes(ref.kind) ||
    pageOf(ref) !== undefined
  const actions = actionsOn(ref.kind, adds)
  return { ref, kind, name: visibly(name || ref.id), actions, hasPage, pull: await pullOf(ref) }
}

/** The pull request behind a ticket, if Flab can check it here. */
async function pullOf(ref: Ref) {
  if (ref.kind !== 'flab/ticket') return
  const ticket = (await readOnce(ref).catch(() => undefined)) as Ticket | undefined
  return ticket && isPullRequest({ ...ticket }) ? ticket : undefined
}

/** In the panel for a note that follows the list, so that looking at one after another opens one. */
async function showNote(note: Ref) {
  const workspace = hasTools(current) ? current : 'work'
  const board = rooms.find((room) => room.workspace.id === workspace)?.board
  const viewer = board?.choose(note)
  if (viewer) return views.get(workspace)?.show(viewer.id)
  const tool = own.find(({ name }) => name === 'flab/note')
  if (!tool) return
  // Without what to show, it follows the list that just chose it.
  const chosen = board?.slots.some(({ tool }) => Object.values(tool.selects).includes(note.kind))
  await openTool(tool, chosen ? undefined : note, workspace, true)
}

/** The tool that shows things of this kind in full. */
function pageOf({ kind }: Ref) {
  const page = adds.kinds.find(({ name }) => name === kind)?.page
  return tools.find(({ name }) => name === page)
}

async function nameOfThing(ref: Ref) {
  if (ref.kind === 'flab/run') return titleOf(ref)
  if (ref.kind === 'flab/work') return ((await readOnce(ref)) as Work).title
  if (ref.kind === 'flab/note') return ((await readOnce(ref)) as ProductNote).title
  if (ref.kind === 'flab/conversation') return ((await readOnce(ref)) as ConversationSummary).title
  if (ref.kind === 'flab/ticket') return `${ref.id} ${((await readOnce(ref)) as Ticket).title}`
  // Reading one would ask its service.
  if (ref.kind === 'flab/connection')
    return followable.value?.find((one) => one.ref.id === ref.id)?.title
  // The id of these two is their name.
  if (ref.kind === 'flab/factory') return ((await readOnce(ref)) as Factory).name
  if (ref.kind === 'flab/product') return (await productNamed(ref.id))?.name
  if (ref.kind.startsWith('flab/')) return
  const { name } = rowOf((await readOnce(ref)) as SharedRecord, adds)
  // Without one, it is the id.
  return name === ref.id ? undefined : name
}

/** As Flab has it now, since the list on the page can still be on its way. */
async function productNamed(name: string) {
  const reader = api.reader('flab', () => {})
  try {
    const all = (await reader.list('flab/product', null)) as Product[]
    return all.find((one) => one.ref.id === name)
  } finally {
    reader.close()
  }
}

/** Flab always knows these, so an id that it doesn't know is one that a tool made up. */
const alwaysKnown = ['flab/run', 'flab/factory', 'flab/product']

/**
 * How a question about an action that a tool added names what it is for. An id is what a tool says,
 * so without a name it stands in a box and not in the sentence.
 */
async function inQuestion(ref: Ref, values: ActionValues = {}) {
  const known = await nameOfThing(ref).catch(() => undefined)
  const title = titleOfKind(ref.kind, adds)
  const kind = ref.kind.startsWith('flab/') ? title.toLowerCase() : quoted(title)
  const more = valuesOf(values)
  if (known) return { known, kind, thing: `the ${kind} ${quoted(known)}`, more }
  const given = more?.values ?? []
  return {
    known,
    kind,
    thing: `the ${kind} with this id`,
    more: {
      label: given.length > 0 ? 'With this id and these values:' : 'With this id:',
      values: [{ name: 'Its id', value: ref.id }, ...given],
    },
  }
}

/** What some panels show and what is selected in them, each once. */
function thingsIn(board: Board, slots: Opened[]) {
  const refs = slots.flatMap((slot) => [
    ...Object.values(slot.inputs).map((source) => board.resolve(source)),
    ...Object.values(board.selected(slot)),
  ])
  const known = refs.filter((ref) => ref !== null)
  const once = known.filter((ref, at) => known.findIndex((other) => isSameRef(ref, other)) === at)
  return Promise.all(once.map(thingOf))
}

async function openMenu(board: Board, slot: Opened, acts?: Act[]) {
  menu = { board, slot, acts, things: await thingsIn(board, [slot]) }
}

async function openThing(ref: Ref, byTool = false, by?: number) {
  if (ref.kind === 'flab/work') return showWork(ref)
  if (ref.kind === 'flab/conversation') return showTalk(ref, byTool, by)
  if (ref.kind === 'flab/run') {
    const run = (await readOnce(ref).catch(() => undefined)) as Run | undefined
    if (run) return showRun(ref, run.product ?? '')
  }
  if (ref.kind === 'flab/note') return showNote(ref)
  const tool = pageOf(ref)
  if (tool) return openTool(tool, ref)
  shownThing = ref
}

/** The person pressed Flab's own button for an action that a tool added. */
async function act(action: AddedAction, ref: Ref) {
  const { known, thing, more } = await inQuestion(ref)
  const title = visibly(action.title)
  const heading = known ? `${title}: ${quoted(known)}` : title
  if (action.confirm) {
    const question = {
      title: `${heading}?`,
      text: `The tool in ${folderNamed(action.from)} does this to ${thing}, and wants you to agree first.`,
      exactly: action.name,
      more,
      yes: title,
      no: 'Don’t do it',
    }
    if (!(await ask(question, true))) return
  }
  const wanted = { name: action.name, target: ref, agreed: action.confirm }
  const result = await askFlab(api, null, wanted, (asks) => allowCommand(asks, true))
  if (result.result === 'declined') return
  if (result.result === 'done') {
    said = known ? `${title}: done for ${quoted(known)}.` : `${title}: done.`
    return
  }
  const what = {
    refused: 'didn’t happen',
    outdated: 'didn’t happen',
    failed: 'didn’t work',
    unknown: 'may or may not have happened',
  }[result.result]
  const why = 'reason' in result && result.reason ? visibly(result.reason) : 'Flab didn’t answer.'
  await ask({ title: `${quoted(title)} ${what}`, text: why, no: 'Close' }, true)
}

const folderNamed = (tool: string) => (isAdded(tool) ? tool : `tools/${nameIn(tool)}`)

/** A tool wants an action that a tool added. */
async function askForAdded(
  tool: Tool,
  name: string,
  target: Ref,
  values: ActionValues = {},
  hold?: Hold,
): Promise<Consent> {
  const action = adds.actions.find((action) => action.name === name)
  if (!action) return { result: 'refused', reason: `No tool here brings ${name}.` }
  if (action.on !== target.kind) {
    return { result: 'refused', reason: `${name} is for ${action.on}, not for ${target.kind}.` }
  }
  if (!hold && !action.confirm && action.from === tool.name) return { agreed: false }
  const { known, kind, thing, more } = await inQuestion(target, values)
  if (!known && alwaysKnown.includes(target.kind))
    return { result: 'refused', reason: `Flab knows no such ${kind}.` }
  const title = visibly(action.title)
  const others = action.from === tool.name ? '' : ` The tool in ${folderNamed(action.from)} does it.`
  const agreed = await askIn(hold, {
    title: known ? `${title}: ${quoted(known)}?` : `${title}?`,
    text: `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to do this to ${thing}.${others}`,
    exactly: action.name,
    more,
    yes: title,
    no: 'Don’t do it',
    line: {
      would: `do ${quoted(action.title)} to ${thing}`,
      text: others.trim() || undefined,
    },
  })
  return agreed ? { agreed } : { result: 'declined' }
}

// How much room there is

const phone = new MediaQuery('width < 760px')
const tight = new MediaQuery('width < 1000px')
/**
 * What a person sees, without the keyboard of a phone. Not every browser makes the page smaller when
 * it opens, and then the field to write in would be behind it.
 */
let visible = $state<number>()
const low = $derived((visible ?? innerHeight) < 480)
/** So little that only the panel fits. */
const cramped = $derived(phone.current && low)

function measure() {
  const { height = innerHeight, scale = 1 } = visualViewport ?? {}
  // Someone who enlarges the page sees less of it, and it stays as it is.
  visible = scale > 1.01 ? undefined : height
}
$effect(() => {
  measure()
  visualViewport?.addEventListener('resize', measure)
  return () => visualViewport?.removeEventListener('resize', measure)
})

const position = $derived.by(() => {
  if (phone.current) return 'phone'
  const { value } = navigation
  return tight.current && value === 'side' ? 'narrow' : value
})
/** Without the page of one repository, which is reached by choosing it. */
/** In your order, without the page of one repository and Tools. */
const ordered = $derived.by(() => {
  const rank = (id: string) => {
    const at = order.order.indexOf(id)
    return at < 0 ? order.order.length : at
  }
  return workspaces
    .filter(({ id }) => id !== 'repository' && id !== 'tools')
    .toSorted((a, b) => rank(a.id) - rank(b.id))
})
/** Today if all are hidden, such as when the only other one is gone. */
const shownOnes = $derived.by(() => {
  const all = ordered.filter(({ id }) => !order.hidden.includes(id))
  return all.length > 0 ? all : ordered.filter(({ id }) => id === 'today')
})
const places = $derived(workspaces.filter(({ id }) => id !== 'repository'))
const reachable = $derived(
  position === 'phone'
    ? shownOnes.slice(0, 3)
    : [...shownOnes, ...workspaces.filter(({ id }) => id === 'tools')],
)
$effect(() => {
  const inBar = new Set(reachable.map(({ id }) => id))
  const others = position === 'phone' ? places.filter(({ id }) => !inBar.has(id)) : []
  elsewhere.say(others.map(({ id, title }) => ({ title, count: waitingAt(id) })))
})
const opensOn = $derived(shownOnes[0]?.id ?? 'today')
let landed = $state(false)
$effect(() => {
  if (!taken || !files.value) return
  const first = opensOn
  localStorage.setItem('opens-on', first)
  // Once, if the address said nothing and nobody has gone anywhere.
  if (!untrack(() => landed) && !openedAt && location.hash === '') {
    untrack(() => {
      current = first
      if (!visited.includes(first)) visited.push(first)
    })
  }
  landed = true
})

/** The panel of a tool that the person just kept, by its workspace. */
let bringToFront = $state.raw<{ id: string; tool: string; turn: number }>()
$effect(() => {
  const wanted = bringToFront
  if (!wanted || current !== wanted.id) return
  const room = rooms.find(({ workspace }) => workspace.id === wanted.id)
  const view = views.get(wanted.id)
  const slot = room?.board.slots.find(({ tool }) => tool.name === wanted.tool)
  if (!view || !slot || (room?.workspace.yours?.turn ?? 0) < wanted.turn) return
  bringToFront = undefined
  view.show(slot.id)
})

/** Arranges this workspace as soon as Flab says what was just sent. */
let arrangeNext = $state.raw<{ id: string; turn: number }>()
$effect(() => {
  const wanted = arrangeNext
  if (!wanted || current !== wanted.id) return
  const room = rooms.find(({ workspace }) => workspace.id === wanted.id)
  const view = views.get(wanted.id)
  if (!view || (room?.workspace.yours?.turn ?? 0) < wanted.turn) return
  arrangeNext = undefined
  void tick().then(() => view.arrange())
})

/** What the person began from, to copy. */
let copyFrom = $state('')
function newWorkspace(from = '') {
  copyFrom = from
  dialog = 'new-workspace'
}

async function makeWorkspace({ title, name, icon, from }: { title: string; name?: string; icon: string; from: string }) {
  const example = from.startsWith('example:') ? from.slice('example:'.length) : undefined
  const room = rooms.find(({ workspace }) => workspace.id === from)
  const copied = room?.board.arrangement()
  const id = await api.newWorkspace?.({
    title,
    ...(name && { name }),
    ...(icon && { icon }),
    ...(example && { example }),
    ...(copied && {
      from,
      flows: room?.workspace.layout?.flows === true,
      joined: room?.workspace.layout?.joined === true,
      to: { base: 'new', columns: forCore(copied.columns), phone: copied.phone },
      opened: copied.opened,
    }),
  })
  if (!id) return
  closed('new-workspace')
  // One that is a copy is there to look at first.
  if (!copied && !example) arrangeNext = { id, turn: 1 }
  coming = id
  location.hash = id
}

async function removeWorkspace(id: string) {
  const room = rooms.find(({ workspace }) => workspace.id === id)
  if (!room) return
  if (!room.workspace.made) return openFile(id, 'remove')
  const was = current
  if (was === id) await goTo(shownOnes.find((one) => one.id !== id)?.id ?? 'today')
  try {
    await api.removeWorkspace?.(id, false)
  } catch (error) {
    if (was === id) await goTo(id)
    throw error
  }
  if (arranger?.on === id) arranger.done()
}

/** Whether the file of your repository takes the place of Flab's own here. */
async function useFile(id: WorkspaceId, use: boolean) {
  try {
    await api.useWorkspace?.(id, use)
  } catch (error) {
    const what = use ? 'use the file' : 'show its own one'
    said = `Flab couldn’t ${what}. ${error instanceof Error ? error.message : ''}`
  }
}

/** Workspaces with a panel that was being made with the form, and isn't saved. */
const making = new SvelteSet(
  Object.keys(localStorage).flatMap((key) =>
    key.startsWith('panel form for ') ? [key.slice('panel form for '.length)] : [],
  ),
)

/** To the form for a panel, which puts it into this workspace at this place. */
function makePanel(id: string, spot: Spot | undefined) {
  if (spot) localStorage.setItem(`make panel ${id}`, JSON.stringify(spot))
  location.hash = `tools/new/${id}`
}

/** Puts a panel that was made into the workspace that it was made for, as yours. */
async function putPanel(id: string, made: MadePanel) {
  const room = rooms.find(({ workspace }) => workspace.id === id)
  if (!room?.workspace.layout) throw new Error('This workspace isn’t there any more.')
  const { workspace, board } = room
  const { columns, phone, opened } = board.arrangement()
  // A change of one that is there needs no second panel.
  if (made.first && panelsIn(columns).some(({ tool }) => tool === `local/${made.name}`)) {
    bringToFront = { id, tool: `local/${made.name}`, turn: 0 }
    toolsPath = []
    location.hash = id
    return
  }
  const taken = new Set(
    [...panelsIn(columns), ...panelsIn(workspace.base?.columns ?? [])].map((panel) => panel.id),
  )
  let panel = made.name
  for (let n = 2; taken.has(panel); n++) panel = `${made.name}-${n}`
  const tool = made.entry ? `local/${id}.${panel}` : `local/${made.name}`
  const inputs = board.saidWhenAdded({ inputs: made.inputs, selects: made.selects } as unknown as Tool)
  const added = { id: panel, tool, height: 1, inputs, key: '', opened: true }
  let spot: Spot = { edge: 'right' }
  try {
    spot = JSON.parse(localStorage.getItem(`make panel ${id}`) ?? 'null') ?? spot
  } catch {
    // As without one.
  }
  const how = { flat: workspace.layout?.flows === true }
  const talks = ({ tool }: FilePanel) => tools.some(({ name, talks }) => name === tool && talks)
  let next = made.first
    ? addInSight(columns, added, made.wide === true, talks, how)
    : add(columns, added, spot, how)
  if (next === columns) next = add(columns, added, { edge: 'right' }, how)
  const turn = workspace.yours?.turn ?? 0
  await api.arrange?.(id, {
    seen: turn,
    to: {
      base: workspace.yours?.base ?? workspace.base?.revision ?? 'new',
      columns: forCore(next),
      phone: made.first ? [panel, ...phone] : [...phone, panel],
    },
    opened: [...opened, panel],
    ...(made.entry && { own: { [panel]: { id: panel, ...made.entry } } }),
  })
  localStorage.removeItem(`make panel ${id}`)
  // Who asked for it in a conversation goes on there. Its place can be changed as that of any other.
  if (made.first) {
    bringToFront = { id, tool, turn: turn + 1 }
    // The preview has done its work.
    toolsPath = []
  } else arrangeNext = { id, turn: turn + 1 }
  location.hash = id
}

// Commands, settings and other dialogs

let dialog = $state<
  | 'commands'
  | 'finder'
  | 'start'
  | 'check'
  | 'new-work'
  | 'links'
  | 'attach'
  | 'notes'
  | 'eod'
  | 'eod-form'
  | 'workspace-file'
  | 'new-workspace'
  | 'workspaces'
>()
/** What the list of all conversations looks for when it opens. */
let findWords = $state('')
/** The pull request to check here, or a branch that the person names. `answer` as in `startFrom`. */
let checking = $state.raw<{ ticket?: Ticket; answer?: (started: boolean) => void }>({})
/** What the form for the end of the day begins with. */
let eodOwn = $state.raw<EndOfDay['own']>()
/** The work item that the new one of the field is below. */
let newBelow = $state.raw<Work>()
/** The work item whose links are open. `answer` hears whether they were changed. */
let linksOf = $state.raw<{ work: Work; answer?: (changed: boolean) => void }>()
/** The work item whose notes of products are open. */
let attachedOf = $state.raw<{ work: Work; answer?: (changed: boolean) => void }>()
/** What was typed into that form and not added, by the id of the item. */
const linkWords = new Map<string, LinkWords>()
/** The goal whose notes are open. `answer` hears whether something was changed. */
let notesOf = $state.raw<{ work: Work; show: NotesShow; answer?: (changed: boolean) => void }>()
type NotesShow = 'text' | 'writers' | 'versions'
/** The next new conversation works on this. */
let workOnNext = $state.raw<Work>()
/** A tool wants to start a run from this. `answer` hears whether the person did. */
let startFrom = $state.raw<{ work: Work; answer(started: boolean): void }>()
/** What the person wrote for a new work item before they closed the field, or the window. */
let unfinished = $state(unsent('unsent work', ''))
$effect(() => keepUnsent('unsent work', unfinished, ''))
/** The same for a run that wasn't started. */
let unstarted = $state(unsent('unsent run', nothingUnstarted()))
$effect(() => keepUnsent('unsent run', unstarted, nothingUnstarted()))
let asking = $state.raw<Asking>()
/** An action whose command the person has to allow first. */
let allowing = $state.raw<ActionAsks & { answer(yes: boolean): void }>()
/** When tools opened or did something lately. */
let askedAt: number[] = []

const entries = <T extends string>(choices: Record<T, string>) =>
  Object.entries(choices) as [T, string][]

/** The folder tells two tools with the same title apart. */
const nameOf = (tool: Tool) =>
  tools.some((other) => other !== tool && other.title === tool.title)
    ? `${tool.title} (${folderOf(tool)})`
    : tool.title

const settingsPart = (part: string) => () => void goTo(`settings/${part}`)
const toolsPage = (page: string) => () => {
  location.hash = `tools/${page}`
}

/** Only what is in the Flab repository itself can be changed there. */
const isMine = (tool: Tool) =>
  tool.from !== 'flab' && tool.folder === `${local.value?.folder}/${nameIn(tool.name)}`

/** The conversation of this computer that the workspace in front shows. */
const talkInFront = $derived.by(() => {
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  const slot = board?.talking()
  const ref = slot && board?.talk(slot)
  return ref && !isThere(ref) ? ref : undefined
})

const commands = $derived<Command[]>([
  {
    label: 'New conversation',
    group: 'Conversation',
    keys: chosenKeys.of('new_conversation'),
    run: () => showTalk(null),
  },
  { label: 'New work item', group: 'Work', keys: chosenKeys.of('new_work'), run: () => newWork() },
  ...(api.ready
    ? [{ label: 'Setup', group: 'Flab', words: 'get ready', run: () => goTo('setup') }]
    : []),
  { label: 'New product note', group: 'Work', run: () => void editNote({}) },
  { label: 'Find or delete conversations', group: 'Conversation', words: 'all old search', run: () => findTalk('') },
  { label: 'Look at this repository with me', group: 'Conversation', run: () => lookAt(product?.name) },
  ...(Object.keys(SET_UP) as SetUp[]).map((what) => ({
    label: SET_UP[what].command,
    group: 'Conversation',
    run: () => askAgent(what),
  })),
  ...(askingTalks.value ?? []).map(({ ref, title }) => ({
    label: `Answer in “${visibly(title)}”`,
    group: 'Conversation',
    run: () => showTalk(ref),
  })),
  ...(talkInFront
    ? [
        {
          label: 'Put this conversation on a work item',
          group: 'Conversation',
          run: () => workOnFor(talkInFront),
        },
        {
          label: 'Ask on the side',
          group: 'Conversation',
          words: 'second conversation branch question fork',
          run: async () => {
            const slot = panelOf(talkInFront)
            const why = slot && whyNot(await askAside(slot.id))
            if (why) said = why
          },
        },
        {
          label: 'Go back to your last message',
          group: 'Conversation',
          words: 'undo revert rewind files',
          run: () => atLastMessage(talkInFront, goBackTo),
        },
        {
          label: 'Go on from your last message in a new conversation',
          group: 'Conversation',
          words: 'fork branch',
          run: () => atLastMessage(talkInFront, goOnAside),
        },
        {
          label: 'Commit, push or open a pull request',
          group: 'Conversation',
          words: 'git branch github checks',
          run: () => commitFor(talkInFront),
        },
        {
          label: 'Show or hide the terminal',
          keys: chosenKeys.of('terminal'),
          group: 'Conversation',
          words: 'shell console',
          run: toggleTerminal,
        },
      ]
    : []),
  { label: 'Start a run', group: 'Run', run: startRun },
  ...rooms.flatMap(({ workspace: { id, title, yours, settings, file, offered } }) => {
    if (id !== current || !canSave) return []
    const command = (label: string, mode: 'save' | 'history') => ({ label, group: 'Workspace', run: () => openFile(id, mode) })
    return [
      ...(yours?.columns || Object.keys(settings ?? {}).length > 0
        ? [command(`Save “${title}” to the file`, 'save')]
        : []),
      ...((file && !file.made) || offered ? [command(`History of the file of “${title}”`, 'history')] : []),
    ]
  }),
  ...(products.value?.length
    ? [{ label: 'Check a branch here', group: 'Run', run: () => checkHere() }]
    : []),
  ...(followable.value ?? []).map(({ ref, title }) => ({
    label: `Agents on ${visibly(title)}`,
    group: 'Connection',
    run: () => followConnection(ref),
  })),
  ...(api.edits
    ? [
        { label: 'Ask an agent for a tool', group: 'Tool', run: toolsPage('ask') },
        { label: 'Make a panel', group: 'Tool', run: toolsPage('new') },
        ...tools.filter(isMine).map((tool) => ({
          label: `Ask for a change in ${nameOf(tool)}`,
          group: 'Your tool',
          run: toolsPage(`change/${nameIn(tool.name)}`),
        })),
      ]
    : []),
  ...(api.connections
    ? [{ label: 'Connections', group: 'Settings', run: settingsPart('connections') }]
    : []),
  { label: 'Appearance', group: 'Settings', words: 'theme look', run: settingsPart('look') },
  ...(api.ready
    ? [
        { label: 'Products', group: 'Settings', words: 'checks', run: settingsPart('products') },
        { label: 'Engines', group: 'Settings', words: 'model', run: settingsPart('engines') },
        { label: 'Your day', group: 'Settings', words: 'daily file', run: settingsPart('day') },
        { label: 'Flab repository', group: 'Settings', words: 'git', run: settingsPart('repository') },
        { label: 'Keys', group: 'Settings', words: 'keyboard shortcuts', run: settingsPart('keys') },
      ]
    : []),
  ...(!safe && arranger && rooms.some(({ workspace }) => workspace.id === current && workspace.layout)
    ? [
        {
          label: 'Arrange this workspace',
          group: 'Workspace',
          run: () => views.get(current)?.arrange(),
        },
      ]
    : []),
  ...rooms
    .filter(({ workspace: { id, yours } }) => !safe && id === current && yours?.before && !yours.columns)
    .map(({ workspace }) => ({
      label: 'Bring back how you arranged it',
      group: 'Workspace',
      run: () => void arrange(workspace, { undo: true }),
    })),
  ...(!safe && api.newWorkspace
    ? [
        { label: 'New workspace', group: 'Workspace', run: () => newWorkspace() },
        { label: 'Workspaces', group: 'Workspace', run: () => (dialog = 'workspaces') },
      ]
    : []),
  ...places.map(({ id, title }) => ({
    label: `Go to ${title}`,
    group: 'Workspace',
    waiting: waitingAt(id),
    run: () => goTo(id),
  })),
  // The first way to a goal: these are there for whatever work item is in front.
  ...inFront
    .filter(({ ref }) => ref.kind === 'flab/work')
    .flatMap(({ ref, name }) => [
      {
        label: `Add a work item below “${name}”`,
        group: 'Work',
        run: () => forWork(ref, newWork),
      },
      { label: `Links of “${name}”`, group: 'Work', run: () => forWork(ref, openLinks) },
      { label: `Notes of “${name}”`, group: 'Work', run: () => forWork(ref, openNotes) },
      {
        label: `Notes of products on “${name}”`,
        group: 'Work',
        run: () => forWork(ref, openAttached),
      },
      {
        label: `Map of what works on “${name}”`,
        group: 'Work',
        run: () => followWork(ref),
      },
      {
        label: `New conversation on “${name}”`,
        group: 'Conversation',
        run: () => forWork(ref, workOn),
      },
    ]),
  ...inFront.flatMap(({ name, pull }) =>
    pull ? [{ label: `Check it here: ${name}`, group: 'Run', run: () => checkHere(pull) }] : [],
  ),
  ...inFront.flatMap(({ ref, kind, name, actions }) =>
    actions.map((action) => ({
      label: `${visibly(action.title)}: ${name}`,
      group: kind,
      run: () => act(action, ref),
    })),
  ),
  ...tools.flatMap((tool) => {
    const where = whereToOpen()
    const group = tool.from === 'flab' ? 'Tool' : tool.from === 'added' ? 'Added tool' : 'Your tool'
    const open = { label: `Open ${nameOf(tool)}`, group, run: () => openTool(tool) }
    const board = rooms.find(({ workspace }) => workspace.id === where)?.board
    if (board?.openAlready(tool) === undefined) return [open]
    const run = () => openTool(tool, undefined, where, false, true)
    return [open, { label: `Another ${nameOf(tool)}`, group, run }]
  }),
  ...entries(themeChoices).map(([value, name]) => ({
    label: value === 'system' ? 'Theme: follow the system' : `Theme: ${name}`,
    group: 'Theme',
    run() {
      themeSetting.value = value
    },
  })),
  ...entries(navigationChoices).map(([value, name]) => ({
    label: `Navigation: ${name.toLowerCase()}`,
    group: 'Navigation',
    run() {
      navigation.value = value
    },
  })),
  ...(api.endOfDay ? [{ label: 'eod', group: 'End of the day', run: runEod }] : []),
  { label: 'Settings', group: 'Flab', run: () => goTo('settings') },
])

/** Without one of your own, it opens the form. */
async function runEod() {
  const found = await api.endOfDay?.read().catch(() => undefined)
  // Another dialog can have been opened while Flab looked.
  if (!dialog) dialog = found && !found.own ? 'eod-form' : 'eod'
}

async function forWork(ref: Ref, then: (work: Work) => unknown) {
  const work = (await readOnce(ref).catch(() => undefined)) as Work | undefined
  if (work) await then(work)
}

/** Opens the form for the end of the day, with yours if you have one. */
async function setUpEod() {
  const found = await api.endOfDay?.read().catch(() => undefined)
  if (dialog) return
  eodOwn = found?.own
  dialog = 'eod-form'
}

function findTalk(words: string) {
  findWords = words
  dialog = 'finder'
}

/** What had the keyboard before a dialog opened. */
let before: Element | null = null

function openCommands() {
  if (!dialog) before = withKeyboard()
  dialog = 'commands'
  inFront = []
  const board = rooms.find(({ workspace }) => workspace.id === current)?.board
  if (board) void thingsIn(board, board.slots).then((things) => (inFront = things))
}

/** A tool that keeps asking must leave you time to close it, so twice in three seconds is all. */
async function openCommandsFromTool() {
  await seenClosed()
  if (mayInterrupt()) openCommands()
}

function newWork(below?: Work) {
  if (!dialog) before = withKeyboard()
  newBelow = below
  dialog = 'new-work'
}

async function newWorkFromTool(below?: Ref) {
  await seenClosed()
  if (!below) {
    if (mayInterrupt()) newWork()
    return
  }
  const work = (await readOnce(below).catch(() => undefined)) as Work | undefined
  if (work && mayInterrupt()) newWork(work)
}

function wordsFor({ ref }: Work) {
  const words = linkWords.get(ref.id) ?? { url: '', title: '' }
  linkWords.set(ref.id, words)
  return words
}

function openLinks(work: Work, answer?: (changed: boolean) => void) {
  if (!dialog) before = withKeyboard()
  linksOf = answer ? { work, answer } : { work }
  dialog = 'links'
}

function openAttached(work: Work, answer?: (changed: boolean) => void) {
  if (!dialog) before = withKeyboard()
  attachedOf = answer ? { work, answer } : { work }
  dialog = 'attach'
}

function openNotes(work: Work, show: NotesShow = 'text', answer?: (changed: boolean) => void) {
  if (!dialog) before = withKeyboard()
  notesOf = { work, show, ...(answer && { answer }) }
  dialog = 'notes'
}

/** The form for a new conversation, which says what it will work on. Nothing is sent. */
async function workOn(work: Work) {
  // Another one each time, also for the same item: what goes out now keeps its own.
  workOnNext = { ...work }
  await showTalk(null)
  await goalCards.add(work)
}

/** A tool asks for a form of Flab's about a work item. The person says yes there, or closes it. */
async function formForTool(
  tool: Tool,
  action: string,
  target: Ref,
  values?: ActionValues,
): Promise<ActionResult> {
  const work = (await readOnce(target).catch(() => undefined)) as Work | undefined
  if (target.kind !== 'flab/work' || !work) {
    return { result: 'refused', reason: 'There is no such work item.' }
  }
  if (tool.from === 'flab' ? isBusy() : !mayInterrupt()) return { result: 'declined' }
  if (action === 'flab/conversation.start') {
    await workOn(work)
    return { result: 'done' }
  }
  const show = values?.show === 'writers' || values?.show === 'versions' ? values.show : 'text'
  const changed = await new Promise<boolean>((answer) => {
    if (action === 'flab/work.notes') openNotes(work, show, answer)
    else if (action === 'flab/work.attach') openAttached(work, answer)
    else openLinks(work, answer)
  })
  return { result: changed ? 'done' : 'declined' }
}

function madeWork({ ref, title, look_again }: Work) {
  const when = readWhen(look_again)
  sayOf(
    `“${visibly(title)}” is in your work.${when ? ` Look at it again on ${when.words}.` : ''}`,
    ref,
  )
}

const isBusy = () =>
  Boolean(
    dialog || asking || allowing || menu || shownThing || factorySave?.isOpen() || talk.forms.size ||
      noteForm.open,
  )
let factorySave = $state<ReturnType<typeof FactorySave>>()

/**
 * A dialog closes at once, and says so only when the page is drawn next. Until then it counts as
 * open although nobody sees it, and a press of the person would be declined without a word. So
 * whoever was asked to open something waits for that. Not for ever: not everything busy is a dialog.
 */
async function seenClosed() {
  const until = performance.now() + 5_000
  while (isBusy() && !document.querySelector('dialog[open]') && performance.now() < until)
    await new Promise((resolve) => setTimeout(resolve, 20))
}

/** The plan of the commit is the question here. */
async function saveFactory(tool: Tool, target: Ref, values: ActionValues | undefined) {
  if (tool.from === 'flab' ? isBusy() : !mayInterrupt()) return { result: 'declined' } as const
  before = withKeyboard()
  const result = await factorySave?.save(tool.title, target, values)
  giveBack()
  return result ?? ({ result: 'declined' } as const)
}

/** The form, and then the note that was committed. */
async function editNote(of: NoteWish, stays = false) {
  const saved = await writeNote(of)
  if (saved === null) return false
  const words = `The note ${visibly(saved)} is committed.`
  const ref: Ref = { connection: 'local', kind: 'flab/note', id: saved }
  if (stays) sayOf(words, ref)
  else {
    said = words
    await showNote(ref)
  }
  return true
}

/** A tool asks for the form. Only the person can commit there. */
/** The form for a new panel, begun with what a block of an answer shows. Only the person saves. */
async function panelForTool(values: Record<string, string | number> = {}): Promise<ActionResult> {
  const draft = panelFrom(values)
  if (!draft) return { result: 'refused', reason: 'This isn’t what a panel can show.' }
  if (isBusy()) return { result: 'declined' }
  if (sessionStorage.getItem(newPanelPlace) !== null) {
    const agreed = await ask({
      title: 'Start a panel with this instead?',
      text: 'The form for a new panel has one that you haven’t saved. It would be gone.',
      yes: 'Start with this one',
      no: 'Keep mine',
    })
    if (!agreed) return { result: 'declined' }
    sessionStorage.removeItem(newPanelPlace)
  }
  seedPanel(draft)
  location.hash = 'tools/new'
  return { result: 'done' }
}

async function noteForTool(
  tool: Tool,
  target: Ref,
  values: Record<string, unknown> = {},
): Promise<ActionResult> {
  if (target.kind !== 'flab/note') return { result: 'refused', reason: 'This needs a note.' }
  if (tool.from === 'flab' ? isBusy() : !mayInterrupt()) return { result: 'declined' }
  const of = target.id.startsWith('+')
    ? { product: target.id.slice(1) }
    : { product: target.id.split('/')[0], name: target.id.split('/')[1] }
  const { renamed_from: was, renamed_to: now } = values
  const moved =
    typeof was === 'string' && typeof now === 'string' ? { from: was, to: now } : undefined
  // Only a new one can begin with something: nothing of a tool's goes into one that is there.
  const begins = Object.fromEntries(
    (of.name ? [] : (['title', 'text', 'question', 'options', 'answer', 'from'] as const))
      .filter((field) => typeof values[field] === 'string')
      .map((field) => [field, values[field] as string]),
  )
  // One that was kept from what a panel shows: the person goes on there, and it isn't opened over it.
  const isKept = Object.keys(begins).length > 0
  return { result: (await editNote({ ...of, ...begins, moved }, isKept)) ? 'done' : 'declined' }
}

/** "Still right": changes one line of the note and commits it. */
async function confirmForTool(tool: Tool, target: Ref, way: Way): Promise<ActionResult> {
  const { confirmNote } = api
  if (target.kind !== 'flab/note') return { result: 'refused', reason: 'This needs a note.' }
  const note = (await readOnce(target).catch(() => undefined)) as ProductNote | undefined
  if (!confirmNote || !note?.base || !note.may_confirm) {
    return { result: 'refused', reason: 'There is nothing to confirm in this note.' }
  }
  const changed = (note.changed ?? []).map(({ path, now }) => (now ? `${path}, now ${now}` : path))
  const declined = await askOr({
    title: `Is ${quoted(note.title)} still right?`,
    text: `Flab writes into the note that it is right with the files as they are now, and commits that line. The tool ${quoted(tool.title)} asks for this.`,
    exactly: changed.length ? visibly(changed.join('\n')) : undefined,
    yes: 'Still right',
    no: 'Not now',
    line: {
      would: `say that the note ${quoted(note.title)} is still right`,
      text: 'Flab writes into the note that it is right with the files as they are now, and commits that line.',
    },
  }, way)
  if (declined) return declined
  try {
    const [product = '', name = ''] = target.id.split('/')
    await confirmNote(product, name, note.base)
    const result = { result: 'done' } as const
    if (way.now) sayAfter(await doneBy('flab/note.confirm', target, {}))(result)
    return result
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error)
    said = `The note isn’t confirmed. ${visibly(reason)}`
    return { result: 'refused', reason }
  }
}

function mayInterrupt() {
  if (isBusy()) return false
  const now = performance.now()
  askedAt = askedAt.filter((time) => now - time < 3_000)
  // It may have been a press of the person, so it doesn't just do nothing.
  if (askedAt.length === 2) {
    tooSoon = { time: now, said: '' }
    said = whatTheyDid()
    return false
  }
  if (tooSoon && said === tooSoon.said) said = undefined
  tooSoon = undefined
  askedAt.push(now)
  return true
}

/** When a tool wanted more than Flab lets it do at once, and what Flab said then. */
let tooSoon: { time: number; said: string } | undefined

/** What tools did a moment ago, all of it, and also whether something didn't happen. */
function whatTheyDid() {
  const isRecent = ({ time }: { time: number }) => performance.now() - time < 3_000
  lately = lately.filter(isRecent)
  const words = lately.map(({ words }) => words)
  if (!tooSoon || !isRecent(tooSoon)) return words.join(' ')
  const not = words.length > 0 ? 'What it wanted after that didn’t happen' : 'Nothing happened'
  const why =
    'a tool can do or open something at most twice in three seconds. Press again in a moment.'
  tooSoon.said = [...words, `${not}: ${why}`].join(' ')
  return tooSoon.said
}

/** Where the first product is added, for what can't go on without one. */
function toAddProduct() {
  if (api.ready) openSetup('add-product')
  else void goTo('runs')
}

/** The factory that a first run begins with. */
let startWith = $state<string>()

/** Not while they are still being read: the form waits for them. */
const isWithoutProduct = () => products.value?.length === 0 || hasNoProducts()

function startRun() {
  if (isWithoutProduct()) return toAddProduct()
  if (!dialog) before = withKeyboard()
  dialog = 'start'
}

/** Flab's own form is the question here: the person chooses the rest, and starts the run. */
async function startForTool(tool: Tool, target: Ref): Promise<ActionResult> {
  const work = (await readOnce(target).catch(() => undefined)) as Work | undefined
  if (target.kind !== 'flab/work' || !work) {
    return { result: 'refused', reason: 'There is no such work item.' }
  }
  if (isWithoutProduct()) {
    return { result: 'refused', reason: 'There is no product yet. Add one in Setup.' }
  }
  // Flab's own tools ask only when somebody presses the button, also soon after another question.
  if (tool.from === 'flab' ? isBusy() : !mayInterrupt()) return { result: 'declined' }
  before = withKeyboard()
  const started = await new Promise<boolean>((answer) => {
    startFrom = { work, answer }
    dialog = 'start'
  })
  return { result: started ? 'done' : 'declined' }
}

/** Why the list of products can't be read, while none was ever read. */
function whyNoProducts() {
  if (products.value !== undefined || products.problem === undefined) return undefined
  return hasNoProducts() ? undefined : String(products.problem)
}

// A form for a run or a check was opened before the products were read, and there is none.
$effect(() => {
  if ((dialog !== 'start' && dialog !== 'check') || !isWithoutProduct()) return
  untrack(() => {
    startFrom?.answer(false)
    startFrom = undefined
    startWith = undefined
    checking.answer?.(false)
    checking = {}
    dialog = undefined
    toAddProduct()
  })
})

function checkHere(ticket?: Ticket, answer?: (started: boolean) => void) {
  if (isWithoutProduct()) return toAddProduct()
  if (!dialog) before = withKeyboard()
  checking = { ...(ticket && { ticket }), ...(answer && { answer }) }
  dialog = 'check'
}

/** Flab's own form is the question here: it says whose code it is, and only the person starts it. */
async function checkForTool(tool: Tool, target: Ref): Promise<ActionResult> {
  const pull = await pullOf(target)
  if (!pull) return { result: 'refused', reason: notCheckedHere }
  if (isWithoutProduct()) {
    return { result: 'refused', reason: 'There is no product yet. Add one in Setup.' }
  }
  if (tool.from === 'flab' ? isBusy() : !mayInterrupt()) return { result: 'declined' }
  before = withKeyboard()
  const started = await new Promise<boolean>((answer) => checkHere(pull, answer))
  return { result: started ? 'done' : 'declined' }
}

/**
 * Asks the person. Without room for another question, the answer is no. `theyBegan`: it is about
 * what they just pressed in Flab itself.
 */
function ask(question: Omit<Asking, 'answer'>, theyBegan = false) {
  if (asking || allowing || (!theyBegan && !mayInterrupt())) return Promise.resolve(false)
  before = withKeyboard()
  return new Promise<boolean>((resolve) => {
    asking = {
      ...question,
      answer(agreed) {
        asking = undefined
        giveBack()
        resolve(agreed)
      },
    }
  })
}

/** Shows the command of an action before it runs for the first time. The rest is as for `ask`. */
function allowCommand(asks: ActionAsks, theyBegan: boolean) {
  if (asking || allowing || (!theyBegan && !mayInterrupt())) return Promise.resolve(false)
  before = withKeyboard()
  return new Promise<boolean>((resolve) => {
    allowing = {
      ...asks,
      answer(yes) {
        allowing = undefined
        giveBack()
        resolve(yes)
      },
    }
  })
}

/** A question, and how a preview says the same: `would` goes on after "It would". */
type Question = Omit<Asking, 'answer'> & { line?: Partial<Would> & Pick<Would, 'would'> }

/** In a dialog, or for a preview in a line of its panel, which has all that the dialog says. */
function askIn(hold: Hold | undefined, { line, ...question }: Question, theyBegan = false) {
  if (!hold) return ask(question, theyBegan)
  const { title, text, exactly, more, yes, press } = question
  return hold({ would: title, text, exactly, more, yes, press, ...line })
}

/**
 * How the person agrees to what a tool wants: `hold` is the line of a preview, and with `now` their
 * press in the tool was all of it. Without either, a dialog asks: Flab can't tell for certain in every
 * browser that somebody pressed something in the tool.
 */
interface Way {
  hold?: Hold | undefined
  /** False if there is no room for it now. */
  now?: (() => boolean) | undefined
}

/** Nothing if the person agreed. */
async function askOr(question: Question, { hold, now }: Way): Promise<ActionResult | undefined> {
  return (now ? now() : await askIn(hold, question)) ? undefined : { result: 'declined' }
}

/** There can be many reasons for work in one of these. Anything else becomes one work item. */
const withManyItems = ['flab/run', 'flab/evidence', 'flab/product', 'flab/work']

/** Items that were made from a ticket before Flab had connections say this kind. */
const kindsOfTickets = ['flab/ticket', 'tickets/ticket']

/**
 * Offers to open the work item that was made from this, if there is one. A ticket is the same one if
 * its address is, because two trackers can have tickets with the same id.
 */
async function openInstead(
  { kind, id }: Ref,
  url: unknown,
  theyBegan = false,
  hold?: Hold,
): Promise<ActionResult | undefined> {
  if (withManyItems.includes(kind)) return
  const reader = api.reader('flab', () => {})
  const all = await reader.list('flab/work', null).catch(() => [])
  reader.close()
  const isSame = ({ source }: Work) => {
    if (!source) return false
    if (kind === 'flab/ticket') return kindsOfTickets.includes(source.kind) && source.url === url
    return source.kind === kind && source.id === id
  }
  const known = (all as Work[]).find(isSame)
  if (!known) return
  const question = {
    title: 'There is a work item for this already',
    text: `${quoted(known.title)} is ${known.state}. Flab doesn’t make a second one from this:`,
    exactly: id,
    yes: 'Open it',
    no: 'Close',
    line: { would: 'make a work item, and there is one for this already' },
  }
  const agreed = hold ? askIn(hold, question) : ask(question, theyBegan)
  if (await agreed) await showWork(known.ref)
  return { result: 'declined' }
}

/**
 * The text can be from anywhere. With a press in the tool, the item is made and Flab says its first
 * line. Without one, the person sees all of the text first.
 */
async function askForNewWork(
  tool: Tool,
  target: Ref,
  { text = '', product, url }: ActionValues,
  way: Way,
): Promise<ActionResult | undefined> {
  const { kind, id } = target
  if (!String(text).trim()) return { result: 'refused', reason: 'The work item has no text.' }
  if (kind === 'flab/day') {
    const day = (await readOnce({ ...target, id: 'today' }).catch(() => undefined)) as Day | undefined
    const task = day?.tasks.find(({ ref }) => ref.id === id)
    // An agent reads the text as the person's own words, so a tool can't put in others.
    if (task?.title !== text) {
      return { result: 'refused', reason: 'This isn’t a task in the daily file of today.' }
    }
  }
  if (kind === 'flab/ticket') {
    const ticket = (await readOnce(target).catch(() => undefined)) as Ticket | undefined
    // The item keeps the address, and it's what finds the item again.
    if (!ticket) return { result: 'refused', reason: outOfReach(kind) }
    if (ticket.url !== url)
      return { result: 'refused', reason: 'The `url` has to be the address of the ticket.' }
  }
  if (product && !(await productNamed(String(product)).catch(() => undefined)))
    return { result: 'refused', reason: 'Flab knows no such product.' }
  const { hold, now } = way
  if (now && !now()) return { result: 'declined' }
  const instead = await openInstead(target, url, now !== undefined, hold)
  if (instead || now) return instead
  const forProduct = product ? `, for the product ${quoted(String(product))}` : ''
  const answer = await askOr({
    title: 'Make this a work item?',
    text: `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to add this to your work${forProduct}. Nothing starts by itself.`,
    exactly: visibly(String(text)),
    more: {
      label: 'It will say that it was made from:',
      values: [`${titleOfKind(kind, adds)} ${id}`, url].filter((one) => typeof one === 'string' && one !== '').map((one) => ({ value: String(one) })),
    },
    yes: 'Make the work item',
    no: 'Don’t make it',
    line: { would: `add this to your work${forProduct}`, text: 'Nothing starts by itself.' },
  }, way)
  // Another tab or a program can have made it while the person was reading.
  return answer ?? openInstead(target, url, true, hold)
}

const fieldsOfWork = {
  text: 'Text',
  product: 'Product',
  part_of: 'Part of',
  next_step: 'Next step',
  waiting_for: 'Waiting for',
  look_again: 'Look again',
}

/** What a tool from the Flab repository wants to do to a work item, as Flab knows the item now. */
async function askForWork(
  tool: Tool,
  action: string,
  target: Ref,
  values: ActionValues,
  way: Way,
): Promise<ActionResult | undefined> {
  const work = (await readOnce(target).catch(() => undefined)) as Work | undefined
  if (target.kind !== 'flab/work' || !work) {
    return { result: 'refused', reason: 'There is no such work item.' }
  }
  const verb = { 'flab/work.close': 'Close', 'flab/work.reopen': 'Open again' }[action] ?? 'Change'
  // The title and not the id, which says nothing to a person.
  const above = String(values.part_of ?? '').trim()
  const read = above ? await readOnce({ ...target, id: above }).catch(() => undefined) : undefined
  const changes = Object.entries(fieldsOfWork).flatMap(([field, name]) => {
    const value = field === 'part_of' && read ? (read as Work).title : values[field]
    if (value === undefined) return []
    return { name, value: String(value) }
  })
  return askOr({
    title: `${verb}: ${quoted(work.title)}?`,
    text: `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to do this. What it said before stays in its history.`,
    more: verb === 'Change' ? { label: 'After that it says:', values: changes } : undefined,
    yes: verb === 'Change' ? 'Change it' : verb === 'Close' ? 'Close it' : 'Open it again',
    no: 'Leave it as it is',
    line: {
      would: `${verb === 'Open again' ? 'open' : verb.toLowerCase()} ${quoted(work.title)}${verb === 'Open again' ? ' again' : ''}`,
      text: 'What it said before stays in its history.',
    },
  }, way)
}

/** What a tool from the Flab repository wants to do to a run, as Flab knows the run now. */
async function askForOther(
  tool: Tool,
  action: string,
  target: Ref,
  values: ActionValues,
  way: Way,
): Promise<ActionResult | undefined> {
  // Before anything is read, so that the answer is the same for each thing of another kind.
  if (target.kind !== 'flab/run') return { result: 'refused', reason: 'This needs a run.' }
  let run: Run
  try {
    run = (await readOnce(target)) as Run
  } catch (error) {
    return { result: 'refused', reason: String(error) }
  }
  const who = `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to do this.`
  if (action === 'flab/run.resume') {
    if (run.state !== 'unknown') return { result: 'refused', reason: 'The run doesn’t need this.' }
    return askOr({
      title: `Go on with ${quoted(run.title)}?`,
      text: `${who} The run stopped without a result. Flab starts its current stage again.`,
      yes: 'Go on',
      no: 'Leave it',
      line: {
        would: `go on with ${quoted(run.title)}`,
        text: 'The run stopped without a result. Flab starts its current stage again.',
      },
    }, way)
  }
  const { question } = run
  const answer = question?.options.find((option) => option === values.answer)
  if (action !== 'flab/run.answer' || question?.id !== values.question || !answer) {
    return { result: 'refused', reason: 'The run doesn’t wait for this answer.' }
  }
  const { message } = values
  return askOr({
    title: `Answer ${quoted(answer)} for ${quoted(run.title)}?`,
    text: `${who} The stage ${quoted(question?.stage ?? '')} asks:`,
    exactly: visibly(question?.text ?? ''),
    more: message === undefined ? undefined : { label: 'With this message for the next worker:', text: visibly(String(message)) },
    yes: 'Send this answer',
    no: 'Don’t answer',
    line: {
      would: `answer ${quoted(answer)} to ${quoted(run.title)}`,
      text: `The stage ${quoted(question?.stage ?? '')} asks:`,
      yes: 'Answer it',
    },
    // An agent takes the message for the person's own words, so they see it before it goes there.
  }, tool.from === 'flab' || message === undefined ? way : { hold: way.hold })
}

/** What was done with a press in a tool, in Flab's words. */
interface Done {
  /** Such as `“Fix the login” is closed.` */
  words: string
  does: string
  go(): unknown
}

/** Words of somebody else that Flab says in one line. They can be as long as a tool likes. */

/** What Flab says after a tool did this, so that nothing happens unseen. */
async function doneBy(action: string, target: Ref, values: ActionValues): Promise<Done | undefined> {
  const back = (what: 'close' | 'reopen') => () => takeBack(what, target)
  const see = { does: 'Open it', go: () => openThing(target) }
  if (action === 'flab/run.answer' || action === 'flab/run.resume') {
    const title = await titleOf(target)
    const run = title ? named(title) : 'a run'
    return action === 'flab/run.resume'
      ? { words: `${title ? run : 'A run'} goes on.`, ...see }
      : { words: `You answered ${named(String(values.answer))} for ${run}.`, ...see }
  }
  const thing = (await readOnce(target).catch(() => undefined)) as { title?: string } | undefined
  // An id is what the tool says. Without a title there is no such thing, and Flab does nothing to it.
  const title = thing?.title ? named(thing.title) : 'It'
  switch (action) {
    case 'flab/work.close':
      return { words: `${title} is closed.`, does: 'Open it again', go: back('reopen') }
    case 'flab/work.reopen':
      return { words: `${title} is open again.`, does: 'Close it', go: back('close') }
    case 'flab/work.change':
      return { words: `${title} was changed.`, ...see }
    case 'flab/note.confirm':
      return { words: `${title} is still right, and that is committed.`, ...see }
    case 'flab/work.create':
      return {
        words: `${named(String(values.text).trim().split('\n')[0] ?? '')} is in your work.`,
        does: 'Open it',
        go: () => openMadeFrom(target, values.url),
      }
  }
}

/** The person takes back what they pressed in a tool. */
async function takeBack(what: 'close' | 'reopen', target: Ref) {
  const wanted = { name: `flab/work.${what}`, target, agreed: true }
  const { result, ...more } = await askFlab(api, null, wanted, async () => false)
  if (result === 'done') said = (await doneBy(wanted.name, target, {}))?.words
  else said = `That didn’t work. ${visibly(('reason' in more && more.reason) || 'Flab didn’t answer.')}`
}

/** Opens the newest work item that was made from this. */
async function openMadeFrom({ kind, id }: Ref, url: unknown) {
  const reader = api.reader('flab', () => {})
  const all = (await reader.list('flab/work', null).catch(() => [])) as Work[]
  reader.close()
  const its = all.filter(
    ({ source }) => source?.kind === kind && source.id === id && (!url || source.url === url),
  )
  const [newest] = its.toSorted((a, b) => (b.created ?? '').localeCompare(a.created ?? ''))
  if (newest) await showWork(newest.ref)
}

/** What tools did a moment ago. One press can do two things, and the person sees both. */
let lately: { words: string; time: number }[] = []

/** Hears how something ended that happened at once, and says it. */
function sayAfter(done: Done | undefined): (result: AddedActionResult) => void {
  return ({ result }) => {
    // The tool has the reasons. Only what may have happened is said here too.
    if (!done || (result !== 'done' && result !== 'unknown')) return
    const words =
      result === 'done' ? done.words : `Flab doesn’t know whether this happened: ${done.words}`
    lately.push({ words, time: performance.now() })
    const all = whatTheyDid()
    // With two, the button couldn't say which one it means.
    if (lately.length === 1 && result === 'done') say(all, done.does, done.go)
    else said = all
  }
}

/** The list can be a moment behind, right after a run was started. */
async function titleOf(run: Ref) {
  const known = runs.value?.find(({ ref }) => ref.id === run.id)
  if (known) return known.title
  const read = await readOnce(run).catch(() => undefined)
  return (read as RunSummary | undefined)?.title
}

/** A tool wants the person to say this. They see it in the field, and send it or not. */
function draftFor(tool: Tool, target: Ref, { text = '', instead }: ActionValues = {}): ActionResult {
  const refused = (reason: string): ActionResult => ({ result: 'refused', reason })
  const isOpen = [...talk.open.values()].some((ref) => ref && isSameRef(ref, target))
  if (target.kind !== 'flab/conversation' || !isOpen)
    return refused('This conversation isn’t open, so there is no field for it.')
  if (!String(text).trim()) return refused('The text is empty.')
  // What nobody sees would be sent too.
  // Where a tool of your own is, so that it can't pass for one of Flab's with the same title.
  const where = tool.from === 'flab' ? '' : ` in ${folderOf(tool)}`
  const from = `the tool ${quoted(tool.title)}${where}`
  // Without empty lines that would push a part of it out of sight.
  const asWritten = (words: string | number) =>
    exactly(String(words).trim())
      .replace(/[^\S\n]+$/gm, '')
      .replace(/\n{3,}/g, '\n\n')
  const before = instead === undefined ? undefined : asWritten(instead)
  const place = isThere(target) ? draftOf(target) : target.id
  // What the field means there goes first, such as an open question.
  const closed = [...talk.closed.values()].find((one) => one.place === place)
  if (closed) return refused(closed.why)
  return talk.drafts.suggest(place, asWritten(text), from, before)
    ? { result: 'done' }
    : refused('There is a text in the field already.')
}

/** "Stop" at one agent below the main one. It asks as little as answering a run does. */
async function stopAgentFor(
  tool: Tool,
  target: Ref,
  { agent = '' }: ActionValues = {},
  way: Way,
): Promise<ActionResult> {
  const refused = (reason: string): ActionResult => ({ result: 'refused', reason })
  if (target.kind !== 'flab/conversation' || isThere(target))
    return refused('Only an agent of a conversation on this computer can be stopped alone.')
  const id = String(agent)
  if (tool.from !== 'flab') {
    const conversation = (await readOnce(target).catch(() => undefined)) as Conversation | undefined
    const found = conversation?.agents?.find((one) => one.id === id)
    if (!found) return refused('There is no such agent.')
    const name = quoted(found.title || 'an agent')
    const instead = await askOr({
      title: `Stop ${name}?`,
      text: `The tool ${quoted(tool.title)} in ${folderOf(tool)} wants to do this. The agent stops, with those that it started. The others go on.`,
      yes: 'Stop it',
      no: 'Let it work',
      line: { would: `stop ${name}` },
    }, way)
    if (instead) return instead
  }
  const talked = await api.talks.stopAgent(target.id, id)
  if (talked.result === 'done') return { result: 'done' }
  if (talked.result === 'refused') return refused(talked.reason)
  return { result: 'unknown', reason: talked.reason }
}

/** Someone wrote a comment in a tool, or chose a passage there. It waits at the field, and then the keyboard is there. */
async function commentFor(
  tool: Tool,
  target: Ref,
  { key = '', title = '', text = '', comment, at }: ActionValues = {},
  page?: OnPage,
): Promise<ActionResult> {
  const refused = (reason: string): ActionResult => ({ result: 'refused', reason })
  const isOpen = [...talk.open.values()].some((ref) => ref && isSameRef(ref, target))
  if (target.kind !== 'flab/conversation' || !isOpen)
    return refused('This conversation isn’t open, so there is no field for it.')
  if (isThere(target)) return refused('It is elsewhere, and no comments can go there.')
  const words = {
    key: String(key),
    by: tool.name,
    title: exactly(String(title)).replace(/\s+/g, ' ').trim(),
    text: String(text),
    ...(comment !== undefined && { comment: String(comment).trim() }),
    ...(typeof at === 'number' && Number.isSafeInteger(at) && at >= 0 && { at }),
    ...(page && { page }),
  }
  if (!words.key || words.key.length > 500) return refused('Its “key” has to have 1 to 500 signs.')
  const isPassage = words.comment === undefined
  if (!isPassage && !words.comment) {
    talk.drafts.uncomment(target.id, tool.name, words.key)
    return { result: 'done' }
  }
  if (!words.title || words.title.length > 200) return refused('Its title has to have 1 to 200 signs.')
  const bytes = (words: string) => new Blob([words]).size
  if (isPassage && !words.text.trim()) return refused('There is no text in it.')
  if (bytes(words.text) > mostOfComment)
    return refused(isPassage ? 'This is too long for a card.' : 'These are too many lines for one comment.')
  if (bytes(words.comment ?? '') > mostOfComment) return refused('This is too long for a comment.')
  const closed = [...talk.closed.values()].find((one) => one.place === target.id)
  if (closed) return refused(closed.why)
  // Flab's own tools are a part of it. Another one is named, so that nobody takes its words for theirs.
  const from = tool.from === 'flab' ? {} : { from: `the tool ${quoted(tool.title)} in ${folderOf(tool)}` }
  if (!talk.drafts.comment(target.id, { ...words, ...from }))
    return refused(
      isPassage
        ? `At most ${mostCards} cards go with one message.`
        : `At most ${mostComments} comments go with one message.`,
    )
  // The next "Enter" sends, so only a tool that is a part of Flab brings the keyboard there.
  if (tool.from !== 'flab') return { result: 'done' }
  await toWords(target.id)
  return { result: 'done' }
}
/** The person pressed something in a tool of Flab's, and goes on with what it put into the field. */
async function toWords(id: string) {
  await tick()
  // On a phone the tool is in front of it, and there is more to read.
  const field = document.querySelector<HTMLElement>(`textarea[data-draft="${CSS.escape(id)}"]`)
  if (!field?.checkVisibility() || !isInSight(field)) return
  field.focus({ preventScroll: true })
  if (document.activeElement === field) field.dispatchEvent(new Event('flab:chosen', { bubbles: true }))
}
/** In bytes, as Flab takes it. */
const mostOfComment = 20 * 1024
const isInSight = (element: Element) => {
  const { left, right, top, bottom } = element.getBoundingClientRect()
  return right > left && left >= 0 && right <= innerWidth && top >= 0 && bottom <= innerHeight
}

const drafts = new Drafts()
const pictures = new Pictures(drafts, () => api.talks)
const left: LeftBehind = new LeftBehind({
  drafts,
  pictures,
  talks: () => api.talks,
  tell: (one) => {
    // A new one in sight says it.
    const all = document.querySelectorAll('.strip.new')
    if ([...all].some((strip) => strip.checkVisibility())) return
    say(notSentOf(one), 'Show it', newTalk)
  },
})
const talk: Services['talk'] = {
  get talks() {
    return api.talks
  },
  drafts,
  pictures,
  left,
  get products() {
    return products.value ?? []
  },
  get productsRead() {
    return products.value !== undefined || hasNoProducts()
  },
  get productsProblem() {
    return whyNoProducts()
  },
  get product() {
    return product?.name
  },
  get workOn() {
    return workOnNext
  },
  dropWorkOn: () => {
    workOnNext = undefined
    goalCards.drop()
  },
  keepNotes: (name: string, work: string | undefined) => void notesCard.keep(name, work),
  notesSent: () => notesCard.sent(),
  isNotes: (card) => notesCard.has(card),
  get notesLoading() {
    return notesCard.isLoading
  },
  get connection() {
    return connection.now
  },
  get asking() {
    return askingTalks.value ?? []
  },
  open: new Map(),
  closed: new Map(),
  forms: new Set(),
  addProduct: () => void lookAt(),
  get openSetup() {
    return api.ready ? () => openSetup() : undefined
  },
  get adds() {
    return adds
  },
  get tools() {
    return local.value?.tools ?? []
  },
  get preview() {
    return { services, theme, product }
  },
  lookAtMade: (talk, tool) => {
    location.hash = placeOfMade(talk, tool, hasTools(current) ? current : '')
  },
  show: (thing) => void openThing(thing),
  async commentOnPage(talk, mark, page) {
    const board = rooms.find(({ workspace }) => workspace.id === current)?.board
    const tool = board?.slots.find(({ web }) => web !== undefined)?.tool
    if (!tool) return
    const done = await commentFor(tool, talk, { ...mark }, page)
    return 'reason' in done ? done.reason : undefined
  },
  showOnPage: (page) => void showOnPage(page),
}
const goalCards = untrack(() => createGoalCards(api, talk.drafts, (why) => (said = why)))
const notesCard = untrack(() => createNotesCard(api, talk.drafts, (why) => (said = why)))

/** What Flab asks about itself, with all that a person has to know. */
const asksInLine = [
  'flab/note.confirm',
  'flab/run.answer',
  'flab/run.cancel',
  'flab/run.resume',
  'flab/work.change',
  'flab/work.close',
  'flab/work.create',
  'flab/work.reopen',
]

const services: Services = {
  talk,
  get api() {
    return api
  },
  onCommands: openCommandsFromTool,
  onNewWork: newWorkFromTool,
  onTerminal: () => void toggleTerminal(),
  onNewTalk: () => void newTalk(),
  isBusy: () => isBusy(),
  async onShow(ref, by) {
    if (isBusy()) return false
    // Which conversation, the shell knows from the panel. The tool names none that counts.
    if (ref.kind === 'flab/agent' && by !== undefined) return showMap(by)
    if (ref.kind === 'flab/conversation' && typeof ref.file === 'string' && by !== undefined)
      return showBeside(by, showsChange(), [], { file: ref.file })
    await openThing(ref, true, by)
    return true
  },
  onAside: async (by) => whyNot(await askAside(by)),
  onChange: (by) => (isBusy() ? Promise.resolve(false) : showBeside(by, showsChange(), [], {})),
  // After they agreed to the action, this is about what they just did.
  onAllow: allowCommand,
  describe(kind) {
    const known = adds.kinds.find(({ name }) => name === kind)
    return known && { title: known.title, row: $state.snapshot(known.row) }
  },
  async onConfirm(tool, action, target, values = {}, hold, isSure) {
    await seenClosed()
    if (!action.startsWith('flab/')) return askForAdded(tool, action, target, values, hold)
    const isOwn = tool.from === 'flab'
    // Flab's own tools ask for something only when somebody presses their button.
    const now = () => (isOwn ? !isBusy() : mayInterrupt())
    const way = { hold, ...(isSure && !hold && { now }) }
    if (hold && !asksInLine.includes(action)) {
      // Its question is a form of Flab's, or there is none. So this says first what would happen.
      const isDraft = action === 'flab/factory.draft'
      const factory = isDraft && target.kind === 'flab/factory' ? await nameOfThing(target).catch(() => undefined) : undefined
      if (isDraft && !factory) return { result: 'refused', reason: 'Flab knows no such factory.' }
      const does = values?.text === undefined ? 'throw away the draft' : 'keep a draft'
      const would = factory ? `${does} of the factory ${quoted(factory)}` : requestIn(action)
      if (!(await hold({ would, more: valuesOf(values), yes: 'Go on' }))) return { result: 'declined' }
      if (isDraft) return { agreed: true }
    }
    // The shell's own words for the run, because a tool could name another one.
    if (action === 'flab/run.cancel') {
      const title = target.kind === 'flab/run' ? await titleOf(target) : undefined
      if (title === undefined) return { result: 'refused', reason: 'Flab knows no such run.' }
      const instead = await askOr({
        title: `Cancel ${quoted(title)}?`,
        text: 'Its agent stops, and the run ends as cancelled. You can’t undo that. What it did so far stays in Flab.',
        yes: 'Cancel the run',
        no: 'Keep it',
        line: { would: `cancel ${quoted(title)}` },
      }, { hold })
      return instead ?? { agreed: true }
    }
    if (action === 'flab/run.start') return startForTool(tool, target)
    if (action === 'flab/branch.check') return checkForTool(tool, target)
    const forms = ['flab/work.attach', 'flab/work.link', 'flab/work.notes', 'flab/conversation.start']
    if (forms.includes(action))
      return formForTool(tool, action, target, values)
    if (action === 'flab/conversation.aside' || action === 'flab/conversation.back')
      return goForTool(tool, action, target, values, hold)
    if (action === 'flab/conversation.comment') return commentFor(tool, target, values)
    if (action === 'flab/conversation.draft') return draftFor(tool, target, values)
    if (action === 'flab/conversation.stop_agent') return stopAgentFor(tool, target, values, way)
    if (action === 'flab/factory.save') return saveFactory(tool, target, values)
    if (action === 'flab/note.edit') return noteForTool(tool, target, values)
    if (action === 'flab/panel.make') return panelForTool(values)
    if (action === 'flab/note.confirm') return confirmForTool(tool, target, way)
    const instead =
      action === 'flab/work.create'
        ? await askForNewWork(tool, target, values, way)
        : await (action.startsWith('flab/work.') ? askForWork : askForOther)(tool, action, target, values, way)
    if (instead) return instead
    // The title from before, since the tool can change it with the same press.
    const done = way.now && (await doneBy(action, target, values))
    return { agreed: true, ...(done && { after: sayAfter(done) }) }
  },
  async onOpen(tool, address, { isGiven, open, isSure, hold }, by) {
    await seenClosed()
    const isOwn = tool.from === 'flab'
    const url = URL.canParse(address) ? new URL(address) : undefined
    if (!url || !['http:', 'https:'].includes(url.protocol)) {
      return askIn(hold, {
        title: 'Flab doesn’t open this address',
        text: 'It isn’t the full address of a web page, which starts with http:// or https://.',
        exactly: address,
        no: 'Close',
        line: { would: 'open an address that Flab doesn’t open' },
      })
    }
    // Taken back in Tools, it doesn't count any more in a tool that is open either.
    const known = local.value?.tools.find(({ name }) => name === tool.name)
    const isAllowed = isOwn || isGiven(url.href) || known?.opens?.includes(url.origin) === true
    // A name before the host reads like the host, so such an address is always shown first.
    const isNamed = hostBehindName(url) !== undefined
    // Where it can have been a press beside the tool, Flab asks, as for all that happens at once.
    const isNow = !hold && isAllowed && isSure && !isNamed
    if (isNow && !(isOwn ? !isBusy() : mayInterrupt())) return false
    // The window of the app lets nothing through to another port, so there it stays the browser.
    const isHere = !hold && !inApp && api.localPage !== undefined && isLocal(url)
    const show = isHere ? (href: string) => void showLocal(href, by) : undefined
    const place = show ? 'beside it' : inApp ? 'in your browser' : 'in a new tab'
    if (isNow && open(url.href, show)) return true
    // What comes too late or is in doubt needs one more press, and what isn't allowed yet a yes.
    const lasts = !hold && !isAllowed && !isNamed && api.links !== undefined
    const agreed = await askIn(hold, {
      title: lasts ? `Open links to ${url.host} from this tool?` : `Open ${url.host}?`,
      text: `The tool ${quoted(tool.title)} wants to open this address ${place}. Whoever is there can read all of it.${lasts ? ` After your yes, Flab doesn’t ask again for ${url.host} and this tool, and the tool can put what it reads into such an address.` : ''}`,
      exactly: url.href,
      yes: lasts ? 'Open them' : 'Open it',
      // From the press itself: WebKit opens nothing once the dialog has closed.
      press: () => {
        ;(show ?? openWindow)(url.href)
        if (lasts) void api.links?.allow(tool.name, url.origin)
      },
      no: lasts ? 'Don’t open them' : 'Don’t open it',
      line: {
        would: `open ${url.host} ${place}`,
        text: 'Whoever is there can read all of this address.',
      },
    }, isNow)
    return agreed
  },
}

const canDo = $derived(next?.said === said ? next : undefined)

/** The words go with the press on their button, and the keyboard goes on where the person was. */
async function leaveSaid(go?: () => unknown) {
  const tool = saidIn
  said = undefined
  await tick()
  goOnIn(tool)
  if (!go) return
  await go()
  // It may have led to somewhere else, where that tool isn't.
  await tick()
  goOnIn(tool)
}

/** Unless the person went somewhere else meanwhile. */
function goOnIn(tool: HTMLIFrameElement | undefined) {
  if (document.activeElement !== document.body) return
  if (tool?.checkVisibility()) bringTo(tool)
  else main?.focus({ preventScroll: true })
}

function closed(which: typeof dialog) {
  // A command may have opened another dialog by now.
  if (dialog === which) dialog = undefined
  giveBack()
}

function giveBack() {
  // The browser gives the keyboard back to a button, but not to a frame. It goes to the window in the
  // frame: after `before.focus()`, Chromium goes on naming this frame when you click in another one.
  const frame = before
  if (!(frame instanceof HTMLIFrameElement)) return
  // Once the dialog is gone: until then, the keyboard can still be on its button, as in WebKit.
  void tick().then(() => {
    const at = document.activeElement
    if (at === document.body || at?.closest('dialog:not([open])')) bringTo(frame)
  })
}

// What a person chose in `settings.json`, which is read again when Flab may have another one.
$effect(() => {
  const written = readyNow?.now?.settings.keys
  untrack(() => chosenKeys.use(written))
})

/** Shows or hides the one of the conversation in front. False if there is none. */
function toggleTerminal() {
  if (document.querySelector('dialog[open]')) return false
  const buttons = [...document.querySelectorAll<HTMLElement>('[data-terminal]')].filter((button) =>
    button.checkVisibility(),
  )
  // Of several conversations, the one in which the person is.
  const at = document.activeElement?.closest('section[id^="slot-"]')
  const button = buttons.find((one) => at?.contains(one)) ?? buttons[0]
  button?.click()
  return button !== undefined
}

function onkeydown(event: KeyboardEvent) {
  const action = chosenKeys.actionFor(event)
  if (action === 'terminal') {
    // Who holds the keys pressed them once.
    if (event.repeat || toggleTerminal()) event.preventDefault()
    return
  }
  if (action !== 'commands' && action !== 'new_work' && action !== 'new_conversation') return
  event.preventDefault()
  // What somebody writes there must not go away. A form that has closed says so a moment later,
  // and until then only the page shows that no dialog is open.
  const inForm =
    asking ||
    allowing ||
    dialog === 'eod-form' ||
    dialog === 'start' ||
    dialog === 'check' ||
    dialog === 'new-work' ||
    dialog === 'attach' ||
    dialog === 'links' ||
    dialog === 'notes' ||
    talk.forms.size
  if (inForm && document.querySelector('dialog[open]')) return
  if (action === 'commands') openCommands()
  else if (action === 'new_conversation') void newTalk()
  else newWork()
}

$effect(() => {
  import.meta.hot?.on('flab:tool-changed', ({ tool }: { tool: string }) => {
    for (const { board } of rooms) {
      for (const slot of board.slots) if (slot.tool.version === undefined && slot.tool.name.endsWith(`/${tool}`)) slot.load++
    }
  })
})
</script>

<svelte:window
  {onhashchange}
  {onkeydown}
  onfocus={lookAgain}
  onbeforeunload={(event) => {
    if (isOnTheWay() || arranger?.isUnsent()) event.preventDefault()
  }}
/>
<svelte:document onvisibilitychange={lookAgain} />

{#snippet where(withProducts: boolean)}
  <Where
    isWide={withProducts}
    products={withProducts && several ? (products.value ?? []).map(({ name }) => name) : []}
    repositories={repositories.value ?? []}
    product={withProducts && current !== 'repository' && several ? (product?.name ?? '') : ''}
    repository={current === 'repository'
      ? shownRepository
      : (rooms.find(({ workspace }) => workspace.id === current)?.board.repository?.id ?? '')}
    onProduct={toProduct}
    onRepository={toRepository}
  />
{/snippet}

{#snippet productChoice()}
  {#if severalRepositories}
    {@render where(true)}
  {:else if several}
    <label class="product">
      <span class="quiet">Product</span>
      <select value={product?.name ?? ''} onchange={(event) => {
        openedFolder.settled()
        chooseProduct(event.currentTarget.value)
      }}>
        <option value="">All</option>
        {#each products.value ?? [] as { name } (name)}
          <option value={name}>{name}</option>
        {/each}
      </select>
    </label>
  {/if}
{/snippet}

<!-- For a workspace from a file, if something in it follows the product. -->
{#snippet fileControls()}
  {@render productChoice()}
{/snippet}

<!-- Today is about everything, so it only leads to one repository. -->
{#snippet firstSteps()}
  {#if readyNow}
    <FirstSteps ready={readyNow} onLook={() => lookAt(product?.name)} onSetUp={openSetup} />
  {/if}
{/snippet}

{#snippet todayAbove()}
  {#if api.endOfDay}<DayEndBand {api} onRead={() => (bandRead = true)} />{/if}
  <AddedWaiting />
{/snippet}

{#snippet todayControls()}
  {#if severalRepositories}
    {@render where(false)}
  {/if}
  <!-- On a phone, the navigation has no room for it. -->
  {#if phone.current && api.ready}
    {#if toDo}
      <a class="setup" href="#setup">Setup<span class="to-do">{toDo} to do</span></a>
    {:else}
      <a class="setup" href="#settings">Settings</a>
    {/if}
  {/if}
{/snippet}

{#snippet aboutRepository()}
  <AboutRepository
    known={known(shownRepository)}
    isListed={repositories.value !== undefined}
    hasAgents={!!followable.value?.length}
    onSaid={(words) => (said = words)}
  />
{/snippet}

{#snippet workControls()}
  {@render productChoice()}
  <button
    class="new-talk"
    title="New conversation ({chosenKeys.of('new_conversation')})"
    aria-keyshortcuts={shortcut(chosenKeys.of('new_conversation'))}
    onclick={() => void newTalk()}>
    <Icon path="M4 20h4L19 9l-4-4L4 16zM13 7l4 4" size={18} />
    <span>New</span>
  </button>
{/snippet}

{#snippet runControls()}
  {@render productChoice()}
  {#if products.value?.length}
    <button class="start" onclick={startRun}>Start a run</button>
  {/if}
{/snippet}

{#snippet toolList()}
  <ToolsRoom
    {api}
    path={toolsPath}
    {own}
    {local}
    {adds}
    {services}
    {theme}
    {product}
    {asked}
    onOpen={openTool}
    onOpenThing={openThing}
    onSaid={(words) => (said = words)}
    live={connection.now === 'live'}
    into={intoWorkspace}
    onReplace={replaceInTools}
    sought={soughtInTools}
    places={safe || !api.arrange ? [] : placesForTools}
    boards={{
      tools,
      about: product?.ref ?? null,
      repository: repositoryRef(known(chosenRepository)?.repository ?? ''),
      find: (name) => rooms.find(({ workspace }) => workspace.id === name)?.workspace,
      onMenu: (board, slot) => void openMenu(board, slot),
    }}
  />
{/snippet}

{#snippet factoriesNeedRepository()}
  <p class="flab-beside">
    <span>Factories are files in your Flab repository, and Flab has none yet.</span>
    <button onclick={() => openSetup('flab')}>Open Setup</button>
  </p>
{/snippet}

{#snippet factoriesAbove()}
  {#if readyNow && !noRepository}
    <NoFactory {api} ready={readyNow} onSetUp={openSetup} onAsk={() => void askAgent('factory')} />
  {/if}
{/snippet}

{#snippet setup()}
  <NoProduct
    problem={products.problem === undefined ? undefined : String(products.problem)}
    onSetUp={api.ready ? () => openSetup('product') : undefined}
    {noRepository}
    onLookAgain={() => api.lookAgain()}
  />
{/snippet}

<div class={['page', low && 'low', cramped && 'cramped']} style:height={phone.current && visible ? `${visible}px` : undefined}>
<Notices connection={connection.now} {sample} {safe} />
<div class="flab {position}">
  <button class="skip" onclick={() => main?.focus()}>Skip the navigation</button>
  <Navigation
    {position}
    workspaces={reachable}
    {current}
    address={address.startsWith(`${current}/`) && !readsItself(current) ? address : current}
    waiting={waitingIn}
    onNewWork={() => newWork()}
    onCommands={openCommands}
    setUp={api.ready ? toDo : undefined}
    onWorkspaces={!safe && api.newWorkspace ? () => (dialog = 'workspaces') : undefined}
  />
  <div class="room">
  <Said {said} does={canDo?.does} onNext={() => void leaveSaid(canDo?.go)} onHide={() => void leaveSaid()} />
  <main bind:this={main} tabindex="-1">
    {#if current === 'setup' && readyNow}
      <div class="workspace long">
        <SetupPage
          {api}
          ready={readyNow}
          part={inPart}
          thenLook={lookLater}
          onSettings={(part) => {
            history.replaceState(history.state, '', `#settings/${part}`)
            onhashchange()
          }}
          onCommands={phone.current ? openCommands : undefined}
          onChanged={() => api.lookAgain()}
          onStartRun={(name, factory) => {
            chooseProduct(name)
            api.lookAgain()
            startWith = factory
            startRun()
          }}
        />
      </div>
    {:else if current === 'settings'}
      <div class="workspace long">
        <SettingsPage
          {api}
          ready={readyNow}
          at={inPart}
          onSaid={(words) => (said = words)}
          agents={followable.value ?? []}
          onAgents={followConnection}
          onAskChecks={(product) => void askAgent('checks', product)}
          onEndOfDay={api.endOfDay ? () => void setUpEod() : undefined}
          onCommands={phone.current ? openCommands : undefined}
        />
      </div>
    {/if}
    {#each rooms as { workspace, board } (workspace.id)}
      {#if visited.includes(workspace.id)}
        {const isPage = $derived(workspace.id === 'repository')}
        <div
          class={['workspace', workspace.id === 'tools' && makes(toolsPath) && 'making']}
          hidden={workspace.id !== current}
        >
          <WorkspaceView
            bind:this={
              () => views.get(workspace.id), (view) => view && views.set(workspace.id, view)
            }
            workspace={isPage && shownRepository
              ? { ...workspace, title: partsOf(shownRepository).path }
              : workspace}
            {board}
            onTalked={(how) =>
              void keepTalk(how === 'in a tool' ? isStepInTool : () => how === 'chosen')}
            {services}
            {theme}
            phone={phone.current}
            crumb={workspace.id === 'tools' && makes(toolsPath) ? 'Ask an agent' : undefined}
            isHere={workspace.id === current}
            note={workspace.file && (!isFlabs(workspace.id) || workspace.file.note)
              ? undefined
              : isPage
                ? shownRepository
                  ? `On ${partsOf(shownRepository).host}`
                  : 'Choose a repository at the top.'
                : { today: todaysNote, runs: runsNote }[workspace.id]}
            above={{ today: todayAbove, factories: factoriesAbove }[workspace.id]}
            after={workspace.id === 'today' ? { panel: 'needs-you', content: firstSteps } : undefined}
            isRead={workspace.id !== 'today' || todayIsRead}
            isHeadingRead={headingIsRead &&
              // On a phone, Today's heading also has the link to Setup, with how much is missing.
              (workspace.id !== 'today' || !phone.current || setupIsRead)}
            below={isPage && shownRepository ? aboutRepository : undefined}
            controls={workspace.file && !isFlabs(workspace.id)
              ? board.follows('product') || board.follows('repository')
                ? fileControls
                : undefined
              : {
                  today: todayControls,
                  repository: productChoice,
                  runs: runControls,
                  work: workControls,
                }[workspace.id]}
            problems={mistakesIn(workspace)}
            shareAt={api.share && workspace.file && !workspace.gone
              ? `#tools/share/workspaces/${workspace.id}`
              : undefined}
            onUse={(use) => void useFile(workspace.id, use)}
            isPutAway={savedToFile.has(workspace.id) ? 'saved' : putAway.has(workspace.id)}
            onSave={canSave ? () => openFile(workspace.id, 'save') : undefined}
            onBack={() => void goBack(workspace)}
            onUndo={() => void arrange(workspace, { undo: true })}
            onDifference={() => showDifference(workspace)}
            onKeep={!safe && api.arrange && workspace.layout ? () => void keep(workspace, board) : undefined}
            onPutBack={() => putBack({ workspace, board })}
            onOpenIt={(key) => api.openInWorkspace?.(workspace.id, key) ?? Promise.resolve()}
            instead={workspace.id === 'tools'
              ? toolList
              : workspace.id === 'runs' && needsSetup
                ? setup
                : workspace.id === 'factories' && noRepository
                  ? factoriesNeedRepository
                  : undefined}
            onNewWork={() => newWork()}
            onCommands={openCommands}
            onMake={!safe && api.edits && api.arrange ? (spot) => makePanel(workspace.id, spot) : undefined}
            isMaking={making.has(workspace.id)}
            onMenu={(slot, acts) => openMenu(board, slot, acts)}
            arranger={safe ? undefined : arranger}
            {tools}
            {adds}
          />
        </div>
      {/if}
    {/each}
  </main>
  </div>
</div>
</div>

{#if dialog === 'new-workspace'}
  <NewWorkspace
    places={ordered}
    from={copyFrom}
    onMake={makeWorkspace}
    onClose={() => closed('new-workspace')}
  />
{:else if dialog === 'workspaces'}
  <Workspaces
    places={ordered.map((one) => ({
      id: one.id,
      title: one.title,
      hidden: order.hidden.includes(one.id),
      flabs: isFlabs(one.id),
      made: Boolean(one.made),
    }))}
    removed={files.value?.removed ?? []}
    onOrder={setOrder}
    onNew={newWorkspace}
    onRemove={removeWorkspace}
    onBack={async (name) => await api.removeWorkspace?.(name, true)}
    onClose={() => closed('workspaces')}
  />
{:else if dialog === 'commands'}
  <Commands
    {commands}
    search={(words) => talk.talks.search(words)}
    onRun={() => (askedAt = [])}
    onShow={(conversation) => void showTalk(conversation)}
    onFind={findTalk}
    onClose={() => closed('commands')}
  />
{:else if dialog === 'finder'}
  <Finder
    services={talk}
    words={findWords}
    shown={talkInFront?.id}
    onShow={(conversation) => void showTalk(conversation)}
    onClose={() => closed('finder')}
  />
{:else if dialog === 'workspace-file' && onFile && api.workspaceFiles}
  {const room = $derived(rooms.find(({ workspace }) => workspace.id === onFile?.id))}
  {#if room}
    <WorkspaceFile
      files={api.workspaceFiles}
      workspace={room.workspace}
      mode={onFile.mode}
      {tools}
      onSaved={() => savedToFile.add(room.workspace.id)}
      onClose={() => closed('workspace-file')}
    />
  {/if}
{:else if dialog === 'eod'}
  <DayEndRun {api} onShow={(conversation) => void showTalk(conversation)} onClose={() => closed('eod')} />
{:else if dialog === 'eod-form'}
  <DayEndForm
    {api}
    own={eodOwn}
    products={products.value ?? []}
    onClose={() => {
      eodOwn = undefined
      eodChanges.count += 1
      closed('eod-form')
    }}
  />
{:else if dialog === 'start'}
  <StartRun
    {api}
    products={products.value ?? []}
    productsProblem={whyNoProducts()}
    product={product?.name}
    live={connection.now === 'live'}
    work={startFrom?.work}
    preset={startWith}
    bind:kept={unstarted}
    onStarted={(run, of) => {
      startFrom?.answer(true)
      void showRun(run, of)
    }}
    onClose={() => {
      startFrom?.answer(false)
      startFrom = undefined
      startWith = undefined
      closed('start')
    }}
  />
{:else if dialog === 'check'}
  <CheckHere
    {api}
    products={products.value ?? []}
    productsProblem={whyNoProducts()}
    product={product?.name}
    ticket={checking.ticket}
    onStarted={(run, of) => {
      checking.answer?.(true)
      checking = {}
      void showRun(run, of)
    }}
    onClose={() => {
      checking.answer?.(false)
      checking = {}
      closed('check')
    }}
  />
{:else if dialog === 'attach' && attachedOf}
  <AttachedNotes
    {api}
    work={attachedOf.work}
    onClose={(changed) => {
      attachedOf?.answer?.(changed)
      attachedOf = undefined
      closed('attach')
    }}
  />
{:else if dialog === 'links' && linksOf}
  <LinksForm
    {api}
    work={linksOf.work}
    words={wordsFor(linksOf.work)}
    onClose={(changed) => {
      linksOf?.answer?.(changed)
      linksOf = undefined
      closed('links')
    }}
  />
{:else if dialog === 'notes' && notesOf}
  <NotesForm
    {api}
    work={notesOf.work}
    show={notesOf.show}
    onShow={(conversation) => void showTalk(conversation)}
    onClose={(changed) => {
      notesOf?.answer?.(changed)
      notesOf = undefined
      closed('notes')
    }}
  />
{:else if dialog === 'new-work'}
  <NewWork
    {api}
    products={products.value ?? []}
    product={product?.name}
    bind:text={unfinished}
    below={newBelow}
    onMade={madeWork}
    onClose={() => closed('new-work')}
  />
{/if}

{#if menu}
  {const room = $derived(rooms.find(({ board }) => board === menu?.board))}
  {const setSettings = $derived(safe ? undefined : api.setSettings)}
  <PanelMenu
    {...menu}
    settings={setSettings && room
      ? {
          yours: room.workspace.settings,
          hasFile: room.workspace.file !== undefined,
          save: (panel, values) => setSettings(room.workspace.id, { panel, values }),
          toFile: canSave ? () => openFile(room.workspace.id, 'save') : undefined,
        }
      : undefined}
    {adds}
    onOpen={openThing}
    onDetails={(ref) => (shownThing = ref)}
    onAct={act}
    onChange={api.edits && isMine(menu.slot.tool)
      ? toolsPage(`change/${nameIn(menu.slot.tool.name)}`)
      : undefined}
    onClose={() => (menu = undefined)}
  />
{:else if shownThing}
  <ThingView
    {api}
    {adds}
    thing={shownThing}
    onAct={act}
    onLook={(name) => void lookAt(name)}
    onCheck={(ticket) => checkHere(ticket)}
    onHistory={({ kind, id }) => {
      location.hash = `tools/thing/${kind}/${encodeURIComponent(id)}`
    }}
    onClose={() => (shownThing = undefined)}
  />
{/if}

{#if asking}
  <Ask {...asking} />
{/if}

<FactorySave bind:this={factorySave} {api} />
{#if noteForm.open}
  <NoteForm
    {api}
    of={noteForm.open.of}
    products={products.value ?? []}
    onClose={(saved) => noteForm.open?.answer(saved)}
  />
{/if}

{#if allowing}
  <AskCommand
    title={tools.find(({ name }) => name === allowing?.from)?.title ?? allowing.from}
    question={allowing.question}
    values={allowing.values}
    answer={(given) => allowing?.answer(given === 'yes')}
  />
{/if}

<style>
  :global(body) {
    background: var(--flab-background) radial-gradient(var(--flab-dots) 1.1px, transparent 1.1px);
    background-size: 22px 22px;
  }

  :global(dialog) {
    border: 1px solid var(--flab-line);
    border-radius: min(18px, var(--flab-shape-panel) + 6px);
    background: var(--flab-panel);
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.3);
    color: var(--flab-text);
  }

  :global(dialog::backdrop) {
    background: rgb(0 0 0 / 0.4);
  }

  .page {
    display: flex;
    flex-direction: column;
    height: 100dvh;
  }

  .flab {
    display: flex;
    flex: 1;
    min-height: 0;
  }

  /* A notice can be as high as a low window. The page scrolls then, and below the notice all is as
     high as without one. */
  .low {
    overflow-y: auto;
  }

  .low > .flab {
    flex: none;
    height: 100%;
  }

  .product {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .product select {
    min-height: 44px;
    max-width: 220px;
    padding: 0 10px;
    border: 1px solid var(--flab-line);
    border-radius: var(--flab-shape-item);
    background: var(--flab-panel);
    color: inherit;
    font: inherit;
  }

  /* In a row with words, it is one. In the head of a panel, it is a pen with the same name. */
  .new-talk > :global(svg) {
    display: none;
  }

  :global(.joined) .new-talk {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    min-height: 32px;
    padding: 0;
    border-radius: var(--flab-shape-item);
    background: none;

    &:hover {
      background: var(--flab-quiet);
      box-shadow: none;
    }

    > :global(svg) {
      display: block;
    }

    > span {
      position: absolute;
      overflow: hidden;
      clip-path: inset(50%);
      width: 1px;
      height: 1px;
    }

    @media (pointer: coarse) {
      width: 44px;
      min-height: 44px;
    }
  }

  :global(.joined) .product {
    flex: 0 1 auto;
    min-width: 0;

    .quiet {
      position: absolute;
      overflow: hidden;
      clip-path: inset(50%);
      width: 1px;
      height: 1px;
    }

    select {
      min-width: 0;
      min-height: 32px;
      font-size: 13px;
    }
  }

  .start {
    background: var(--flab-accent-fill);
    color: var(--flab-accent-text);
  }

  .setup {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 44px;
    padding: 0 16px;
    border-radius: var(--flab-shape-button);
    background: var(--flab-quiet);
    color: var(--flab-text);
    font-weight: 600;
    text-decoration: none;
  }

  .to-do {
    padding: 0 8px;
    border-radius: 999px;
    background: var(--flab-attention-fill);
    color: var(--flab-attention-text);
    font-size: var(--flab-type-size-small);
  }

  .top,
  .dock,
  .phone {
    flex-direction: column;
  }

  .room {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  main {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
    overflow: auto;
    outline: none;
  }

  /* A page that grows as it loads keeps the room for the scrollbar, so nothing moves to the side
     when that comes. */
  main:has(> .workspace:not([hidden]) > :global(.slots.flows)) {
    scrollbar-gutter: stable;
  }

  .workspace {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--flab-space-gap);
    min-width: 0;
    height: 100%;
    padding: var(--flab-space-page);
  }

  /* Its panels are the page, up to its edges. */
  .workspace:has(> :global(.slots.joined)) {
    gap: 0;
    padding: 0;
  }

  /* As high as what it shows, so that its end keeps away from the edge like its beginning. */
  .long {
    align-self: flex-start;
    height: auto;
    min-height: 100%;
  }

  /* All of it is in the window, and its two sides scroll. */
  .making {
    gap: 12px;
    padding: 16px 18px 18px;
  }

  .workspace[hidden] {
    display: none;
  }

  .phone .workspace {
    gap: min(18px, var(--flab-space-gap));
    padding: 22px min(20px, var(--flab-space-page)) 14px;
  }

  .phone .making {
    gap: 8px;
    padding: 10px 12px 0;
  }

  /* Whoever writes on a phone needs the field and what is right above it. */
  .cramped :global(:is(nav, .workspace > header, .workspace > fieldset)) {
    display: none;
  }

  /* A conversation has the whole screen of a phone. An arrow leads back to the list of them. */
  .phone:has(> .room > main > .workspace:not([hidden]) > :global(header.talking)) {
    > :global(nav) {
      display: none;
    }

    .workspace {
      padding: 0;
    }

    .workspace :global(.slots) {
      margin: 0;
      padding: 0;
    }

    .workspace :global(section[id^='slot-']) {
      border-width: 0;
      border-radius: 0;
      box-shadow: none;
    }
  }

  .cramped .phone .workspace {
    padding: 4px;
  }

  .skip {
    position: fixed;
    z-index: 1;
    top: 8px;
    left: 8px;
  }

  .skip:not(:focus) {
    opacity: 0;
    pointer-events: none;
  }
</style>
