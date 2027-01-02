import '@forkline/flab-tool/base.css'
import './style.css'
import {
  type Changes,
  type Conversation,
  connect,
  type Evidence,
  type Ref,
  type View,
} from '@forkline/flab-tool'
import { visibly } from '@forkline/flab-tool/visibly'
import { writing } from '@forkline/flab-tool/writing'
import { bar, icon, mark } from './bar.ts'
import { belowOf, type Comment, CommentForm } from './comments.ts'
import { count, FileView, type Hit, type Look, parts, setCounts } from './draw.ts'
import {
  type File,
  filesOf,
  type Gap,
  isLine,
  isSameItems,
  type Line,
  type Range,
  rangesOf,
  splitLines,
  unfold,
} from './files.ts'
import { make, setText } from './make.ts'
import {
  keyOf,
  lastOf,
  textOf as linesOf,
  rangeOf,
  type Side,
  type Spot,
  spotAt,
  spotOf,
  titleOf,
} from './spots.ts'

const flab = await connect<{ inputs: { conversation: 'flab/conversation' } }>()
/** There is a newer change, and it waits for a comment that somebody writes on this one. */
let isLate = false

// What is shown

/**
 * The newest turn, one of the earlier ones, or the whole conversation. It begins with all of it,
 * which is what leads here counts. The name of a file in an answer leads to the newest turn.
 */
let scope: 'newest' | 'all' | number = 'all'
/** The person pressed one of them here. */
let hasChosen = false
/** The newest turn was led to and changed nothing, so all is shown, until one changes something. */
let isAllByItself = false
let conversation: Conversation | undefined
let view: View | undefined
/** What Flab said last, and for which turn. */
let shown: { changes: Changes; turn: number | undefined; patch: string } | undefined
/** Each question has a number, because the answer to an earlier one can come later. */
let asked = 0
let files: File[] = []
const views = new Map<string, FileView>()
const folded = new Set<string>()
/** What a person changed about it holds for every change that they look at. */
const look: Omit<Look, 'wraps'> & { breaks?: boolean } = {
  columns: 1,
  ignoresSpace: false,
  ...(await flab.store.get<Partial<Look>>('look').catch(() => undefined)),
}
const isNarrow = matchMedia('(width < 400px)')
const lookNow = (): Look => ({
  columns: isNarrow.matches ? 1 : look.columns,
  // A line that is cut can be the one that changed.
  wraps: look.breaks ?? true,
  ignoresSpace: look.ignoresSpace,
})

// The parts of the page

const main = make('main')
main.tabIndex = 0
main.setAttribute('aria-label', 'Changed lines')
const empty = make('div')
empty.id = 'empty'
const says = make('p', 'small quiet')
says.id = 'says'
/** Comments that nobody added, on lines that aren't there any more. */
const lost = make('section')
lost.id = 'lost'
lost.setAttribute('aria-label', 'Comments that aren’t added')
lost.hidden = true
const list = make('nav')
list.id = 'files'
list.setAttribute('aria-label', 'Changed files')
list.hidden = true
const top = bar({
  onScope(next) {
    if (isWriting()) return form?.focus()
    showScope(next)
  },
  onFiles: () => {
    list.hidden = !list.hidden
    showList()
  },
  onFold() {
    const all = files.every(({ path }) => folded.has(path))
    folded.clear()
    if (!all) for (const { path } of files) folded.add(path)
    for (const [path, view] of views) view.isFolded = folded.has(path)
    showBar()
  },
  onLook(change) {
    if ('ignoresSpace' in change) {
      if (isWriting()) return form?.focus()
      closeForm()
    }
    const place = placeNow()
    const { wraps, ...others } = change
    Object.assign(look, others, wraps !== undefined && { breaks: wraps })
    void flab.store.set('look', look)
    if ('ignoresSpace' in change) setFiles()
    drawAgain()
    goBackTo(place)
    showBar()
  },
  onFind: () => openFind(),
})
const find = make('search')
find.id = 'find'
find.hidden = true
document.body.append(top.element, find, list, says, lost, main, empty)

/** What the person pressed. */
function showScope(next: typeof scope) {
  scope = next
  hasChosen = true
  isAllByItself = false
  void load()
}

// Reading it

/** What a change depends on. Everything else about a conversation changes much more often. */
const signOf = (one: Conversation | undefined) =>
  one && JSON.stringify([one.turns, one.state, one.copy, one.closing])

const works = () => conversation?.state === 'working' || conversation?.state === 'asking'
/** How often to ask again for a tree that is about to be there, and after how many seconds. */
const again = [1, 2, 4, 8]

