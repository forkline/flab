/**
 * The pictures of one field: how they get in, and what "Send" does while they are on their way. It is
 * made while the component of the field is.
 */
import { untrack } from 'svelte'
import type { Attachment } from 'svelte/attachments'
import { visibly } from '../visibly.ts'
import { isPicture } from './file-card.ts'
import { mostPictures, nameOf } from './kept-pictures.ts'
import type { Pictures } from './pictures.svelte.ts'

interface About {
  pictures: Pictures
  /** Which draft it shows. */
  draft(): string
  /** All that a press on “Send” stands for, apart from the pictures. */
  sign(): string
  /** Why the engine takes none, if it says so. */
  denied(): string | undefined
  /** No message can be on its way. */
  isFree(): boolean
  /** Takes those that are no pictures, with what there is to say about the pictures beside them. */
  files(files: readonly File[], why: string): void
  /** For a screen reader. */
  tell(text: string): void
  /** For everybody, at the field, or at another draft. */
  report(text?: string, draft?: string): void
  /** No message can go right now, and this passes by itself. */
  isBusy(): boolean
  /** Sends what “Send” was pressed for. */
  send(): void
}

/** What it is called where it was copied, with or without where that is. */
const isNameOf = (text: string, files: readonly File[]) =>
  text
    .trim()
    .split(/\r?\n/)
    .every((line) => files.some(({ name }) => name && decoded(line).endsWith(name)))
function decoded(line: string) {
  try {
    return decodeURIComponent(line)
  } catch {
    return line
  }
}

export function createFieldPictures(about: About) {
  const { pictures } = about
  const list = $derived(pictures.of(about.draft()))
  const kept = $derived(pictures.kept(about.draft()))
  /** What “Send” was pressed for, while a picture was on its way. */
  let wanted = $state.raw<{ draft: string; sign: string }>()
  /** Something is held over the field. */
  let isOver = $state(false)
  /** The one that is open large. */
  let large = $state.raw<{ name: string; whole: () => Promise<Blob> }>()
  const comes = $derived(list.some(({ state }) => state === 'coming'))
  /** Why the message can't go with them. */
  const holds = $derived.by(() => {
    if (list.length === 0) return ''
    const denied = about.denied()
    if (denied !== undefined) return `${denied} Take out the pictures, and it can go.`
    const refused = list.filter(({ state }) => state === 'refused')
    if (refused.length === 0) return ''
    const which = refused.length === 1 ? `“${visibly(refused[0]?.name ?? '')}”` : 'Some pictures'
    return `Not sent: ${which} can’t go. Above the field it says why.`
  })
  const signNow = () => JSON.stringify([about.sign(), list.map(({ key }) => key)])
  const changed =
    'Not sent yet, because something changed after you pressed “Send”. Press it again.'

  $effect(() => {
    void kept
    pictures.watch(about.draft())
  })
  $effect(() => {
    if (wanted === undefined) return
    const { draft, sign } = wanted
    // A press never ends without a word, or somebody waits for an answer to nothing.
    const why = draft !== about.draft() || sign !== signNow() ? changed : holds
    if (!why && (comes || about.isBusy())) return
    wanted = undefined
    untrack(() => (why ? about.report(why, draft) : about.send()))
  })

  function add(given: readonly File[]) {
    if (given.length === 0) return
    const files = given.filter(isPicture)
    const denied = files.length > 0 ? about.denied() : undefined
    const count = denied === undefined ? pictures.add(about.draft(), files) : files.length
    const others = given.filter((file) => !isPicture(file))
    const left = files.length - count
    const isChanged = wanted !== undefined && denied === undefined && count > 0
    if (isChanged) wanted = undefined
    const why = [
      denied,
      isChanged && changed,
      left > 0 &&
        `At most ${mostPictures} pictures go with a message, so ${left === 1 ? '1 isn’t' : `${left} aren’t`} added.`,
    ]
      .filter(Boolean)
      .join(' ')
    about.report(why || undefined)
    if (others.length > 0) about.files(others, why)
    if (denied !== undefined) return
    const names = files.slice(0, count).map(({ name }) => visibly(nameOf({ name })))
    if (names.length > 0) about.tell(`Added: ${names.join(', ')}.`)
  }

  /** On the field: what is pasted into it or dropped on it. */
  const takes: Attachment<HTMLElement> = (element) => {
    const holdsFiles = (event: DragEvent) => event.dataTransfer?.types.includes('Files') ?? false
    const events = new AbortController()
    const { signal } = events
    element.addEventListener(
      'paste',
      (event) => {
        const files = [...(event.clipboardData?.files ?? [])]
        const text = event.clipboardData?.getData('text/plain') ?? ''
        // Many programs put a picture of the text beside it. Then the text is what is meant.
        if (files.length === 0 || (text.trim() && !isNameOf(text, files))) return
        event.preventDefault()
        add(files)
      },
      { signal },
    )
    const over = (event: DragEvent) => {
      if (!holdsFiles(event) || !event.dataTransfer) return
      event.preventDefault()
      event.dataTransfer.dropEffect = 'copy'
      isOver = true
    }
    element.addEventListener('dragenter', over, { signal })
    element.addEventListener('dragover', over, { signal })
    element.addEventListener(
      'dragleave',
      (event) => {
        // It goes from part to part inside.
        if (!(event.relatedTarget instanceof Node && element.contains(event.relatedTarget)))
          isOver = false
      },
      { signal },
    )
    element.addEventListener(
      'drop',
      (event) => {
        isOver = false
        if (!holdsFiles(event)) return
        event.preventDefault()
        add([...(event.dataTransfer?.files ?? [])])
      },
      { signal },
    )
    // One that misses the field would be opened by the browser, in the place of Flab.
    const misses = (event: DragEvent) => {
      if (event.defaultPrevented || !holdsFiles(event) || !event.dataTransfer) return
      event.preventDefault()
      event.dataTransfer.dropEffect = 'none'
    }
    addEventListener('dragover', misses, { signal })
    addEventListener('drop', misses, { signal })
    // Also when nothing changed here, a day can have passed.
    addEventListener('focus', () => pictures.look(), { signal })
    return () => events.abort()
  }

  return {
    get list() {
      return list
    },
    /** Those that a message can name. */
    get kept() {
      return kept
    },
    get isOver() {
      return isOver
    },
    /** “Send” was pressed, and it goes when they are all there. */
    get waits() {
      return wanted !== undefined
    },
    get large() {
      return large
    },
    set large(one) {
      large = one
    },
    takes,
    add,
    /** Whether “Send” has to wait or can't go. It says why, or keeps the press. */
    keeps() {
      pictures.look()
      if (holds) about.report(holds)
      else if (comes) {
        wanted = { draft: about.draft(), sign: signNow() }
        about.tell('It goes when the pictures are there.')
      }
      return holds !== '' || comes
    },
    again: (key: string) => pictures.again(about.draft(), key),
    remove(key: string) {
      const name = list.find((one) => one.key === key)?.name ?? ''
      pictures.remove(about.draft(), key, about.isFree())
      about.report()
      about.tell(`Removed: ${visibly(name)}.`)
    },
  }
}

export type FieldPictures = ReturnType<typeof createFieldPictures>
