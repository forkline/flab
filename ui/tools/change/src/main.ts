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
import { bar, icon, mark } from './bar.ts'
import { count, FileView, type Hit, type Look, parts, setCounts } from './draw.ts'
import { type File, filesOf, isLine, type Line } from './files.ts'
import { make, setText } from './make.ts'

const flab = await connect<{ inputs: { conversation: 'flab/conversation' } }>()

// What is shown

/** The newest turn, one of the earlier ones, or the whole conversation. */
let scope: 'newest' | 'all' | number = 'newest'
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
const look: Look = {
  columns: 1,
  wraps: true,
  ignoresSpace: false,
  ...(await flab.store.get<Partial<Look>>('look').catch(() => undefined)),
}
const isNarrow = matchMedia('(width < 400px)')
const lookNow = (): Look => (isNarrow.matches ? { ...look, columns: 1, wraps: true } : look)

// The parts of the page

const main = make('main')
main.tabIndex = 0
main.setAttribute('aria-label', 'Changed lines')
const empty = make('div')
empty.id = 'empty'
const says = make('p', 'small quiet')
says.id = 'says'
const list = make('nav')
list.id = 'files'
list.setAttribute('aria-label', 'Changed files')
list.hidden = true
const top = bar({
  onScope(next) {
    scope = next
    void load()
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
    const place = placeNow()
    Object.assign(look, change)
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
document.body.append(top.element, find, list, says, main, empty)

// Reading it

/** What a change depends on. Everything else about a conversation changes much more often. */
const signOf = (one: Conversation | undefined) =>
  one && JSON.stringify([one.turns, one.state, one.copy, one.closing])

const works = () => conversation?.state === 'working' || conversation?.state === 'asking'
/** How often to ask again for a tree that is about to be there, and after how many seconds. */
const again = [1, 2, 4, 8]

async function load(tries = 0) {
  const reader = view
  const ref = conversation?.ref
  if (!reader || !ref || !conversation) return
  const mine = ++asked
  const { turns } = conversation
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
    if (mine !== asked) return
    if (changes.missing && !works() && tries < again.length)
      setTimeout(
        () => {
          if (mine === asked) void load(tries + 1)
        },
        (again[tries] as number) * 1_000,
      )
    const patch = changes.patch ? await textOf(reader, changes.patch) : ''
    if (mine !== asked) return
    const isSame = shown?.turn === turn
    const place = isSame ? placeNow() : undefined
    shown = { changes, turn, patch }
    setFiles()
    drawAgain()
    if (place) goBackTo(place)
    else main.scrollTop = 0
    sayWhatIsMissing()
  } catch (error) {
    if (mine === asked) say(`Flab can’t read the change: ${(error as Error).message}`)
  } finally {
    clearTimeout(slow)
    if (mine === asked) showBar()
  }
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
    scope === 'newest' && turn !== undefined && turn < (conversation?.turns ?? 0)
      ? `This turn still works. Until it ends, this is what turn ${turn} changed.`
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
  const isOver = !(changes.missing && works())
  const words = !isOver
    ? 'This turn still works. What it changed comes here when it ends.'
    : changes.missing
      ? `Flab can’t show this change: ${visibly(changes.missing)}.`
      : isAll
        ? 'No file is different from the beginning.'
        : 'This turn changed no file.'
  const button = make('button', '', 'See all changes')
  button.type = 'button'
  button.onclick = () => {
    scope = 'all'
    void load()
  }
  say(words, !isAll && (conversation?.turns ?? 0) > 1 ? button : undefined)
}

function setFiles() {
  files = shown ? filesOf(shown.changes.files, shown.patch, look.ignoresSpace) : []
  search()
}

function showBar() {
  top.show({
    scope,
    turns: conversation?.turns ?? 0,
    look,
    files: files.length,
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
function drawAgain() {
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
      old.look.ignoresSpace === now.ignoresSpace
    ) {
      // The lines are the same ones, and what was found in them names these.
      file.items = old.file.items
      next.set(path, old)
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
    const view = new FileView(file, { ...now }, { near, fits: wide, hitsIn, onFold })
    view.isFolded = folded.has(path)
    next.set(path, view)
  }
  drawnFor = wanted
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

// The keyboard

function nextFile(by: number) {
  const all = [...views.values()]
  const top = main.scrollTop + main.offsetTop + 1
  const now = all.findLastIndex(({ element }) => element.offsetTop <= top)
  const next = all[Math.min(Math.max(now + by, 0), all.length - 1)]
  if (next) goTo(next.file.path)
}

addEventListener('keydown', (event) => {
  if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() === 'f') {
    event.preventDefault()
    return openFind()
  }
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
  if (event.target instanceof HTMLInputElement || event.target instanceof HTMLTextAreaElement)
    return
  if (event.key === 'n' || event.key === 'p') {
    event.preventDefault()
    nextFile(event.key === 'n' ? 1 : -1)
  }
})

showBar()

// Last, because it may be heard at once.
flab.watch('conversation', async (ref, next) => {
  view = next
  if (!next.isUpdate) {
    conversation = undefined
    shown = undefined
    scope = 'newest'
    folded.clear()
    setFiles()
    drawAgain()
    main.scrollTop = 0
    showBar()
  }
  if (!ref) return say('Open a conversation to see what it changed.')
  const before = signOf(conversation)
  const now = (await next.read(ref)) as Conversation
  const isFirst = conversation === undefined
  conversation = now
  if (isFirst || before !== signOf(now)) await load()
})