/** With `byItself`, nobody pressed anything, so a field that somebody only opened stays too. */
async function load(tries = 0, byItself = false) {
  const reader = view
  const ref = conversation?.ref
  if (!reader || !ref || !conversation) return
  const holds = () => isWriting() || (byItself && form?.hasKeyboard === true)
  if (holds()) return waitForComment()
  isLate = false
  const mine = ++asked
  const { turns } = conversation
  if (isAllByItself) scope = 'newest'
  isAllByItself = false
  showBar()
  if (turns === 0) return say('Nothing was said here yet.')
  const slow = setTimeout(() => {
    if (mine === asked && !shown) say('Reading the change…')
  }, 400)
  try {
    let turn = scope === 'all' ? undefined : scope === 'newest' ? turns : scope
    let changes = await reader.changes(ref, turn === undefined ? {} : { turn })
    // What one had in view stays until there is something newer.
    if (scope === 'newest' && changes.missing && works() && turns > 1) {
      turn = turns - 1
      changes = await reader.changes(ref, { turn })
    }
    // Somebody who didn't ask for the newest turn isn't told that it changed nothing.
    const isAsked = hasChosen
    if (scope === 'newest' && !isAsked && !changes.missing && changes.files.length === 0) {
      const all = await reader.changes(ref, {})
      if (mine !== asked) return
      if (all.files.length > 0) {
        changes = all
        turn = undefined
        scope = 'all'
        isAllByItself = true
      }
    }
    if (mine !== asked) return
    // The tree of a turn can come a moment after it ended.
    if ((changes.missing || changes.behind) && !works() && tries < again.length)
      setTimeout(
        () => {
          if (mine === asked) void load(tries + 1, true)
        },
        (again[tries] as number) * 1_000,
      )
    const patch = changes.patch ? await textOf(reader, changes.patch) : ''
    if (mine !== asked) return
    await readAgain(reader, changes)
    if (mine !== asked) return
    // They can have begun meanwhile.
    if (holds()) return waitForComment()
    const isSame = shown?.turn === turn
    const place = isSame ? placeNow() : undefined
    shown = { changes, turn, patch }
    closeForm()
    setFiles()
    foldLarge()
    foldSeen()
    drawAgain()
    if (place) goBackTo(place)
    else main.scrollTop = 0
    sayWhatIsMissing()
    goOnWriting()
    seek()
  } catch (error) {
    if (mine === asked) say(`Flab can’t read the change: ${(error as Error).message}`)
  } finally {
    clearTimeout(slow)
    if (mine === asked) showBar()
  }
}

function waitForComment() {
  isLate = true
  sayWhatIsMissing()
}

/** A patch never changes, so the last one is kept. */
let lastPatch: { id: string; text: string } | undefined
async function textOf(reader: View, ref: Ref<'flab/evidence'>) {
  if (lastPatch?.id === ref.id) return lastPatch.text
  let text = ''
  for (let offset: number | undefined = 0; offset !== undefined; ) {
    const part: Evidence = await reader.read(ref, offset)
    if (part.type !== 'diff') break
    text += part.patch
    offset = part.next
  }
  lastPatch = { id: ref.id, text }
  return text
}

/** Instead of the files. */
function say(words: string, button?: HTMLButtonElement) {
  empty.hidden = false
  main.hidden = true
  empty.replaceChildren(make('p', '', words), ...(button ? [button] : []))
}

function sayWhatIsMissing() {
  if (!shown) return
  const { changes, turn } = shown
  const sentence = (words: string) => `${words.charAt(0).toUpperCase()}${words.slice(1)}.`
  const more = [
    isLate ? 'There is a newer change. It comes here when your comment is done.' : '',
    scope === 'newest' && turn !== undefined && turn < (conversation?.turns ?? 0)
      ? `This turn still works. Until it ends, this is what turn ${turn} changed.`
      : '',
    scope === 'all' && changes.behind && works() && files.length > 0
      ? 'This turn still works. What it changes comes here when it ends.'
      : '',
    ...(changes.notes ?? []).map(sentence),
    changes.more_files ? `${count(changes.more_files)} more files aren’t listed.` : '',
    changes.cut ? 'The change is too long, so its last lines aren’t here.' : '',
    changes.left_out?.length
      ? `Flab leaves out ${changes.left_out.length === 1 ? visibly(changes.left_out[0]?.path ?? '') : `${count(changes.left_out.length)} files`}.`
      : '',
  ].filter(Boolean)
  setText(says, more.join(' '))
  says.hidden = more.length === 0
  if (files.length > 0) {
    empty.hidden = true
    main.hidden = false
    return
  }
  const isAll = scope === 'all'
  const isOver = !((changes.missing || changes.behind) && works())
  const words = !isOver
    ? 'This turn still works. What it changed comes here when it ends.'
    : changes.missing
      ? `Flab can’t show this change: ${visibly(changes.missing)}.`
      : isAll
        ? 'No file is different from the beginning.'
        : 'This turn changed no file.'
  const button = make('button', '', 'See all changes')
  button.type = 'button'
  button.onclick = () => showScope('all')
  say(words, !isAll && (conversation?.turns ?? 0) > 1 ? button : undefined)
}

function setFiles() {
  files = shown ? filesOf(shown.changes.files, shown.patch, look.ignoresSpace) : []
  for (const file of files) {
    file.whole = shown?.changes.whole?.[file.path]
    showGaps(file)
  }
  placeComments()
  search()
}

// Lines that are as before

/** All lines of changed files that were read, by their evidence, which never changes. */
const texts = new Map<string, readonly string[]>()
const reading = new Map<string, Promise<readonly string[]>>()

function wholeOf(reader: View, ref: Ref<'flab/evidence'>) {
  let one = reading.get(ref.id)
  if (one) return one
  one = (async () => {
    let text = ''
    for (let offset: number | undefined = 0; offset !== undefined; ) {
      const part: Evidence = await reader.read(ref, offset)
      if (part.type !== 'log') break
      text += part.text
      offset = part.next
    }
    const lines = splitLines(text)
    texts.set(ref.id, lines)
    return lines
  })()
  reading.set(ref.id, one)
  one.catch(() => reading.delete(ref.id))
  return one
}

/** What somebody had shown of the gaps, for each file as long as its change is the same. */
const unfolded = new Map<string, { sign: string; ranges: Range[] }>()
const rangesIn = ({ path, sign }: File) => {
  const one = unfolded.get(path)
  return one?.sign === sign ? one.ranges : []
}
const remember = (file: File, more: readonly Range[]) =>
  unfolded.set(file.path, { sign: file.sign, ranges: [...rangesIn(file), ...more] })

/** Those of all comments, also of those that aren't added yet. */
const commentKeys = () => [
  ...comments.map(({ key }) => key),
  ...others.map(({ key }) => key),
  ...(form ? [keyOf(form.spot)] : []),
]

/** Whether the lines of a comment are in a gap, which then is to be shown. */
function isHidden(file: File, text: readonly string[], key: string) {
  const at = rangeOf(key)
  if (at?.path !== file.path || spotAt([file], key)) return false
  const items = unfold(file, text, [...rangesIn(file), at.range])
  if (!spotAt([{ ...file, items }], key)) return false
  remember(file, [at.range])
  return true
}

/** Puts into a file that was read anew what of its gaps is shown. */
function showGaps(file: File) {
  const text = file.whole && texts.get(file.whole.id)
  if (!text) return
  file.items = unfold(file, text, rangesIn(file))
  for (const key of commentKeys())
    if (isHidden(file, text, key)) file.items = unfold(file, text, rangesIn(file))
}

/** Reads what was read of the change before, so that what was shown is there at once. */
async function readAgain(reader: View, changes: Changes) {
  const paths = new Set([
    ...unfolded.keys(),
    ...commentKeys().flatMap((key) => rangeOf(key)?.path ?? []),
    ...[...views.values()].flatMap(({ file }) =>
      file.whole && texts.has(file.whole.id) ? [file.path] : [],
    ),
  ])
  const all = [...paths].flatMap((path) => {
    const ref = changes.whole?.[path]
    // Without them the gaps are there, which can be pressed.
    return ref ? [wholeOf(reader, ref).catch(() => undefined)] : []
  })
  await Promise.all(all)
}

/** Draws a file with other lines of it shown. */
function showIn(file: File, text: readonly string[]) {
  const drawn = views.get(file.path)
  const items = unfold(file, text, rangesIn(file))
  if (drawn?.file !== file || isSameItems(file.items, items)) return
  change(() => drawn.show(items))
  search()
}

async function openGap(drawn: FileView, gap: Gap, button: HTMLButtonElement): Promise<void> {
  const reader = view
  const { whole, sign, path } = drawn.file
  if (!reader || !whole) return
  let text: readonly string[]
  try {
    text = await wholeOf(reader, whole)
  } catch (error) {
    button.textContent = `These lines can’t be read: ${(error as Error).message}`
    return
  }
  const { file } = drawn
  // Another change can have come meanwhile.
  if (views.get(path) !== drawn || file.sign !== sign) return
  if (file.whole?.id !== whole.id) return openGap(drawn, gap, button)
  const hadKeyboard = document.activeElement === button
  // What one reads stays where it is: what is above the lines, and at the beginning of a file,
  // where nothing is above them, what is below.
  const end = gap.from + gap.lines
  const held = file.items.find(
    (item): item is Line => isLine(item) && item.after === (gap.from > 1 ? gap.from - 1 : end),
  )
  const topOf = (line: Line) => drawn.rowOf(line, true)?.getBoundingClientRect().top
  const top = held && topOf(held)
  remember(file, rangesOf(gap))
  showIn(file, text)
  const now = held && topOf(held)
  if (top !== undefined && now !== undefined) main.scrollTop += now - top
  // The keyboard stays where the button was, which is on a line of the gap now.
  const line = file.revealed.get(gap.from > 1 ? gap.from : end - 1)
  if (!hadKeyboard || !line) return
  drawn.stop = line
  const row = drawn.rowOf(line, true)
  const numbers = [...(row?.querySelectorAll<HTMLElement>('button.number') ?? [])]
  const number = numbers.find(({ dataset }) => dataset.side === 'after') ?? numbers[0]
  number?.focus({ preventScroll: true })
}

/** The patch doesn't say whether a file goes on after its last lines, so that is read. */
async function lookPastEnd(drawn: FileView) {
  const reader = view
  const { file } = drawn
  if (!reader || !file.whole || !file.more || file.items.at(-1)?.kind === 'gap') return
  const text = await wholeOf(reader, file.whole).catch(() => undefined)
  if (!text) return
  const place = placeNow()
  showIn(file, text)
  goBackTo(place)
}

/** Shows lines that a comment is on, which can be after the change was read. */
async function showCommented() {
  const reader = view
  if (!reader) return
  for (const key of commentKeys()) {
    const path = rangeOf(key)?.path
    const file = files.find((one) => one.path === path)
    if (!file?.whole || spotAt([file], key)) continue
    const text = await wholeOf(reader, file.whole).catch(() => undefined)
    if (!text || !files.includes(file) || !isHidden(file, text, key)) continue
    showIn(file, text)
    goOnWriting()
  }
}

function showBar() {
  top.show({
    scope,
    turns: conversation?.turns ?? 0,
    look: lookNow(),
    files: files.length,
    seen: files.filter(isSeen).length,
    lines: {
      added: files.reduce((sum, { added }) => sum + added, 0),
      removed: files.reduce((sum, { removed }) => sum + removed, 0),
    },
    isListOpen: !list.hidden,
    isFolded: files.length > 0 && files.every(({ path }) => folded.has(path)),
  })
  showList()
}

// Drawing it

const near = new IntersectionObserver(
  (seen) => {
    for (const { isIntersecting, target } of seen) if (isIntersecting) draw(target as HTMLElement)
  },
  { root: main, rootMargin: '1200px 0px' },
)

/** What one reads stays where it is when something above it gets another height. */
function draw(part: HTMLElement) {
  const isAbove = part.getBoundingClientRect().top < main.getBoundingClientRect().top
  const grown = parts.get(part)?.draw(part) ?? 0
  if (isAbove && grown !== 0) main.scrollTop += grown
}

const ruler = make('span', 'ruler', '0'.repeat(100))
/** How many characters are in a line, about. */
function fits() {
  const place = make('div', 'lines')
  place.append(ruler)
  ruler.style.cssText = 'position: absolute; visibility: hidden'
  document.body.append(place)
  const width = ruler.getBoundingClientRect().width / 100
  place.remove()
  return Math.floor((main.clientWidth - 62) / (width || 7.5))
}

/** What a view depends on besides its file. Its lines stay as they are if that is the same. */
let drawnFor = ''
/**
 * Lines are drawn again whenever there is news, such as from Flab's field or of a newer turn. That
 * puts other elements in their place, and the next key of somebody who is on one of them would go
 * nowhere.
 */
function keepsKeyboard(work: () => void) {
  const at = document.activeElement
  if (!(at instanceof HTMLElement) || !main.contains(at)) return work()
  const gap = at.closest<HTMLElement>('button.gap')
  const inFile = gap && [...views.values()].find(({ element }) => element.contains(gap))?.file.path
  const number = numberAt(at)
  const was = number && lineOf(number)
  const side = number?.dataset.side as 'before' | 'after'
  work()
  if (document.activeElement === at) return
  const give = () => {
    // Such as the field of a comment, which only went to another line.
    if (at.isConnected) return at.focus({ preventScroll: true })
    const same = inFile
      ? views
          .get(inFile)
          ?.element.querySelector<HTMLElement>(`button.gap[data-from="${gap?.dataset.from}"]`)
      : undefined
    if (same) return same.focus({ preventScroll: true })
    const view = was && views.get(was.view.file.path)
    const line = view?.lineOf({ side, number: was?.line[side] ?? 0 })
    const numbers = line && view?.rowOf(line, true)?.querySelectorAll<HTMLElement>('button.number')
    const all = [...(numbers ?? [])]
    const next = all.find(({ dataset }) => dataset.side === side) ?? all[0] ?? main
    next.focus({ preventScroll: true })
  }
  if (document.hasFocus()) give()
  else givesLater = give
}
/** Somebody who is somewhere else, such as in another window, finds the keyboard there again. */
let givesLater: (() => void) | undefined
addEventListener('focus', () => {
  const give = givesLater
  givesLater = undefined
  // Not if they pressed something else here.
  setTimeout(() => {
    if (document.hasFocus() && (document.activeElement ?? document.body) === document.body) give?.()
  })
})

const drawAgain = () => keepsKeyboard(drawAllAgain)

function drawAllAgain() {
  const now = lookNow()
  const wanted = JSON.stringify([now.columns, now.wraps])
  const wide = fits()
  const next = new Map<string, FileView>()
  for (const file of files) {
    const { path } = file
    const old = views.get(path)
    if (
      old &&
      wanted === drawnFor &&
      old.file.sign === file.sign &&
      old.look.ignoresSpace === now.ignoresSpace &&
      !old.file.whole === !file.whole &&
      isSameItems(old.file.items, file.items)
    ) {
      // The lines are the same ones, and what was found in them names these.
      file.items = old.file.items
      file.patched = old.file.patched
      file.revealed = old.file.revealed
      old.file = file
      old.isSeen = isSeen(file)
      old.isFolded = folded.has(path)
      next.set(path, old)
      // It can go on after its lines in this change, as it didn't in the other one.
      old.seenEnd()
      continue
    }
    const onFold = () => {
      if (folded.has(path)) folded.delete(path)
      else folded.add(path)
      // Its head stays in view, so that the next file doesn't jump away from under the pointer.
      const top = view.element.offsetTop - main.offsetTop
      view.isFolded = folded.has(path)
      if (view.isFolded && main.scrollTop > top) main.scrollTop = top
      showBar()
    }
    const onSeen = () => setSeen(file, !isSeen(file))
    const onOpen = (drawn: FileView, gap: Gap, button: HTMLButtonElement) =>
      void openGap(drawn, gap, button)
    const onEnd = (drawn: FileView) => void lookPastEnd(drawn)
    const given = { near, fits: wide, hitsIn, below, isMarked, onFold, onSeen, onOpen, onEnd }
    const view = new FileView(file, { ...now }, given)
    view.isFolded = folded.has(path)
    view.isSeen = isSeen(file)
    next.set(path, view)
  }
  drawnFor = wanted
  placeComments()
  views.clear()
  for (const [path, view] of next) views.set(path, view)
  const elements = [...views.values()].map(({ element }) => element)
  if (
    elements.length !== main.childElementCount ||
    elements.some((one, index) => main.children[index] !== one)
  )
    main.replaceChildren(...elements)
  if (hits.length > 0 || words) search()
}

interface Place {
  file: string
  line: { side: 'before' | 'after'; number: number } | undefined
  /** From the top of what one sees. */
  offset: number
}

/** The first line that one sees, so that it is there again after everything was drawn anew. */
function placeNow(): Place | undefined {
  const { top } = main.getBoundingClientRect()
  for (const [file, view] of views) {
    const { bottom, top: begins } = view.element.getBoundingClientRect()
    if (bottom <= top + 36) continue
    for (const row of view.element.querySelectorAll('.row')) {
      const place = row.getBoundingClientRect()
      // The head of the file is over the first ones.
      if (place.bottom <= top + 36) continue
      const line = view.lineAt(row)
      if (!line) continue
      const side = line.after === undefined ? 'before' : 'after'
      return { file, line: { side, number: line[side] as number }, offset: place.top - top }
    }
    return { file, line: undefined, offset: begins - top }
  }
}

function goBackTo(place: Place | undefined) {
  const view = place && views.get(place.file)
  if (!view) return
  const line = place.line && view.lineOf(place.line)
  const element = line && !view.isFolded ? view.rowOf(line, true) : view.element
  const { top } = main.getBoundingClientRect()
  main.scrollTop += element.getBoundingClientRect().top - top - place.offset
}

// Which files one has seen

/** For each conversation, the newest one last: the signs of what was seen of a file. */
type Seen = Record<string, Record<string, string[]>>
const seen: Seen = (await flab.store.get<Seen>('seen').catch(() => undefined)) ?? {}
const mostSeen = 100
/** Such as of one turn and of all of them. */
const mostSigns = 8
const seenHere = () => seen[conversation?.ref.id ?? ''] ?? {}
const isSeen = ({ path, sign }: File) => seenHere()[path]?.includes(sign) ?? false
/** Folded because it was seen, and not by hand. */
const foldedBySeen = new Set<string>()

function setSeen(file: File, is: boolean) {
  const id = conversation?.ref.id
  if (!id) return
  const { path, sign } = file
  const { [id]: here = {}, ...others } = seen
  const signs = (here[path] ?? []).filter((one) => one !== sign)
  const now = { ...here, [path]: is ? [...signs, sign].slice(-mostSigns) : signs }
  for (const old of Object.keys(others).slice(0, -mostSeen)) delete seen[old]
  delete seen[id]
  seen[id] = now
  void flab.store.set('seen', seen)
  const view = views.get(path)
  if (!view) return
  view.isSeen = is
  const top = view.element.offsetTop - main.offsetTop
  if (is) {
    folded.add(path)
    foldedBySeen.add(path)
  } else folded.delete(path)
  view.isFolded = is
  if (is && main.scrollTop > top) main.scrollTop = top
  showBar()
}

/** What was seen is folded, until it is another change. */
function foldSeen() {
  for (const file of files) {
    const { path } = file
    const is = isSeen(file)
    if (is && !foldedBySeen.has(path)) {
      foldedBySeen.add(path)
      folded.add(path)
    } else if (!is && foldedBySeen.delete(path)) folded.delete(path)
  }
}

/** So many files or lines are a list to choose from, and not a text to read from its beginning. */
const mostOpen = { files: 5, lines: 400 }
/** Which change the files below were met in. What somebody unfolds stays so, as long as it is that. */
let foldedFor: 'all' | number | undefined
const met = new Set<string>()
const foldedBySize = new Set<string>()
function foldLarge() {
  const now = shown?.turn ?? 'all'
  if (now !== foldedFor) {
    for (const path of foldedBySize) folded.delete(path)
    foldedBySize.clear()
    met.clear()
    foldedFor = now
  }
  const lines = files.reduce((sum, { added, removed }) => sum + added + removed, 0)
  // One alone is what somebody came for, however long it is.
  const isLarge = files.length > 1 && (files.length > mostOpen.files || lines > mostOpen.lines)
  for (const { path } of files) {
    if (isLarge && !met.has(path) && !folded.has(path)) {
      folded.add(path)
      foldedBySize.add(path)
    }
    met.add(path)
  }
}

let width = 0
new ResizeObserver(() => {
  if (Math.abs(main.clientWidth - width) < 1) return
  width = main.clientWidth
  if (JSON.stringify([lookNow().columns, lookNow().wraps]) === drawnFor) return
  const place = placeNow()
  drawAgain()
  goBackTo(place)
}).observe(main)

// The list of files

function showList() {
  if (list.hidden) return
  const all = make('ul')
  all.append(
    ...files.map(({ path, added, removed }) => {
      const item = make('li')
      const button = make('button')
      button.type = 'button'
      button.title = path
      const words = make('span', 'path')
      const slash = path.lastIndexOf('/') + 1
      words.append(
        make('span', 'quiet folder', visibly(path.slice(0, slash))),
        make('span', 'name', visibly(path.slice(slash))),
      )
      const counts = make('span', 'counts')
      setCounts(counts, { added, removed })
      button.append(words, counts)
      button.onclick = () => goTo(path)
      item.append(button)
      return item
    }),
  )
  const before = list.scrollTop
  list.replaceChildren(all)
  list.scrollTop = before
}

/** A file that the person was led to, until it is here. */
let wanted: string | undefined
function seek() {
  if (wanted === undefined || !shown) return
  const path = wanted
  const found =
    files.find((file) => file.path === path) ??
    files.find((file) => path.endsWith(`/${file.path}`) || file.path.endsWith(`/${path}`))
  if (found) {
    wanted = undefined
    return goTo(found.path)
  }
  // It was changed in another turn. What they write here isn't left for it.
  if (scope === 'all' || isWriting()) wanted = undefined
  else {
    scope = 'all'
    void load()
  }
}
flab.onFile((path) => {
  wanted = path
  // Somebody who pressed its name in an answer is after what the newest turn did to it. A name
  // can come before anything is read, and what somebody writes isn't left for it.
  if (shown && isWriting()) return seek()
  hasChosen = false
  if (scope === 'newest') return seek()
  scope = 'newest'
  void load()
})

// What counts the files of all turns leads here, also when this shows only one of them.
flab.onAll(() => {
  if (scope === 'all' || isWriting()) return
  scope = 'all'
  hasChosen = false
  isAllByItself = false
  void load()
})

function goTo(path: string) {
  const view = views.get(path)
  if (!view) return
  if (view.isFolded) {
    folded.delete(path)
    view.isFolded = false
  }
  main.scrollTop = view.element.offsetTop - main.offsetTop
  view.head.focus({ preventScroll: true })
}

// Finding words

let words = ''
let hits: Hit[] = []
let current = -1
const byLine = new Map<Line, Hit[]>()
const input = make('input')
input.type = 'search'
input.placeholder = 'Find in the change'
input.setAttribute('aria-label', 'Find in the change')
const found = make('span', 'small quiet')
found.setAttribute('role', 'status')
const previous = icon('Previous', mark.up, () => step(-1))
const following = icon('Next', mark.down, () => step(1))
const close = icon('Close', mark.close, () => closeFind())
find.append(input, found, previous, following, close)
/** So many marks say nothing more, and take long to draw. */
const mostHits = 5_000

const hitsIn = (line: Line) =>
  (byLine.get(line) ?? []).map((hit) => ({ ...hit, isCurrent: hit === hits[current] }))

/** Finds the words anew, and marks them where lines are drawn. */
function search() {
  const before = new Set(byLine.keys())
  byLine.clear()
  hits = []
  if (words) {
    const wanted = words.toLowerCase()
    for (const { path, items } of files) {
      for (const line of items) {
        if (!isLine(line)) continue
        const text = visibly(line.text).toLowerCase()
        for (
          let from = text.indexOf(wanted);
          from >= 0;
          from = text.indexOf(wanted, from + wanted.length)
        ) {
          const hit = { file: path, line, from, to: from + wanted.length }
          hits.push(hit)
          byLine.set(line, [...(byLine.get(line) ?? []), hit])
        }
      }
      if (hits.length >= mostHits) break
    }
  }
  current = Math.min(Math.max(current, 0), hits.length - 1)
  const touched = new Set([...before, ...byLine.keys()])
  for (const { path, items } of files) {
    const view = views.get(path)
    if (view) for (const item of items) if (isLine(item) && touched.has(item)) view.again(item)
  }
  showFound()
}

function showFound() {
  const all = hits.length >= mostHits ? `${count(mostHits)}+` : count(hits.length)
  setText(found, !words ? '' : hits.length === 0 ? 'Nothing' : `${current + 1} of ${all}`)
  for (const button of [previous, following]) button.disabled = hits.length === 0
}

function step(by: number) {
  if (hits.length === 0) return
  const old = hits[current]
  current = (current + by + hits.length) % hits.length
  const hit = hits[current] as Hit
  if (old) views.get(old.file)?.again(old.line)
  const view = views.get(hit.file)
  if (view?.isFolded) {
    folded.delete(hit.file)
    view.isFolded = false
  }
  view?.rowOf(hit.line, true)
  view?.again(hit.line)
  view?.rowOf(hit.line)?.scrollIntoView({ block: 'center' })
  showFound()
}

input.oninput = () => {
  words = input.value
  current = 0
  search()
  // The first one that is found comes into view.
  current = -1
  step(1)
}
function openFind() {
  find.hidden = false
  input.focus()
  input.select()
}

function closeFind() {
  find.hidden = true
  words = ''
  input.value = ''
  search()
  main.focus({ preventScroll: true })
}

// Comments on lines

/** Those that wait at the field, as Flab says. */
let comments: readonly Comment[] = []
/** Where they are, for those whose lines are in this change. */
let placed: { comment: Comment; spot: Spot }[] = []
let form: CommentForm | undefined

/** What somebody wrote and didn't add, also in other conversations and before a reload. */
interface Written {
  key: string
  title: string
  comment: string
  /** The turn whose change it is on, or none for the whole conversation. */
  turn?: number
}
const unsent = writing<Written[]>(flab.store, 'writes')
/** Those of this conversation that have no form: their lines aren't read yet, or are gone. */
let others: Written[] = []

function keep() {
  const ref = conversation?.ref
  if (!ref) return
  const turn = shown?.turn
  const now = form?.isTouched && {
    key: keyOf(form.spot),
    title: titleOf(form.spot),
    comment: form.words,
    ...(turn !== undefined && { turn }),
  }
  const all = [...(now ? [now] : []), ...others]
  unsent.set(ref.id, all.length > 0 ? all : undefined)
}

/** A form with words that were kept, which nobody wrote in since. */
let restored: CommentForm | undefined

/** The page can have gone before Flab heard that one was added. Its words are no draft then. */
function dropAdded() {
  const isThere = (key: string, words: string) =>
    !words.trim() || comments.some((one) => one.key === key && one.comment === words.trim())
  const left = others.filter((one) => !isThere(one.key, one.comment))
  const isOpen = form !== undefined && form === restored && isThere(keyOf(form.spot), form.words)
  if (!isOpen && left.length === others.length) return
  others = left
  if (isOpen) closeForm()
  keep()
  showLost()
}

/** Once the lines are there, the form is, too. */
function goOnWriting() {
  dropAdded()
  if (others.length === 0 || shown?.changes.missing) return
  if (!form) {
    for (const one of others) {
      const spot = spotAt(files, one.key)
      if (!spot) continue
      others = others.filter((other) => other !== one)
      folded.delete(spot.path)
      const view = views.get(spot.path)
      if (view) view.isFolded = false
      view?.rowOf(lastOf(spot), true)
      openForm(spot, { words: one.comment })
      restored = form
      showBar()
      break
    }
  }
  showLost()
}

function showLost() {
  lost.hidden = others.length === 0
  lost.replaceChildren(
    ...others.map((one) => {
      const box = make('div')
      const words = make('p', 'said', visibly(one.comment))
      const remove = icon(`Remove the comment on ${visibly(one.title)}`, mark.close, () => {
        others = others.filter((other) => other !== one)
        keep()
        showLost()
        main.focus({ preventScroll: true })
      })
      remove.title = 'Remove'
      const why = `You didn’t add this comment on ${visibly(one.title)}. Those lines aren’t in this change.`
      box.append(make('p', 'small quiet', why), words, remove)
      return box
    }),
  )
}

/** Somebody wrote something there that they didn't add yet. */
const isWriting = () => form?.isTouched === true
/** The lines that somebody goes over with the pointer or the keyboard. */
let chosen: Spot | undefined
const marked = new Set<Line>()

const below = (line: Line) =>
  belowOf(line, placed, form, {
    onChange: (spot, comment) => openForm(spot, { comment }),
    onRemove: unsay,
  })
const isMarked = (line: Line) => marked.has(line)

function placeComments() {
  // After they were read anew, it's on the same lines.
  if (form) form.spot = spotAt(files, keyOf(form.spot)) ?? form.spot
  placed = comments.flatMap((comment) => {
    const spot = spotAt(files, comment.key)
    return spot ? [{ comment, spot }] : []
  })
  marked.clear()
  const spots = [...placed.map(({ spot }) => spot), ...(form ? [form.spot] : []), chosen]
  for (const spot of spots) for (const line of spot?.lines ?? []) marked.add(line)
}

/** Draws those lines again that look different now. */
function markAgain(before: ReadonlySet<Line>, ...more: (Line | undefined)[]) {
  const again = new Set<Line>(more.filter((line) => line !== undefined))
  for (const line of marked) if (!before.has(line)) again.add(line)
  for (const line of before) if (!marked.has(line)) again.add(line)
  if (again.size === 0) return
  keepsKeyboard(() => {
    for (const { path, items } of files) {
      const view = views.get(path)
      if (view) for (const item of items) if (isLine(item) && again.has(item)) view.again(item)
    }
  })
}

function change(work: () => void, ...more: (Line | undefined)[]) {
  const before = new Set(marked)
  const ends = placed.map(({ spot }) => lastOf(spot))
  work()
  placeComments()
  markAgain(before, ...more, ...ends, ...placed.map(({ spot }) => lastOf(spot)))
}

flab.watchComments('conversation', (now) => {
  change(() => {
    comments = now
  })
  // They can come after what was kept did.
  dropAdded()
  void showCommented()
})

/** With `words`, somebody wrote them before, and the keyboard stays where it is. */
function openForm(spot: Spot, { comment, words }: { comment?: Comment; words?: string } = {}) {
  const ref = conversation?.ref
  if (!ref || spot.lines.length === 0) return
  if (isWriting()) return form?.focus()
  const old = comment ?? placed.find((one) => one.comment.key === keyOf(spot))?.comment
  const before = old?.comment ?? ''
  const next = new CommentForm(spot, before, words ?? before, {
    onWrite() {
      restored = undefined
      keep()
    },
    async onAdd(comment) {
      const values = { key: keyOf(spot), title: titleOf(spot), text: linesOf(spot), comment }
      const rest = others
      restored = undefined
      // What is added is kept before it is added: a page that is loaded again before Flab heard
      // that there is no draft any more then finds these words, and not older ones.
      keep()
      await unsent.kept(ref.id)
      const answer = await flab.request('flab/conversation.comment', ref, values)
      if (answer.result !== 'done')
        return ('reason' in answer && answer.reason) || 'It didn’t work.'
      // They can have gone to another conversation meanwhile.
      if (form !== next) return void unsent.set(ref.id, rest.length > 0 ? rest : undefined)
      const isHere = document.hasFocus()
      closeForm()
      keep()
      // Flab may have taken the keyboard to the field already.
      if (isHere) goToLine(spot)
    },
    onCancel() {
      closeForm()
      keep()
      goToLine(spot)
    },
  })
  const last = form && lastOf(form.spot)
  change(
    () => {
      form = next
      chosen = undefined
    },
    last,
    lastOf(spot),
  )
  if (words === undefined) next.focus()
  else next.show()
}

function closeForm() {
  if (!form) return
  const last = lastOf(form.spot)
  change(() => {
    form = undefined
  }, last)
  if (isLate) void load()
}

async function unsay(spot: Spot) {
  const ref = conversation?.ref
  if (!ref) return
  const values = { key: keyOf(spot), title: titleOf(spot), text: linesOf(spot), comment: '' }
  await flab.request('flab/conversation.comment', ref, values)
  if (document.hasFocus()) goToLine(spot)
}

const sideOf = (number: Element): Side =>
  lookNow().columns === 1 ? 'both' : ((number as HTMLElement).dataset.side as Side)

/** The line of a number, with its file. */
function lineOf(number: Element) {
  const row = number.closest('.row')
  const part = number.closest('.part')
  const view = part && parts.get(part)
  const line = row && view?.lineAt(row, (number as HTMLElement).dataset.side as 'before' | 'after')
  return view && line ? { view, line } : undefined
}

function goToLine(spot: Spot) {
  const row = views.get(spot.path)?.rowOf(lastOf(spot), true)
  const side = spot.side === 'before' ? 'before' : 'after'
  const numbers = row?.querySelectorAll<HTMLElement>('button.number') ?? []
  const number = [...numbers].find(({ dataset }) => dataset.side === side) ?? numbers[0]
  number?.focus({ preventScroll: true })
}

/** Where a choice of lines began, until it ends. */
let begun: { view: FileView; line: Line; side: Side } | undefined
/** With `Shift`, a choice goes on from the last one. */
let last: typeof begun

function choose(number: Element | null) {
  const at = number && lineOf(number)
  if (!begun || !at || at.view !== begun.view) return
  const spot = spotOf(at.view.file, begun.line, at.line, begun.side)
  if (spot.lines.length === 0) return
  // Drawing them again puts another number under the pointer, which comes here again.
  if (chosen && keyOf(chosen) === keyOf(spot)) return
  change(() => {
    chosen = spot
  })
}

function endChoice() {
  const spot = chosen
  last = begun
  begun = undefined
  chosen = undefined
  if (spot) openForm(spot)
}

const numberAt = (target: EventTarget | null) =>
  target instanceof Element ? target.closest<HTMLElement>('button.number') : null
/** Going over the code chooses its line, too. */
const numberBeside = (target: EventTarget | null) => {
  const code = target instanceof Element ? target.closest('.row > .code') : null
  return numberAt(target) ?? numberAt(code?.previousElementSibling ?? null)
}

main.addEventListener('pointerdown', (event) => {
  const number = numberAt(event.target)
  // A finger goes over the lines to scroll.
  if (!number || event.button !== 0 || event.pointerType === 'touch') return
  event.preventDefault()
  const at = lineOf(number)
  if (!at) return
  const goesOn = event.shiftKey && last?.view === at.view
  begun = goesOn ? last : { ...at, side: sideOf(number) }
  choose(number)
})
main.addEventListener('pointerover', (event) => {
  if (begun) choose(numberBeside(event.target))
})
addEventListener('pointerup', () => {
  if (begun) endChoice()
})
addEventListener('pointercancel', () => {
  if (!begun) return
  begun = undefined
  change(() => {
    chosen = undefined
  })
})
// From the keyboard and from a finger. The pointer was dealt with above.
main.addEventListener('click', (event) => {
  const number = numberAt(event.target)
  const isPointer = event.detail > 0 && (event as PointerEvent).pointerType !== 'touch'
  const at = number && !isPointer && lineOf(number)
  if (!at) return
  // What was chosen with `Shift` and the arrows.
  if (!begun || begun.view !== at.view) begun = { ...at, side: sideOf(number) }
  choose(number)
  endChoice()
})
main.addEventListener('focusin', ({ target }) => {
  const number = numberAt(target)
  const at = number && lineOf(number)
  if (at) at.view.stop = at.line
})

function goByLines(event: KeyboardEvent, number: HTMLElement) {
  const at = lineOf(number)
  const row = number.closest('.row')
  if (!at || !row) return
  const next = at.view.rowNextTo(row, event.key === 'ArrowDown' ? 1 : -1)
  const { side } = number.dataset
  const numbers = [...(next?.querySelectorAll<HTMLElement>('button.number') ?? [])]
  const to = numbers.find(({ dataset }) => dataset.side === side) ?? numbers[0]
  if (!to) return
  if (event.shiftKey) begun ??= { ...at, side: sideOf(number) }
  else if (begun) {
    begun = undefined
    change(() => {
      chosen = undefined
    })
  }
  const line = lineOf(to)?.line
  if (event.shiftKey) choose(to)
  // Drawing it again replaced its number.
  const row2 = line && at.view.rowOf(line)
  const again = [...(row2?.querySelectorAll<HTMLElement>('button.number') ?? [])]
  ;(again.find(({ dataset }) => dataset.side === to.dataset.side) ?? again[0])?.focus()
}

// The keyboard

function nextFile(by: number) {
  const all = [...views.values()]
  const top = main.scrollTop + main.offsetTop + 1
  const now = all.findLastIndex(({ element }) => element.offsetTop <= top)
  const next = all[Math.min(Math.max(now + by, 0), all.length - 1)]
  if (next) goTo(next.file.path)
}

addEventListener('keydown', (event) => {
  if (event.key === 'Escape' && !find.hidden && find.contains(document.activeElement)) {
    event.preventDefault()
    return closeFind()
  }
  // A form isn't sent from inside a tool.
  if (event.key === 'Enter' && event.target === input) {
    event.preventDefault()
    return step(event.shiftKey ? -1 : 1)
  }
  if (event.ctrlKey || event.metaKey || event.altKey) return
  const number = numberAt(event.target)
  if (number && (event.key === 'ArrowDown' || event.key === 'ArrowUp')) {
    event.preventDefault()
    return goByLines(event, number)
  }
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement)
    return
  if (event.key === 'n' || event.key === 'p') {
    event.preventDefault()
    nextFile(event.key === 'n' ? 1 : -1)
  }
})

showBar()
flab.onFind(openFind)

// Last, because it may be heard at once.
/** How many conversations were opened here. */
let opened = 0
flab.watch('conversation', async (ref, next) => {
  view = next
  if (!next.isUpdate) {
    opened++
    conversation = undefined
    shown = undefined
    // A file can be what this was opened with.
    scope = wanted === undefined ? 'all' : 'newest'
    hasChosen = false
    isAllByItself = false
    unfolded.clear()
    texts.clear()
    reading.clear()
    folded.clear()
    foldedBySeen.clear()
    foldedFor = undefined
    form = undefined
    others = []
    showLost()
    chosen = undefined
    setFiles()
    drawAgain()
    main.scrollTop = 0
    showBar()
  }
  if (!ref) return say('Open a conversation to see what it changed.')
  const mine = opened
  const now = (await next.read(ref)) as Conversation
  const written = conversation ? undefined : await unsent.get(ref.id).catch(() => undefined)
  // They went to another one. An update of this one can have been faster, too.
  if (mine !== opened) return
  const isFirst = conversation === undefined
  const before = signOf(conversation)
  conversation = now
  if (isFirst && written?.length) {
    others = written
    const turn = others[0]?.turn
    scope = turn === undefined ? 'all' : turn === now.turns ? 'newest' : turn
  }
  if (isFirst || before !== signOf(now)) await load(0, !isFirst)
})
